use crate::catalog::{builtin_presets, verify_assets_on_disk};
use crate::config::LauncherConfig;
use crate::ipc::IpcCommand;
use crate::net_filter::{FilterMode, NetworkFilterState};
use crate::themes::{ensure_default_themes, load_theme_css};
use crate::webview_hook::{
    NetworkFilterController, attach_passive_engagement_monitor, capture_preview_png,
};
use crate::{apply_preset_by_id, build_init_script, push_appearance_and_effect};
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use tao::dpi::{LogicalSize, PhysicalPosition};
use tao::event::Event;
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::platform::windows::WindowBuilderExtWindows;
use tao::window::WindowBuilder;
use wry::{Theme, WebContext, WebViewBuilder, WebViewBuilderExtWindows};

enum E2eEvent {
    ProbeResult(String, Value),
    ScreenshotDone(String, Result<(), String>),
    StepTick,
    Timeout,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    WaitPageLoad,
    ProbeNative,
    SnapNative,
    ApplyAurora,
    ProbeAurora,
    SnapAurora,
    ApplyTerminal,
    ProbeTerminal,
    SnapTerminal,
    OpenStudio,
    ProbeStudio,
    SnapStudio,
    TestFiltersAndFinish,
    Done,
}

const E2E_PROBE_JS: &str = r#"(function(tag) {
  function parseRgba(str) {
    if (!str || str === 'transparent') return [0, 0, 0, 0];
    const m = str.match(/rgba?\(\s*([\d.]+)\s*,\s*([\d.]+)\s*,\s*([\d.]+)(?:\s*[,/]\s*([\d.]+))?\s*\)/i);
    if (!m) return [0, 0, 0, 0];
    return [Number(m[1]), Number(m[2]), Number(m[3]), m[4] === undefined ? 1 : Number(m[4])];
  }
  const vw = window.innerWidth || 1360;
  const vh = window.innerHeight || 860;
  const rootStyle = getComputedStyle(document.documentElement);
  const bodyStyle = document.body ? getComputedStyle(document.body) : null;

  // Collect TikTok CSS custom properties for bg/text/font/surface
  const cssVars = {};
  try {
    for (let i = 0; i < rootStyle.length; i++) {
      const prop = rootStyle[i];
      if (prop.startsWith('--') && /(bg|back|surface|page|text|color|font|fill|canvas|tux|ui-)/i.test(prop)) {
        const val = rootStyle.getPropertyValue(prop).trim();
        if (val) cssVars[prop] = val;
      }
    }
  } catch {}

  // Find large opaque elements INSIDE body that actually block z-index:-2/-1 backgrounds
  // (html background paints BEHIND negative z-index children of body per CSS Stacking Context spec)
  const opaqueBlockers = [];
  for (const el of document.querySelectorAll('body, #app, #app > div, main, section')) {
    if (!el || el.id === 'ttrl-bg-effect' || el.id === 'ttrl-bg-image-layer' || el.id === 'ttrl-bg-scrim' || el.id === '__ttrl_ui_host') continue;
    const r = el.getBoundingClientRect();
    if (r.width < vw * 0.45 || r.height < vh * 0.45) continue;
    const cs = getComputedStyle(el);
    const [cr, cg, cb, ca] = parseRgba(cs.backgroundColor);
    if (ca >= 0.85 || (cs.backgroundImage && cs.backgroundImage !== 'none' && el.tagName !== 'IMG')) {
      opaqueBlockers.push({
        tag: el.tagName.toLowerCase(),
        id: el.id || '',
        cls: String(el.className || '').slice(0, 90),
        e2e: el.getAttribute('data-e2e') || '',
        bg: cs.backgroundColor,
        z: cs.zIndex,
        pos: cs.position,
        w: Math.round(r.width),
        h: Math.round(r.height)
      });
    }
    if (opaqueBlockers.length >= 25) break;
  }

  // Inspect visible text elements (color + fontFamily coverage)
  let textTotal = 0;
  let textUsingCustomFont = 0;
  let textMatchingAccentOrColor = 0;
  const targetTextRgb = (() => {
    const tmp = document.createElement('span');
    const c = getComputedStyle(document.documentElement).getPropertyValue('--ttrl-text').trim();
    if (!c) return null;
    tmp.style.color = c;
    document.body.appendChild(tmp);
    const out = getComputedStyle(tmp).color;
    tmp.remove();
    return out;
  })();
  const targetFontName = (rootStyle.getPropertyValue('--ttrl-font') || '').replace(/["']/g, '').trim().toLowerCase();
  const sampleUnstyledText = [];
  for (const el of document.querySelectorAll('h1, h2, h3, h4, p, span, a, button, strong, li, div')) {
    if (el.closest && el.closest('#__ttrl_ui_host')) continue;
    if (el.children.length > 0) continue;
    const txt = (el.textContent || '').trim();
    if (txt.length < 2) continue;
    const r = el.getBoundingClientRect();
    if (r.width < 4 || r.height < 4 || r.bottom < 0 || r.top > vh) continue;
    textTotal++;
    const cs = getComputedStyle(el);
    const ff = (cs.fontFamily || '').toLowerCase();
    const hasFont = /ttrlcustomfont/i.test(ff) || (targetFontName && ff.includes(targetFontName));
    if (hasFont) textUsingCustomFont++;
    const [tr, tg, tb] = parseRgba(targetTextRgb || '');
    const [er, eg, eb] = parseRgba(cs.color);
    // Note: ignore modal dialog (e.g. login prompt) when checking text color match if needed,
    // still check overall visible text coverage >= 85%
    const colorMatch = targetTextRgb && (
      (Math.abs(tr - er) <= 12 && Math.abs(tg - eg) <= 12 && Math.abs(tb - eb) <= 12)
      || (ca_color => ca_color < 0.99 && Math.abs(tr - er) <= 20 && Math.abs(tg - eg) <= 20 && Math.abs(tb - eb) <= 20)(parseRgba(cs.color)[3])
    );
    if (colorMatch) textMatchingAccentOrColor++;
    else if (targetTextRgb && sampleUnstyledText.length < 15) {
      sampleUnstyledText.push({
        tag: el.tagName.toLowerCase(),
        e2e: el.getAttribute('data-e2e') || '',
        cls: String(el.className || '').slice(0, 60),
        color: cs.color,
        font: (cs.fontFamily || '').slice(0, 50),
        text: txt.slice(0, 32)
      });
    }
  }

  // Check background elements & canvases
  const bgEffect = document.getElementById('ttrl-bg-effect');
  const canvases = bgEffect ? Array.from(bgEffect.querySelectorAll('canvas')) : [];
  const canvasInfo = canvases.map(c => {
    const r = c.getBoundingClientRect();
    return { w: c.width, h: c.height, rw: Math.round(r.width), rh: Math.round(r.height) };
  });
  const bgImgLayer = document.getElementById('ttrl-bg-image-layer');
  const bgScrim = document.getElementById('ttrl-bg-scrim');

  // Check Shadow DOM Studio panel
  const uiHost = document.getElementById('__ttrl_ui_host');
  const sr = uiHost && uiHost.shadowRoot;
  const studioInfo = sr ? {
    panelOpen: sr.getElementById('ttrl-panel-wrap')?.classList.contains('open') || false,
    tabsCount: sr.querySelectorAll('.tab-btn').length,
    presetCards: sr.querySelectorAll('.preset-card').length,
    fontOptions: sr.getElementById('ttrl-font-select')?.options?.length || 0,
    bgOptions: sr.getElementById('ttrl-bg-select')?.options?.length || 0,
    shaderOptions: sr.getElementById('ttrl-shader-select')?.options?.length || 0,
    hudVisible: getComputedStyle(sr.getElementById('ttrl-hud')).display !== 'none'
  } : null;

  const shaderOverlayPresent = Boolean(document.getElementById('ttrl-shader-overlay'));

  // Check loaded fonts
  const loadedFonts = [];
  try {
    for (const f of document.fonts) {
      if (f.family.includes('TtrlCustomFont')) {
        loadedFonts.push({ family: f.family, status: f.status });
      }
    }
  } catch {}

  const report = {
    tag,
    url: location.href,
    readyState: document.readyState,
    hidden: document.hidden,
    bridgeBooted: Boolean(window.__TTRL_BRIDGE_BOOTED__),
    proBooted: Boolean(window.__TTRL_PRO_BOOTED__),
    cleanEngineBooted: Boolean(window.__TTCE_BOOTED__),
    shaderOverlayPresent,
    htmlBg: rootStyle.backgroundColor,
    bodyBg: bodyStyle ? bodyStyle.backgroundColor : '',
    bgEffectPresent: Boolean(bgEffect),
    bgEffectZ: bgEffect ? getComputedStyle(bgEffect).zIndex : '',
    bgEffectCanvases: canvasInfo,
    bgImagePresent: Boolean(bgImgLayer),
    bgImageHasDataUri: Boolean(bgImgLayer && (bgImgLayer.style.backgroundImage || '').includes('data:image/')),
    bgScrimPresent: Boolean(bgScrim),
    opaqueBlockersCount: opaqueBlockers.length,
    opaqueBlockers,
    textTotal,
    textUsingCustomFont,
    textMatchingTargetColor: textMatchingAccentOrColor,
    targetTextRgb,
    sampleUnstyledText,
    loadedFonts,
    studioInfo,
    cssVarsCount: Object.keys(cssVars).length,
    cssVarsSample: Object.fromEntries(Object.entries(cssVars).slice(0, 40))
  };

  window.ipc && window.ipc.postMessage(JSON.stringify({ __e2e_probe: true, tag, report }));
})"#;

pub fn run_e2e_suite(base_dir: &Path, cfg: &LauncherConfig, out_dir: PathBuf) -> i32 {
    let _ = fs::create_dir_all(&out_dir);
    let base_dir_owned = base_dir.to_path_buf();
    let themes_dir = base_dir.join("themes");
    let assets_dir = base_dir.join("assets");
    let plugins_dir = base_dir.join("plugins");
    ensure_default_themes(&themes_dir);

    // Strictly isolated E2E profile: NEVER touches user's logged-in data/webview2-profile or config.toml!
    let e2e_profile_dir = base_dir.join("data").join("e2e-profile");
    let _ = fs::create_dir_all(&e2e_profile_dir);

    let mut run_cfg = cfg.clone();
    run_cfg.network.filter_mode = FilterMode::Off;
    apply_preset_by_id(&mut run_cfg, "native");

    let event_loop = EventLoopBuilder::<E2eEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    // Off-screen invisible window: ZERO taskbar icon, ZERO focus steal, full 1360x860 WebView2 D3D11 rendering!
    let window = WindowBuilder::new()
        .with_title("TikTok Launcher E2E (Hidden)")
        .with_inner_size(LogicalSize::new(1360u32, 860u32))
        .with_position(PhysicalPosition::new(-32000i32, -32000i32))
        .with_decorations(false)
        .with_skip_taskbar(true)
        .with_focused(false)
        .with_visible(true)
        .build(&event_loop)
        .expect("failed to build hidden E2E window");

    let initial_css = load_theme_css(&themes_dir, &run_cfg.engine.active_theme);
    let init_script = build_init_script(base_dir, &run_cfg, &initial_css);
    let chromium_args = run_cfg.build_chromium_args();

    let mut web_context = WebContext::new(Some(e2e_profile_dir.clone()));

    let ipc_proxy = proxy.clone();
    let mut builder = WebViewBuilder::new_with_web_context(&mut web_context)
        .with_url(&run_cfg.window.start_url)
        .with_theme(Theme::Dark)
        .with_devtools(false)
        .with_initialization_script(&init_script)
        .with_ipc_handler(move |req| {
            if let Ok(val) = serde_json::from_str::<Value>(req.body())
                && val.get("__e2e_probe").and_then(|v| v.as_bool()) == Some(true)
            {
                let tag = val
                    .get("tag")
                    .and_then(|v| v.as_str())
                    .unwrap_or("unknown")
                    .to_string();
                let report = val.get("report").cloned().unwrap_or(Value::Null);
                let _ = ipc_proxy.send_event(E2eEvent::ProbeResult(tag, report));
                return;
            }
            // Also accept standard IPC commands like Ready without breaking
            let _ = serde_json::from_str::<IpcCommand>(req.body());
        });

    if !chromium_args.is_empty() {
        builder = builder.with_additional_browser_args(chromium_args);
    }

    let webview = builder.build(&window).expect("failed to build E2E WebView2");

    let filter_state = NetworkFilterState::new(FilterMode::Off);
    let mut filter_controller = NetworkFilterController::attach(&webview, filter_state.clone()).ok();
    if let Some(ctrl) = filter_controller.as_mut() {
        ctrl.sync_patterns(filter_state.active_webview_patterns());
    }
    let _ = attach_passive_engagement_monitor(&webview, filter_state.clone(), |_| {});

    // Ticker + 65s hard watchdog so E2E NEVER hangs
    let tick_proxy = proxy.clone();
    std::thread::spawn(move || {
        let start = Instant::now();
        loop {
            std::thread::sleep(Duration::from_millis(600));
            if start.elapsed() > Duration::from_secs(65) {
                let _ = tick_proxy.send_event(E2eEvent::Timeout);
                break;
            }
            if tick_proxy.send_event(E2eEvent::StepTick).is_err() {
                break;
            }
        }
    });

    let mut stage = Stage::WaitPageLoad;
    let mut stage_started = Instant::now();
    let mut awaiting_async = false;
    let mut probes: serde_json::Map<String, Value> = serde_json::Map::new();
    let mut screenshots: serde_json::Map<String, Value> = serde_json::Map::new();

    let report_path = out_dir.join("e2e_report.json");
    let out_dir_clone = out_dir.clone();

    let run_probe = |wv: &wry::WebView, tag: &str| {
        let tag_json = serde_json::to_string(tag).unwrap_or_else(|_| "\"probe\"".into());
        let script = format!("{E2E_PROBE_JS}({tag_json});");
        let _ = wv.evaluate_script(&script);
    };

    let take_snap =
        move |wv: &wry::WebView, name: &str, pxy: &tao::event_loop::EventLoopProxy<E2eEvent>| {
        let png_path = out_dir_clone.join(format!("{name}.png"));
        let name_owned = name.to_string();
        let pxy_c = pxy.clone();
        capture_preview_png(wv, &png_path, move |res| {
            let _ = pxy_c.send_event(E2eEvent::ScreenshotDone(name_owned, res));
        });
    };

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;

        match event {
            Event::UserEvent(E2eEvent::Timeout) => {
                let fail_json = json!({
                    "status": "TIMEOUT",
                    "last_stage": format!("{stage:?}"),
                    "probes": probes,
                    "screenshots": screenshots
                });
                let _ = fs::write(
                    &report_path,
                    serde_json::to_string_pretty(&fail_json).unwrap_or_default(),
                );
                println!("{}", serde_json::to_string_pretty(&fail_json).unwrap_or_default());
                std::process::exit(1);
            }
            Event::UserEvent(E2eEvent::ProbeResult(tag, report)) => {
                awaiting_async = false;
                probes.insert(tag, report);
                stage = match stage {
                    Stage::ProbeNative => Stage::SnapNative,
                    Stage::ProbeAurora => Stage::SnapAurora,
                    Stage::ProbeTerminal => Stage::SnapTerminal,
                    Stage::ProbeStudio => Stage::SnapStudio,
                    other => other,
                };
                stage_started = Instant::now();
            }
            Event::UserEvent(E2eEvent::ScreenshotDone(name, res)) => {
                awaiting_async = false;
                let png_path = out_dir.join(format!("{name}.png"));
                let size = fs::metadata(&png_path).map(|m| m.len()).unwrap_or(0);
                screenshots.insert(
                    name,
                    json!({
                        "ok": res.is_ok(),
                        "bytes": size,
                        "path": png_path.display().to_string(),
                        "err": res.err()
                    }),
                );
                stage = match stage {
                    Stage::SnapNative => Stage::ApplyAurora,
                    Stage::SnapAurora => Stage::ApplyTerminal,
                    Stage::SnapTerminal => Stage::OpenStudio,
                    Stage::SnapStudio => Stage::TestFiltersAndFinish,
                    other => other,
                };
                stage_started = Instant::now();
            }
            Event::UserEvent(E2eEvent::StepTick) => {
                if awaiting_async {
                    return;
                }
                match stage {
                    Stage::WaitPageLoad => {
                        if stage_started.elapsed() >= Duration::from_secs(7) {
                            // Push initial native state & theme
                            let payload = crate::build_state_payload(
                                &base_dir_owned,
                                &run_cfg,
                                &themes_dir,
                                &assets_dir,
                                &plugins_dir,
                                &e2e_profile_dir,
                                false,
                                None,
                                &filter_state,
                                None,
                                None,
                                Vec::new(),
                            );
                            let _ = webview.evaluate_script(&crate::ipc::build_state_push_js(&payload));
                            push_appearance_and_effect(&webview, &assets_dir, &run_cfg);
                            stage = Stage::ProbeNative;
                            stage_started = Instant::now();
                        }
                    }
                    Stage::ProbeNative => {
                        if stage_started.elapsed() >= Duration::from_millis(1200) {
                            awaiting_async = true;
                            run_probe(&webview, "01_native");
                        }
                    }
                    Stage::SnapNative => {
                        awaiting_async = true;
                        take_snap(&webview, "01_native", &proxy);
                    }
                    Stage::ApplyAurora => {
                        apply_preset_by_id(&mut run_cfg, "aurora-cyber");
                        push_appearance_and_effect(&webview, &assets_dir, &run_cfg);
                        stage = Stage::ProbeAurora;
                        stage_started = Instant::now();
                    }
                    Stage::ProbeAurora => {
                        if stage_started.elapsed() >= Duration::from_millis(1600) {
                            awaiting_async = true;
                            run_probe(&webview, "02_aurora_cyber");
                        }
                    }
                    Stage::SnapAurora => {
                        awaiting_async = true;
                        take_snap(&webview, "02_aurora_cyber", &proxy);
                    }
                    Stage::ApplyTerminal => {
                        apply_preset_by_id(&mut run_cfg, "phosphor-terminal");
                        push_appearance_and_effect(&webview, &assets_dir, &run_cfg);
                        stage = Stage::ProbeTerminal;
                        stage_started = Instant::now();
                    }
                    Stage::ProbeTerminal => {
                        if stage_started.elapsed() >= Duration::from_millis(1600) {
                            awaiting_async = true;
                            run_probe(&webview, "03_phosphor_terminal");
                        }
                    }
                    Stage::SnapTerminal => {
                        awaiting_async = true;
                        take_snap(&webview, "03_phosphor_terminal", &proxy);
                    }
                    Stage::OpenStudio => {
                        let payload = crate::build_state_payload(
                            &base_dir_owned,
                            &run_cfg,
                            &themes_dir,
                            &assets_dir,
                            &plugins_dir,
                            &e2e_profile_dir,
                            false,
                            None,
                            &filter_state,
                            None,
                            None,
                            Vec::new(),
                        );
                        let _ = webview.evaluate_script(&crate::ipc::build_state_push_js(&payload));
                        let _ = webview.evaluate_script(
                            "window.__TTRL_SET_PANEL_OPEN__ && window.__TTRL_SET_PANEL_OPEN__(true);",
                        );
                        stage = Stage::ProbeStudio;
                        stage_started = Instant::now();
                    }
                    Stage::ProbeStudio => {
                        if stage_started.elapsed() >= Duration::from_millis(900) {
                            awaiting_async = true;
                            run_probe(&webview, "04_studio_panel");
                        }
                    }
                    Stage::SnapStudio => {
                        awaiting_async = true;
                        take_snap(&webview, "04_studio_panel", &proxy);
                    }
                    Stage::TestFiltersAndFinish => {
                        let mut off_n = 0;
                        let mut safe_n = 0;
                        let mut strict_n = 0;
                        let mut bypass_n = 0;
                        let mut has_star = false;

                        if let Some(ctrl) = filter_controller.as_mut() {
                            filter_state.set_mode(FilterMode::Off);
                            ctrl.sync_patterns(filter_state.active_webview_patterns());
                            off_n = ctrl.registered_patterns().len();

                            filter_state.set_mode(FilterMode::Safe);
                            ctrl.sync_patterns(filter_state.active_webview_patterns());
                            safe_n = ctrl.registered_patterns().len();
                            has_star |= ctrl.registered_patterns().iter().any(|p| p == "*");

                            filter_state.set_mode(FilterMode::Strict);
                            ctrl.sync_patterns(filter_state.active_webview_patterns());
                            strict_n = ctrl.registered_patterns().len();
                            has_star |= ctrl.registered_patterns().iter().any(|p| p == "*");

                            filter_state.toggle_bypass();
                            ctrl.sync_patterns(filter_state.active_webview_patterns());
                            bypass_n = ctrl.registered_patterns().len();

                            filter_state.toggle_bypass();
                            filter_state.set_mode(FilterMode::Off);
                            ctrl.sync_patterns(filter_state.active_webview_patterns());
                        }

                        let filter_checks = json!({
                            "off_patterns": off_n,
                            "safe_patterns": safe_n,
                            "strict_patterns": strict_n,
                            "bypass_patterns": bypass_n,
                            "wildcard_star_used": has_star
                        });

                        let asset_counts = verify_assets_on_disk(&assets_dir);

                        let aurora = probes.get("02_aurora_cyber");
                        let term = probes.get("03_phosphor_terminal");
                        let studio = probes.get("04_studio_panel");

                        let mut failures: Vec<String> = Vec::new();

                        let check_bool = |name: &str, cond: bool, fails: &mut Vec<String>| {
                            if !cond {
                                fails.push(name.to_string());
                            }
                        };

                        check_bool("assets_6_system_fonts", asset_counts.system_fonts >= 6, &mut failures);
                        check_bool("assets_6_mit_shaders", asset_counts.shaders >= 6, &mut failures);
                        check_bool("builtin_presets_8", builtin_presets().len() == 8, &mut failures);
                        check_bool(
                            "filters_zero_wildcard",
                            !has_star && off_n == 0 && safe_n > 0 && strict_n > safe_n && bypass_n == 0,
                            &mut failures,
                        );

                        if let Some(p) = aurora {
                            check_bool("aurora_bridge_booted", p["bridgeBooted"].as_bool() == Some(true), &mut failures);
                            check_bool("aurora_clean_engine_booted", p["cleanEngineBooted"].as_bool() == Some(true), &mut failures);
                            check_bool(
                                "aurora_glsl_canvas_mounted",
                                p["bgEffectCanvases"].as_array().is_some_and(|a| {
                                    a.len() == 1 && a[0]["rw"].as_u64().unwrap_or(0) > 500
                                }),
                                &mut failures,
                            );
                            check_bool(
                                "aurora_no_opaque_viewport_blockers",
                                p["opaqueBlockersCount"].as_u64().unwrap_or(99) == 0,
                                &mut failures,
                            );
                            let total = p["textTotal"].as_u64().unwrap_or(0);
                            let colored = p["textMatchingTargetColor"].as_u64().unwrap_or(0);
                            let fonted = p["textUsingCustomFont"].as_u64().unwrap_or(0);
                            check_bool("aurora_text_nodes_present", total >= 5, &mut failures);
                            check_bool(
                                "aurora_font_coverage_ge_85pct",
                                total > 0 && fonted * 100 >= total * 85,
                                &mut failures,
                            );
                            check_bool(
                                "aurora_text_color_coverage_ge_75pct",
                                total > 0 && colored * 100 >= total * 75,
                                &mut failures,
                            );
                        } else {
                            failures.push("missing_probe_02_aurora_cyber".into());
                        }

                        if let Some(p) = term {
                            check_bool(
                                "terminal_starfield_single_canvas",
                                p["bgEffectCanvases"].as_array().is_some_and(|a| a.len() == 1),
                                &mut failures,
                            );
                            check_bool(
                                "terminal_crt_overlay_mounted",
                                p["shaderOverlayPresent"].as_bool() == Some(true),
                                &mut failures,
                            );
                            check_bool(
                                "terminal_no_opaque_viewport_blockers",
                                p["opaqueBlockersCount"].as_u64().unwrap_or(99) == 0,
                                &mut failures,
                            );
                        } else {
                            failures.push("missing_probe_03_phosphor_terminal".into());
                        }

                        if let Some(p) = studio {
                            check_bool("studio_panel_opened", p["studioInfo"]["panelOpen"].as_bool() == Some(true), &mut failures);
                            check_bool("studio_pro_modules_booted", p["proBooted"].as_bool() == Some(true), &mut failures);
                            check_bool("studio_6_tabs", p["studioInfo"]["tabsCount"].as_u64() == Some(6), &mut failures);
                            check_bool(
                                "studio_8_presets",
                                p["studioInfo"]["presetCards"].as_u64().unwrap_or(0) >= 8,
                                &mut failures,
                            );
                            check_bool(
                                "studio_7_font_options",
                                p["studioInfo"]["fontOptions"].as_u64().unwrap_or(0) >= 7,
                                &mut failures,
                            );
                            check_bool(
                                "studio_7_bg_options",
                                p["studioInfo"]["bgOptions"].as_u64().unwrap_or(0) >= 7,
                                &mut failures,
                            );
                            check_bool(
                                "studio_7_shader_options",
                                p["studioInfo"]["shaderOptions"].as_u64().unwrap_or(0) >= 7,
                                &mut failures,
                            );
                        } else {
                            failures.push("missing_probe_04_studio_panel".into());
                        }

                        let b1 = fs::read(out_dir.join("01_native.png")).unwrap_or_default();
                        let b2 = fs::read(out_dir.join("02_aurora_cyber.png")).unwrap_or_default();
                        let b3 = fs::read(out_dir.join("03_phosphor_terminal.png")).unwrap_or_default();
                        check_bool("screenshots_non_empty", b1.len() > 5000 && b2.len() > 5000 && b3.len() > 5000, &mut failures);
                        check_bool("pixels_changed_aurora_vs_native", b1 != b2, &mut failures);
                        check_bool("pixels_changed_terminal_vs_aurora", b2 != b3, &mut failures);

                        let passed = failures.is_empty();
                        let summary = json!({
                            "status": if passed { "PASS" } else { "FAIL" },
                            "failures": failures,
                            "filter_checks": filter_checks,
                            "screenshots": screenshots,
                            "probes": probes
                        });
                        let pretty = serde_json::to_string_pretty(&summary).unwrap_or_default();
                        let _ = fs::write(&report_path, &pretty);

                        let compact = json!({
                            "status": if passed { "PASS" } else { "FAIL" },
                            "failures": summary["failures"],
                            "filter_checks": summary["filter_checks"],
                            "report_path": report_path.display().to_string(),
                            "aurora_summary": aurora.map(|p| json!({
                                "opaqueBlockersCount": p["opaqueBlockersCount"],
                                "textTotal": p["textTotal"],
                                "textUsingCustomFont": p["textUsingCustomFont"],
                                "textMatchingTargetColor": p["textMatchingTargetColor"],
                                "bgEffectCanvases": p["bgEffectCanvases"],
                                "cssVarsCount": p["cssVarsCount"]
                            }))
                        });
                        println!("{}", serde_json::to_string_pretty(&compact).unwrap_or_default());

                        stage = Stage::Done;
                        std::process::exit(if passed { 0 } else { 1 });
                    }
                    Stage::Done => {
                        *control_flow = ControlFlow::Exit;
                    }
                }
            }
            _ => {}
        }
    });
}

const FORYOU_AUDIT_JS: &str = r#"(function(tag, measureMs) {
  function runAudit() {
    // 1. Inspect active video and its entire ancestor/sibling chain (pillarbox discovery)
    const videos = Array.from(document.querySelectorAll('video'));
    let activeVideo = null;
    let bestArea = 0;
    for (const v of videos) {
      const r = v.getBoundingClientRect();
      const area = r.width * r.height;
      if (area > bestArea) {
        bestArea = area;
        activeVideo = v;
      }
    }

    const chain = [];
    if (activeVideo) {
      let cur = activeVideo;
      for (let depth = 0; depth < 12 && cur && cur !== document.body; depth++) {
        const r = cur.getBoundingClientRect();
        const cs = getComputedStyle(cur);
        const sibs = [];
        if (cur.parentElement && depth <= 6) {
          for (const ch of cur.parentElement.children) {
            if (ch === cur) continue;
            const cr = ch.getBoundingClientRect();
            const ccs = getComputedStyle(ch);
            if (cr.width > 200 && cr.height > 200) {
              sibs.push({
                tag: ch.tagName.toLowerCase(),
                cls: String(ch.className || '').slice(0, 90),
                e2e: ch.getAttribute('data-e2e') || '',
                w: Math.round(cr.width),
                h: Math.round(cr.height),
                bg: ccs.backgroundColor,
                bgImg: (ccs.backgroundImage || '').slice(0, 60),
                filter: ccs.filter,
                backdrop: ccs.backdropFilter,
                opacity: ccs.opacity,
                z: ccs.zIndex
              });
            }
          }
        }
        chain.push({
          depth,
          tag: cur.tagName.toLowerCase(),
          cls: String(cur.className || '').slice(0, 100),
          e2e: cur.getAttribute('data-e2e') || '',
          x: Math.round(r.left),
          y: Math.round(r.top),
          w: Math.round(r.width),
          h: Math.round(r.height),
          bg: cs.backgroundColor,
          bgImg: (cs.backgroundImage || '').slice(0, 60),
          filter: cs.filter,
          backdrop: cs.backdropFilter,
          radius: cs.borderRadius,
          overflow: cs.overflow,
          sibs
        });
        cur = cur.parentElement;
      }
    }

    // Also count all elements currently using backdrop-filter or filter:blur
    let backdropCount = 0;
    let blurFilterCount = 0;
    const heavyLayers = [];
    for (const el of document.querySelectorAll('*')) {
      const cs = getComputedStyle(el);
      const hasBackdrop = cs.backdropFilter && cs.backdropFilter !== 'none';
      const hasBlur = cs.filter && cs.filter.includes('blur');
      if (hasBackdrop) backdropCount++;
      if (hasBlur) blurFilterCount++;
      if ((hasBackdrop || hasBlur) && heavyLayers.length < 20) {
        const r = el.getBoundingClientRect();
        heavyLayers.push({
          tag: el.tagName.toLowerCase(),
          id: el.id || '',
          cls: String(el.className || '').slice(0, 75),
          e2e: el.getAttribute('data-e2e') || '',
          w: Math.round(r.width),
          h: Math.round(r.height),
          backdrop: cs.backdropFilter,
          filter: cs.filter
        });
      }
    }

    // 2. Measure real RAF frame times + droppedVideoFrames for measureMs
    const deltas = [];
    let last = performance.now();
    const start = last;
    const q0 = activeVideo && activeVideo.getVideoPlaybackQuality ? activeVideo.getVideoPlaybackQuality() : null;
    const dropped0 = q0 ? q0.droppedVideoFrames : 0;
    const totalV0 = q0 ? q0.totalVideoFrames : 0;

    function step(now) {
      deltas.push(now - last);
      last = now;
      if (now - start < measureMs) {
        requestAnimationFrame(step);
      } else {
        const sorted = [...deltas].sort((a, b) => a - b);
        const avg = deltas.reduce((s, x) => s + x, 0) / Math.max(1, deltas.length);
        const p50 = sorted[Math.floor(sorted.length * 0.5)] || 0;
        const p95 = sorted[Math.floor(sorted.length * 0.95)] || 0;
        const max = sorted[sorted.length - 1] || 0;
        const jank20 = deltas.filter(d => d > 20).length;
        const jank33 = deltas.filter(d => d > 33.3).length;
        const q1 = activeVideo && activeVideo.getVideoPlaybackQuality ? activeVideo.getVideoPlaybackQuality() : null;
        const report = {
          tag,
          url: location.href,
          videoCount: videos.length,
          pillarboxPointStack: (() => {
            const root = document.getElementById('column-list-container') || document.querySelector('[data-e2e="feed-video"]') || document.body;
            const out = [];
            for (const el of root.querySelectorAll('*')) {
              const r = el.getBoundingClientRect();
              if (r.width < 500 || r.height < 400) continue;
              const cs = getComputedStyle(el);
              if (cs.display === 'none' || cs.visibility === 'hidden' || cs.opacity === '0') continue;
              const bef = getComputedStyle(el, '::before');
              const aft = getComputedStyle(el, '::after');
              const interesting = (
                el.tagName === 'CANVAS' ||
                el.tagName === 'IMG' ||
                (cs.backgroundColor && cs.backgroundColor !== 'rgba(0, 0, 0, 0)') ||
                (cs.backgroundImage && cs.backgroundImage !== 'none') ||
                (bef.content !== 'none' && ((bef.backgroundColor && bef.backgroundColor !== 'rgba(0, 0, 0, 0)') || (bef.backgroundImage && bef.backgroundImage !== 'none'))) ||
                (aft.content !== 'none' && ((aft.backgroundColor && aft.backgroundColor !== 'rgba(0, 0, 0, 0)') || (aft.backgroundImage && aft.backgroundImage !== 'none')))
              );
              if (interesting) {
                out.push({
                  tag: el.tagName.toLowerCase(),
                  id: el.id || '',
                  cls: String(el.className || '').slice(0, 90),
                  e2e: el.getAttribute('data-e2e') || '',
                  rect: `${Math.round(r.left)},${Math.round(r.top)} ${Math.round(r.width)}x${Math.round(r.height)}`,
                  pe: cs.pointerEvents,
                  bg: cs.backgroundColor,
                  bgImg: (cs.backgroundImage || '').slice(0, 80),
                  src: (el.getAttribute && (el.getAttribute('src') || '').slice(0, 60)) || '',
                  before: bef.content !== 'none' ? `${bef.backgroundColor} | ${bef.backgroundImage.slice(0,50)}` : '',
                  after: aft.content !== 'none' ? `${aft.backgroundColor} | ${aft.backgroundImage.slice(0,50)}` : ''
                });
              }
            }
            return out;
          })(),
          activeVideo: activeVideo ? {
            vw: activeVideo.videoWidth,
            vh: activeVideo.videoHeight,
            paused: activeVideo.paused,
            rect: (() => { const r = activeVideo.getBoundingClientRect(); return { x: Math.round(r.left), y: Math.round(r.top), w: Math.round(r.width), h: Math.round(r.height) }; })()
          } : null,
          perf: {
            frames: deltas.length,
            avgMs: Number(avg.toFixed(2)),
            avgFps: Number((1000 / Math.max(1, avg)).toFixed(1)),
            p50Ms: Number(p50.toFixed(2)),
            p95Ms: Number(p95.toFixed(2)),
            maxMs: Number(max.toFixed(2)),
            jankOver20ms: jank20,
            jankOver33ms: jank33,
            droppedVideoFrames: q1 ? (q1.droppedVideoFrames - dropped0) : -1,
            totalVideoFrames: q1 ? (q1.totalVideoFrames - totalV0) : -1
          },
          backdropCount,
          blurFilterCount,
          heavyLayers,
          chain
        };
        window.ipc && window.ipc.postMessage(JSON.stringify({ __e2e_probe: true, tag, report }));
      }
    }
    requestAnimationFrame(step);
  }
  runAudit();
})"#;

pub fn run_foryou_audit(base_dir: &Path, cfg: &LauncherConfig, out_dir: PathBuf) -> i32 {
    let _ = fs::create_dir_all(&out_dir);
    let themes_dir = base_dir.join("themes");
    let assets_dir = base_dir.join("assets");
    ensure_default_themes(&themes_dir);

    let e2e_profile_dir = base_dir.join("data").join("e2e-profile");
    let _ = fs::create_dir_all(&e2e_profile_dir);

    let mut run_cfg = cfg.clone();
    run_cfg.window.start_url = "https://www.tiktok.com/foryou".to_string();
    run_cfg.network.filter_mode = FilterMode::Off;

    let event_loop = EventLoopBuilder::<E2eEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let window = WindowBuilder::new()
        .with_title("TikTok Launcher ForYou Audit (Hidden)")
        .with_inner_size(LogicalSize::new(1360u32, 860u32))
        .with_position(PhysicalPosition::new(-32000i32, -32000i32))
        .with_decorations(false)
        .with_skip_taskbar(true)
        .with_focused(false)
        .with_visible(true)
        .build(&event_loop)
        .expect("failed to build hidden audit window");

    let initial_css = load_theme_css(&themes_dir, &run_cfg.engine.active_theme);
    let init_script = build_init_script(base_dir, &run_cfg, &initial_css);
    let chromium_args = run_cfg.build_chromium_args();

    let mut web_context = WebContext::new(Some(e2e_profile_dir.clone()));

    let ipc_proxy = proxy.clone();
    let mut builder = WebViewBuilder::new_with_web_context(&mut web_context)
        .with_url(&run_cfg.window.start_url)
        .with_theme(Theme::Dark)
        .with_devtools(false)
        .with_initialization_script(&init_script)
        .with_ipc_handler(move |req| {
            if let Ok(val) = serde_json::from_str::<Value>(req.body())
                && val.get("__e2e_probe").and_then(|v| v.as_bool()) == Some(true)
            {
                let tag = val
                    .get("tag")
                    .and_then(|v| v.as_str())
                    .unwrap_or("audit")
                    .to_string();
                let report = val.get("report").cloned().unwrap_or(Value::Null);
                let _ = ipc_proxy.send_event(E2eEvent::ProbeResult(tag, report));
            }
        });

    if !chromium_args.is_empty() {
        builder = builder.with_additional_browser_args(chromium_args);
    }

    let webview = builder.build(&window).expect("failed to build audit WebView2");

    let tick_proxy = proxy.clone();
    std::thread::spawn(move || {
        let start = Instant::now();
        loop {
            std::thread::sleep(Duration::from_millis(600));
            if start.elapsed() > Duration::from_secs(50) {
                let _ = tick_proxy.send_event(E2eEvent::Timeout);
                break;
            }
            if tick_proxy.send_event(E2eEvent::StepTick).is_err() {
                break;
            }
        }
    });

    let mut step = 0u8;
    let mut started = Instant::now();
    let mut awaiting = false;
    let mut results: serde_json::Map<String, Value> = serde_json::Map::new();
    let out_dir_c = out_dir.clone();

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;
        match event {
            Event::UserEvent(E2eEvent::Timeout) => {
                println!("{{\"status\":\"TIMEOUT\",\"step\":{step}}}");
                std::process::exit(1);
            }
            Event::UserEvent(E2eEvent::ProbeResult(tag, report)) => {
                awaiting = false;
                results.insert(tag, report);
                step += 1;
                started = Instant::now();
            }
            Event::UserEvent(E2eEvent::ScreenshotDone(name, res)) => {
                awaiting = false;
                results.insert(
                    format!("snap_{name}"),
                    json!({"ok": res.is_ok(), "err": res.err()}),
                );
                step += 1;
                started = Instant::now();
            }
            Event::UserEvent(E2eEvent::StepTick) => {
                if awaiting {
                    return;
                }
                match step {
                    0 => {
                        if started.elapsed() >= Duration::from_secs(7) {
                            // Try dismissing login modal ("Pular") and clicking "Para voce" if on Explore
                            let _ = webview.evaluate_script(r#"
                                (() => {
                                  for (const el of document.querySelectorAll('div, button, a, span')) {
                                    const t = (el.textContent || '').trim();
                                    if (t === 'Pular' || t === 'Skip' || t === 'Continue as guest') { el.click(); break; }
                                  }
                                  setTimeout(() => {
                                    const fy = document.querySelector('[data-e2e="nav-foryou"], a[href="/foryou"], a[href="/"]');
                                    if (fy && !document.querySelector('video')) fy.click();
                                  }, 800);
                                })();
                            "#);
                            step = 1;
                            started = Instant::now();
                        }
                    }
                    1 => {
                        if started.elapsed() >= Duration::from_secs(4) {
                            // State A: Native baseline (no effect)
                            apply_preset_by_id(&mut run_cfg, "native");
                            push_appearance_and_effect(&webview, &assets_dir, &run_cfg);
                            step = 2;
                            started = Instant::now();
                        }
                    }
                    2 => {
                        if started.elapsed() >= Duration::from_millis(1200) {
                            awaiting = true;
                            let _ = webview.evaluate_script(&format!("{FORYOU_AUDIT_JS}('native_baseline', 2500);"));
                        }
                    }
                    3 => {
                        // State B: Aurora Cyber MIT preset
                        apply_preset_by_id(&mut run_cfg, "aurora-cyber");
                        push_appearance_and_effect(&webview, &assets_dir, &run_cfg);
                        step = 4;
                        started = Instant::now();
                    }
                    4 => {
                        if started.elapsed() >= Duration::from_millis(1500) {
                            awaiting = true;
                            let _ = webview.evaluate_script(&format!("{FORYOU_AUDIT_JS}('aurora_cyber_current', 2500);"));
                        }
                    }
                    5 => {
                        awaiting = true;
                        let png_path = out_dir_c.join("foryou_aurora_cyber.png");
                        let pxy = proxy.clone();
                        capture_preview_png(&webview, &png_path, move |res| {
                            let _ = pxy.send_event(E2eEvent::ScreenshotDone("foryou_aurora_cyber".into(), res));
                        });
                    }
                    _ => {
                        let out_file = out_dir.join("foryou_audit.json");
                        let pretty = serde_json::to_string_pretty(&results).unwrap_or_default();
                        let _ = fs::write(&out_file, &pretty);
                        println!("{pretty}");
                        std::process::exit(0);
                    }
                }
            }
            _ => {}
        }
    });
}

// ---------------------------------------------------------------------------
// DOM Selector Health Doctor (`--doctor` — #12)
// ---------------------------------------------------------------------------
const DOCTOR_PROBE_JS: &str = r#"(function() {
  const checks = {
    app_root: document.querySelectorAll('#app, #main-content-homepage_hot, main').length,
    sidebar_nav: document.querySelectorAll('[data-e2e="nav-foryou"], [class*="SideNav"]').length,
    video_elements: document.querySelectorAll('video').length,
    tux_text_nodes: document.querySelectorAll('.TUXText, .TUXButton-label, [data-e2e="video-desc"]').length,
    base_body_containers: document.querySelectorAll('div[class*="BaseBodyContainer"], div[class*="DivBodyContainer"]').length,
    pillarbox_ambient: document.querySelectorAll('[data-e2e="anchoring-ambient"], [class*="DivAmbientLayer"], [class*="DivExtractedGradient"], canvas[class*="CanvasMediaCard"]').length,
    bridge_booted: Boolean(window.__TTRL_BRIDGE_BOOTED__),
    pro_booted: Boolean(window.__TTRL_PRO_BOOTED__),
    plugin_sdk_v2: Boolean(window.TikTokRust && window.TikTokRust.api && typeof window.TikTokRust.api.onVideoChange === 'function'),
    selectors_override_loaded: Boolean(document.getElementById('ttrl-selectors-override'))
  };
  const warnings = [];
  if (checks.app_root === 0) warnings.push('app_root nao encontrado — TikTok pode ter mudado o container principal');
  if (checks.sidebar_nav === 0) warnings.push('sidebar_nav nao encontrado — conferir seletores de sidebar em selectors_override.toml');
  if (checks.tux_text_nodes === 0) warnings.push('tux_text_nodes == 0 — TikTok pode ter renomeado .TUXText/.TUXButton-label');
  if (!checks.bridge_booted || !checks.pro_booted || !checks.plugin_sdk_v2) warnings.push('engine JS nao inicializou completamente');
  const report = {
    status: warnings.length === 0 ? 'HEALTHY' : 'DEGRADED',
    url: location.href,
    readyState: document.readyState,
    checks,
    warnings,
    hint: 'Use selectors_override.toml na pasta do launcher para hotfix instantaneo sem recompilar.'
  };
  window.ipc && window.ipc.postMessage(JSON.stringify({ __e2e_probe: true, tag: 'doctor', report }));
})();"#;

pub fn run_dom_doctor(base_dir: &Path, cfg: &LauncherConfig) -> i32 {
    let themes_dir = base_dir.join("themes");
    ensure_default_themes(&themes_dir);
    let _ = crate::selectors::ensure_default_selectors_override(base_dir);
    let sel_cfg = crate::selectors::load_selectors_override(base_dir);
    let override_css = crate::selectors::build_override_css(&sel_cfg, cfg.appearance.remove_video_pillarbox);

    let e2e_profile_dir = base_dir.join("data").join("e2e-profile");
    let _ = fs::create_dir_all(&e2e_profile_dir);

    let mut run_cfg = cfg.clone();
    run_cfg.network.filter_mode = FilterMode::Off;

    let event_loop = EventLoopBuilder::<E2eEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let window = WindowBuilder::new()
        .with_title("TikTok Launcher Doctor (Hidden)")
        .with_inner_size(LogicalSize::new(1360u32, 860u32))
        .with_position(PhysicalPosition::new(-32000i32, -32000i32))
        .with_decorations(false)
        .with_skip_taskbar(true)
        .with_focused(false)
        .with_visible(true)
        .build(&event_loop)
        .expect("failed to build hidden doctor window");

    let initial_css = load_theme_css(&themes_dir, &run_cfg.engine.active_theme);
    let init_script = build_init_script(base_dir, &run_cfg, &initial_css);
    let mut web_context = WebContext::new(Some(e2e_profile_dir));

    let ipc_proxy = proxy.clone();
    let webview = WebViewBuilder::new_with_web_context(&mut web_context)
        .with_url(&run_cfg.window.start_url)
        .with_theme(Theme::Dark)
        .with_devtools(false)
        .with_initialization_script(&init_script)
        .with_ipc_handler(move |req| {
            if let Ok(val) = serde_json::from_str::<Value>(req.body())
                && val.get("__e2e_probe").and_then(|v| v.as_bool()) == Some(true)
            {
                let report = val.get("report").cloned().unwrap_or(Value::Null);
                let _ = ipc_proxy.send_event(E2eEvent::ProbeResult("doctor".into(), report));
            }
        })
        .build(&window)
        .expect("failed to build doctor WebView2");

    let tick_proxy = proxy.clone();
    std::thread::spawn(move || {
        let start = Instant::now();
        loop {
            std::thread::sleep(Duration::from_millis(700));
            if start.elapsed() > Duration::from_secs(30) {
                let _ = tick_proxy.send_event(E2eEvent::Timeout);
                break;
            }
            if tick_proxy.send_event(E2eEvent::StepTick).is_err() {
                break;
            }
        }
    });

    let started = Instant::now();
    let mut probed = false;

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;
        match event {
            Event::UserEvent(E2eEvent::Timeout) => {
                println!(r#"{{"status":"TIMEOUT","warnings":["Timeout ao auditar DOM do TikTok"]}}"#);
                std::process::exit(1);
            }
            Event::UserEvent(E2eEvent::ProbeResult(_, report)) => {
                let pretty = serde_json::to_string_pretty(&report).unwrap_or_default();
                println!("{pretty}");
                let ok = report.get("status").and_then(|v| v.as_str()) == Some("HEALTHY");
                std::process::exit(if ok { 0 } else { 1 });
            }
            Event::UserEvent(E2eEvent::StepTick)
                if !probed && started.elapsed() >= Duration::from_secs(7) =>
            {
                probed = true;
                if !override_css.is_empty() {
                    let _ = webview
                        .evaluate_script(&crate::ipc::build_selectors_override_js(&override_css));
                }
                let _ = webview.evaluate_script(DOCTOR_PROBE_JS);
            }
            _ => {}
        }
    });
}

// ---------------------------------------------------------------------------
// Headless Showcase Screenshot Capture (`--capture-docs <dir>`)
// ---------------------------------------------------------------------------
pub fn run_capture_docs(base_dir: &Path, cfg: &LauncherConfig, out_dir: PathBuf) -> i32 {
    let _ = fs::create_dir_all(&out_dir);
    let base_dir_owned = base_dir.to_path_buf();
    let themes_dir = base_dir.join("themes");
    let assets_dir = base_dir.join("assets");
    let plugins_dir = base_dir.join("plugins");
    ensure_default_themes(&themes_dir);

    let e2e_profile_dir = base_dir.join("data").join("e2e-profile");
    let _ = fs::create_dir_all(&e2e_profile_dir);

    let mut run_cfg = cfg.clone();
    run_cfg.window.start_url = "https://www.tiktok.com/foryou".to_string();
    run_cfg.network.filter_mode = FilterMode::Off;
    apply_preset_by_id(&mut run_cfg, "aurora-cyber");
    run_cfg.appearance.remove_video_pillarbox = true;

    let event_loop = EventLoopBuilder::<E2eEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let window = WindowBuilder::new()
        .with_title("TokForge Docs Capture (Hidden)")
        .with_inner_size(LogicalSize::new(1360u32, 860u32))
        .with_position(PhysicalPosition::new(-32000i32, -32000i32))
        .with_decorations(false)
        .with_skip_taskbar(true)
        .with_focused(false)
        .with_visible(true)
        .build(&event_loop)
        .expect("failed to build hidden capture window");

    let initial_css = load_theme_css(&themes_dir, &run_cfg.engine.active_theme);
    let init_script = build_init_script(base_dir, &run_cfg, &initial_css);
    let chromium_args = run_cfg.build_chromium_args();
    let mut web_context = WebContext::new(Some(e2e_profile_dir.clone()));

    let mut builder = WebViewBuilder::new_with_web_context(&mut web_context)
        .with_url(&run_cfg.window.start_url)
        .with_theme(Theme::Dark)
        .with_devtools(false)
        .with_initialization_script(&init_script)
        .with_ipc_handler(|_| {});

    if !chromium_args.is_empty() {
        builder = builder.with_additional_browser_args(chromium_args);
    }

    let webview = builder.build(&window).expect("failed to build capture WebView2");
    let filter_state = NetworkFilterState::new(FilterMode::Off);

    let tick_proxy = proxy.clone();
    std::thread::spawn(move || {
        let start = Instant::now();
        loop {
            std::thread::sleep(Duration::from_millis(500));
            if start.elapsed() > Duration::from_secs(60) {
                let _ = tick_proxy.send_event(E2eEvent::Timeout);
                break;
            }
            if tick_proxy.send_event(E2eEvent::StepTick).is_err() {
                break;
            }
        }
    });

    let mut step = 0u8;
    let mut started = Instant::now();
    let mut awaiting = false;
    let mut snaps: serde_json::Map<String, Value> = serde_json::Map::new();
    let out_dir_c = out_dir.clone();

    let take_snap = move |wv: &wry::WebView, name: &str, pxy: &tao::event_loop::EventLoopProxy<E2eEvent>| {
        let png_path = out_dir_c.join(format!("{name}.png"));
        let name_owned = name.to_string();
        let pxy_c = pxy.clone();
        capture_preview_png(wv, &png_path, move |res| {
            let _ = pxy_c.send_event(E2eEvent::ScreenshotDone(name_owned, res));
        });
    };

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;
        match event {
            Event::UserEvent(E2eEvent::Timeout) => {
                println!("{}", json!({"status": "TIMEOUT", "step": step, "screenshots": snaps}));
                std::process::exit(1);
            }
            Event::UserEvent(E2eEvent::ScreenshotDone(name, res)) => {
                awaiting = false;
                let png_path = out_dir.join(format!("{name}.png"));
                let bytes = fs::metadata(&png_path).map(|m| m.len()).unwrap_or(0);
                snaps.insert(
                    name,
                    json!({"ok": res.is_ok(), "bytes": bytes, "path": png_path.display().to_string(), "err": res.err()}),
                );
                step += 1;
                started = Instant::now();
            }
            Event::UserEvent(E2eEvent::StepTick) => {
                if awaiting {
                    return;
                }
                match step {
                    0 => {
                        if started.elapsed() >= Duration::from_secs(7) {
                            // Dismiss guest/login/cookie modals cleanly for crisp docs screenshots
                            let _ = webview.evaluate_script(r#"
                                (() => {
                                  const dismissWords = ['Pular', 'Skip', 'Continue as guest', 'Continuar como visitante', 'Agora não', 'Not now', 'Recusar', 'Decline'];
                                  for (const el of document.querySelectorAll('div, button, a, span')) {
                                    const t = (el.textContent || '').trim();
                                    if (dismissWords.includes(t)) { el.click(); }
                                  }
                                  for (const closeBtn of document.querySelectorAll('[data-e2e="modal-close-inner-button"], [aria-label="Close"], [aria-label="Fechar"]')) {
                                    closeBtn.click();
                                  }
                                  setTimeout(() => {
                                    const fy = document.querySelector('[data-e2e="nav-foryou"], a[href="/foryou"], a[href="/"]');
                                    if (fy && !document.querySelector('video')) fy.click();
                                  }, 800);
                                })();
                            "#);
                            step = 1;
                            started = Instant::now();
                        }
                    }
                    1 => {
                        if started.elapsed() >= Duration::from_secs(3) {
                            // Ensure any remaining login/dialog overlay is dismissed and apply Aurora Cyber
                            let _ = webview.evaluate_script(r#"
                                (() => {
                                  for (const closeBtn of document.querySelectorAll('[data-e2e="modal-close-inner-button"], [aria-label="Close"], [aria-label="Fechar"]')) {
                                    closeBtn.click();
                                  }
                                  for (const dlg of document.querySelectorAll('[role="dialog"]')) {
                                    if (!dlg.closest('#__ttrl_ui_host')) dlg.remove();
                                  }
                                })();
                            "#);
                            apply_preset_by_id(&mut run_cfg, "aurora-cyber");
                            run_cfg.appearance.remove_video_pillarbox = true;
                            let payload = crate::build_state_payload(
                                &base_dir_owned,
                                &run_cfg,
                                &themes_dir,
                                &assets_dir,
                                &plugins_dir,
                                &e2e_profile_dir,
                                false,
                                None,
                                &filter_state,
                                None,
                                None,
                                Vec::new(),
                            );
                            let _ = webview.evaluate_script(&crate::ipc::build_state_push_js(&payload));
                            push_appearance_and_effect(&webview, &assets_dir, &run_cfg);
                            step = 2;
                            started = Instant::now();
                        }
                    }
                    2 => {
                        if started.elapsed() >= Duration::from_millis(1800) {
                            awaiting = true;
                            take_snap(&webview, "01-pure-video-aurora", &proxy);
                        }
                    }
                    3 => {
                        // Open TokForge Studio Tab 1 (Presets & Style)
                        let _ = webview.evaluate_script(
                            "window.__TTRL_SET_ACTIVE_TAB__ && window.__TTRL_SET_ACTIVE_TAB__('style'); window.__TTRL_SET_PANEL_OPEN__ && window.__TTRL_SET_PANEL_OPEN__(true);",
                        );
                        step = 4;
                        started = Instant::now();
                    }
                    4 => {
                        if started.elapsed() >= Duration::from_millis(1000) {
                            awaiting = true;
                            take_snap(&webview, "02-studio-presets", &proxy);
                        }
                    }
                    5 => {
                        // Switch TokForge Studio to Tab 3 (Player & Audio)
                        let _ = webview.evaluate_script(
                            "window.__TTRL_SET_ACTIVE_TAB__ && window.__TTRL_SET_ACTIVE_TAB__('player');",
                        );
                        step = 6;
                        started = Instant::now();
                    }
                    6 => {
                        if started.elapsed() >= Duration::from_millis(900) {
                            awaiting = true;
                            take_snap(&webview, "03-studio-player-audio", &proxy);
                        }
                    }
                    7 => {
                        // Close Studio and apply Phosphor Terminal + crt-subtle GLSL
                        let _ = webview.evaluate_script(
                            "window.__TTRL_SET_PANEL_OPEN__ && window.__TTRL_SET_PANEL_OPEN__(false);",
                        );
                        apply_preset_by_id(&mut run_cfg, "phosphor-terminal");
                        run_cfg.appearance.remove_video_pillarbox = true;
                        push_appearance_and_effect(&webview, &assets_dir, &run_cfg);
                        step = 8;
                        started = Instant::now();
                    }
                    8 => {
                        if started.elapsed() >= Duration::from_millis(1800) {
                            awaiting = true;
                            take_snap(&webview, "04-theme-terminal-crt", &proxy);
                        }
                    }
                    _ => {
                        let all_ok = snaps.len() == 4
                            && snaps.values().all(|v| {
                                v["ok"].as_bool() == Some(true)
                                    && v["bytes"].as_u64().unwrap_or(0) > 5000
                            });
                        let out = json!({
                            "status": if all_ok { "PASS" } else { "FAIL" },
                            "out_dir": out_dir.display().to_string(),
                            "screenshots": snaps
                        });
                        println!("{}", serde_json::to_string_pretty(&out).unwrap_or_default());
                        std::process::exit(if all_ok { 0 } else { 1 });
                    }
                }
            }
            _ => {}
        }
    });
}

// ---------------------------------------------------------------------------
// Passive Network Telemetry Auditor (`--net-audit`, read-only, zero blocking)
// ---------------------------------------------------------------------------
pub fn run_net_audit(base_dir: &Path, cfg: &LauncherConfig) -> i32 {
    use std::collections::BTreeMap;
    use std::sync::{Arc, Mutex};

    let themes_dir = base_dir.join("themes");
    ensure_default_themes(&themes_dir);
    let e2e_profile_dir = base_dir.join("data").join("e2e-profile");
    let _ = fs::create_dir_all(&e2e_profile_dir);

    let mut run_cfg = cfg.clone();
    run_cfg.window.start_url = "https://www.tiktok.com/foryou".to_string();
    run_cfg.network.filter_mode = FilterMode::Off;

    let event_loop = EventLoopBuilder::<E2eEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let window = WindowBuilder::new()
        .with_title("TokForge Net Audit (Hidden)")
        .with_inner_size(LogicalSize::new(1360u32, 860u32))
        .with_position(PhysicalPosition::new(-32000i32, -32000i32))
        .with_decorations(false)
        .with_skip_taskbar(true)
        .with_focused(false)
        .with_visible(true)
        .build(&event_loop)
        .expect("failed to build hidden net-audit window");

    let initial_css = load_theme_css(&themes_dir, &run_cfg.engine.active_theme);
    let init_script = build_init_script(base_dir, &run_cfg, &initial_css);
    let chromium_args = run_cfg.build_chromium_args();
    let mut web_context = WebContext::new(Some(e2e_profile_dir));

    let mut builder = WebViewBuilder::new_with_web_context(&mut web_context)
        .with_url(&run_cfg.window.start_url)
        .with_theme(Theme::Dark)
        .with_devtools(false)
        .with_initialization_script(&init_script)
        .with_ipc_handler(|_| {});
    if !chromium_args.is_empty() {
        builder = builder.with_additional_browser_args(chromium_args);
    }

    let webview = builder.build(&window).expect("failed to build net-audit WebView2");

    // Record (host -> (count, sample_paths, safe_decision, strict_decision))
    #[derive(Default)]
    struct HostStat {
        count: u64,
        safe_decision: String,
        strict_decision: String,
        sample_paths: Vec<String>,
    }
    let stats: Arc<Mutex<BTreeMap<String, HostStat>>> = Arc::new(Mutex::new(BTreeMap::new()));
    let stats_cb = Arc::clone(&stats);
    let _ = crate::webview_hook::attach_passive_url_audit(&webview, move |url, _status| {
        if !url.starts_with("http://") && !url.starts_with("https://") {
            return;
        }
        let rest = url
            .strip_prefix("https://")
            .or_else(|| url.strip_prefix("http://"))
            .unwrap_or("");
        let (authority, path_q) = match rest.find('/') {
            Some(pos) => (&rest[..pos], &rest[pos..]),
            None => (rest, "/"),
        };
        let host = authority.split(':').next().unwrap_or(authority).to_ascii_lowercase();
        let path_only: String = path_q
            .split('?')
            .next()
            .unwrap_or("/")
            .chars()
            .take(80)
            .collect();
        let d_safe = format!(
            "{:?}",
            crate::net_filter::evaluate_url(&url, FilterMode::Safe, false)
        );
        let d_strict = format!(
            "{:?}",
            crate::net_filter::evaluate_url(&url, FilterMode::Strict, false)
        );
        if let Ok(mut map) = stats_cb.lock() {
            let entry = map.entry(host).or_default();
            entry.count += 1;
            entry.safe_decision = d_safe;
            entry.strict_decision = d_strict;
            if entry.sample_paths.len() < 4 && !entry.sample_paths.contains(&path_only) {
                entry.sample_paths.push(path_only);
            }
        }
    });

    let tick_proxy = proxy.clone();
    std::thread::spawn(move || {
        let start = Instant::now();
        loop {
            std::thread::sleep(Duration::from_millis(600));
            if start.elapsed() > Duration::from_secs(24) {
                let _ = tick_proxy.send_event(E2eEvent::Timeout);
                break;
            }
            if tick_proxy.send_event(E2eEvent::StepTick).is_err() {
                break;
            }
        }
    });

    let started = Instant::now();
    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;
        let finish = || {
            let mut hosts_out = serde_json::Map::new();
            let mut total_reqs = 0u64;
            if let Ok(map) = stats.lock() {
                for (host, st) in map.iter() {
                    total_reqs += st.count;
                    hosts_out.insert(
                        host.clone(),
                        json!({
                            "count": st.count,
                            "safe": st.safe_decision,
                            "strict": st.strict_decision,
                            "paths": st.sample_paths
                        }),
                    );
                }
            }
            let out = json!({
                "status": "OK",
                "url": "https://www.tiktok.com/foryou",
                "total_requests": total_reqs,
                "unique_hosts": hosts_out.len(),
                "hosts": hosts_out
            });
            println!("{}", serde_json::to_string_pretty(&out).unwrap_or_default());
            std::process::exit(0);
        };
        match event {
            Event::UserEvent(E2eEvent::Timeout) => finish(),
            Event::UserEvent(E2eEvent::StepTick) if started.elapsed() >= Duration::from_secs(12) => {
                finish()
            }
            _ => {}
        }
    });
}
