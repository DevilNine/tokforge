(function () {
  'use strict';

  if (window.top !== window.self) return;
  if (!/(^|\.)tiktok\.com$/i.test((window.location && window.location.hostname) || '')) return;
  if (window.__TTRL_BRIDGE_BOOTED__) return;
  window.__TTRL_BRIDGE_BOOTED__ = true;

  const boot = window.__TTRL_BOOT__ || {
    version: '0.3.0',
    themeName: 'oled-obsidian',
    themeCss: '',
    enablePlayerHud: true,
    defaultPlaybackRate: 1.0,
    defaultLoop: false,
    preservesPitch: true,
    frameless: false,
  };

  const SPEEDS = [0.25, 0.5, 0.75, 1.0, 1.25, 1.5, 2.0, 3.0, 4.0];
  const ACCENT_SWATCHES = ['#1d9bf0', '#7856ff', '#f91880', '#00ba7c', '#ff7a00', '#ffd400', '#22d3ee'];
  const TEXT_SWATCHES = ['', '#ffffff', '#f4f4f5', '#cbbcff', '#ffc1dc', '#a5d8ff', '#e9ddff', '#fff1a8'];

  const state = {
    panelOpen: false,
    activeTab: 'style',
    version: boot.version || '0.4.0',
    safeMode: false,
    activeTheme: boot.themeName || 'oled-obsidian',
    availableThemes: [boot.themeName || 'oled-obsidian'],
    activeProfile: 'default',
    availableProfiles: ['default'],
    alwaysOnTop: false,
    frameless: Boolean(boot.frameless),
    backdropMaterial: 'none',
    windowOpacity: 1.0,
    splitViewEnabled: false,
    splitViewUrl: 'https://www.tiktok.com/explore',
    splitViewRatio: 0.62,
    miniPlayer: false,
    minimizeToTrayOnClose: false,
    enableGlobalHotkeys: false,
    enableSmtc: true,
    enablePlayerHud: Boolean(boot.enablePlayerHud),
    playbackRate: Number(boot.defaultPlaybackRate) || 1.0,
    loopVideo: Boolean(boot.defaultLoop),
    autoAdvance: false,
    preservesPitch: boot.preservesPitch !== false,
    diskCacheMb: 0,
    gameModeAuto: false,
    gameModeActiveProcess: null,
    perfHud: false,
    rustRamMb: 0,
    lowMemoryWhenMinimized: false,
    purgeCacheOnExit: false,
    appearance: {
      preset_id: 'oled-obsidian',
      font_family: 'Segoe UI Variable',
      text_color: '#f4f4f5',
      accent_color: '#22d3ee',
      font_scale: 1.0,
      text_shadow: false,
      background: 'none',
      bg_dim: 0.42,
      bg_blur: 0,
      surface_opacity: 0.92,
      remove_video_pillarbox: true,
      cursor_effect: 'none',
      sticker: 'none',
      sticker_corner: 'bottom-left',
      sticker_size: 110,
      shader: 'none',
      cinema_auto_hide_sidebar: false,
      floating_comments_drawer: false,
    },
    audio: {
      normalizer_enabled: false,
      eq_enabled: false,
      eq_bands: [0, 0, 0, 0, 0],
      output_device_id: '',
      audio_reactive: false,
    },
    videoFilters: { brightness: 1.0, contrast: 1.0, saturate: 1.0 },
    feedRules: {
      enabled: false,
      blocked_keywords: [],
      blocked_hashtags: [],
      blocked_authors: [],
      skip_sponsored: false,
      skip_live: false,
      min_duration_sec: 0,
      max_duration_sec: 0,
    },
    customPresets: [],
    plugins: [],
    monitors: [],
    collections: [],
    selectedCollectionId: null,
    watchQueue: [],
    watchlist: [],
    batchDownloads: { total: 0, queued: 0, running: 0, done: 0, failed: 0, items: [] },
    catalog: {
      fonts: [],
      shaders: [],
      builtin_presets: [],
      custom_bg_files: [],
      custom_sticker_files: [],
    },
    network: {
      filter_mode: 'off',
      diagnostic_bypass: false,
      custom_rules_count: 0,
      blocked_total: 0,
      allowed_protected_total: 0,
      engagement_ok_total: 0,
      engagement_fail_total: 0,
      recent_blocked: [],
      recent_engagement: [],
    },
    cache: { profile_dir: '', total_profile_bytes: 0, disposable_cache_bytes: 0 },
    librarySummary: { total_videos: 0, local_favorites: 0, pending_favorites: 0 },
    pendingFavorites: [],
    libraryRows: [],
    libraryOnlyFav: false,
    libraryQuery: '',
    editingVideoId: null,
  };

  const selectSigs = {};
  function syncSelectOptions(id, sig, html, value) {
    const sel = shadowRoot?.getElementById(id);
    if (!sel) return;
    if (selectSigs[id] !== sig) {
      selectSigs[id] = sig;
      sel.innerHTML = html;
    }
    if (shadowRoot.activeElement !== sel) {
      sel.value = String(value ?? '');
    }
  }

  function sanitizePluginCardHtml(raw) {
    return String(raw || '')
      .replace(/<\s*(script|iframe|object|embed|style|link|meta)[^>]*>[\s\S]*?<\s*\/\s*\1\s*>/gi, '')
      .replace(/<\s*(script|iframe|object|embed|style|link|meta)[^>]*\/?>/gi, '')
      .replace(/\son[a-z]+\s*=\s*(?:"[^"]*"|'[^']*'|[^\s>]+)/gi, '')
      .replace(/javascript\s*:/gi, '');
  }

  function postIpc(payload) {
    try {
      if (window.ipc && typeof window.ipc.postMessage === 'function') {
        window.ipc.postMessage(JSON.stringify(payload));
        return true;
      }
    } catch {
      // Ignore
    }
    return false;
  }

  function ensureStyleEl(id) {
    let el = document.getElementById(id);
    if (!el) {
      el = document.createElement('style');
      el.id = id;
      (document.head || document.documentElement).appendChild(el);
    }
    return el;
  }

  function applyThemeCss(themeName, cssText) {
    state.activeTheme = themeName || state.activeTheme;
    ensureStyleEl('__ttrl_theme_style').textContent = typeof cssText === 'string' ? cssText : '';
    renderPanel();
  }

  if (boot.themeCss) {
    if (document.documentElement) applyThemeCss(boot.themeName, boot.themeCss);
    else document.addEventListener('DOMContentLoaded', () => applyThemeCss(boot.themeName, boot.themeCss), { once: true });
  }

  // -------------------------------------------------------------------------
  // 2. Original MIT GLSL Background Shader Runner (z-index: -2 behind Pure Video)
  // -------------------------------------------------------------------------
  let activeBgShaderCleanup = null;
  let activeBgShaderId = '';

  function disposeActiveEffect() {
    if (activeBgShaderCleanup) {
      try {
        activeBgShaderCleanup();
      } catch {
        // Ignore
      }
      activeBgShaderCleanup = null;
    }
    activeBgShaderId = '';
    const container = document.getElementById('ttrl-bg-effect');
    if (container) {
      for (const canvas of container.querySelectorAll('canvas')) {
        try {
          const gl = canvas.getContext('webgl2') || canvas.getContext('webgl');
          gl?.getExtension?.('WEBGL_lose_context')?.loseContext?.();
        } catch {
          // Ignore
        }
      }
      container.remove();
    }
  }

  function ensureBgContainer(bgColor) {
    if (!document.body) return null;
    let container = document.getElementById('ttrl-bg-effect');
    if (!container) {
      container = document.createElement('div');
      container.id = 'ttrl-bg-effect';
      container.setAttribute('aria-hidden', 'true');
      document.body.prepend(container);
    }
    container.style.background = bgColor || '#05060b';
    return container;
  }

  function mountBgShader(shaderId, bgColor, fragSrc) {
    if (window.__TTRL_PRO__?.state?.gameModePaused) return;
    if (!shaderId || !fragSrc) {
      disposeActiveEffect();
      return;
    }
    if (!document.body) {
      document.addEventListener('DOMContentLoaded', () => mountBgShader(shaderId, bgColor, fragSrc), {
        once: true,
      });
      return;
    }
    if (activeBgShaderId === shaderId && document.getElementById('ttrl-bg-effect')?.querySelector('canvas')) {
      return;
    }

    disposeActiveEffect();
    const container = ensureBgContainer(bgColor);
    if (!container) return;

    const canvas = document.createElement('canvas');
    canvas.setAttribute('aria-hidden', 'true');
    container.appendChild(canvas);

    const gl = canvas.getContext('webgl', { alpha: false, antialias: false, powerPreference: 'low-power' });
    if (!gl) {
      disposeActiveEffect();
      return;
    }

    const vertSrc = 'attribute vec2 a_pos; void main(){ gl_Position = vec4(a_pos, 0.0, 1.0); }';
    const compile = (type, src) => {
      const s = gl.createShader(type);
      gl.shaderSource(s, src);
      gl.compileShader(s);
      if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) {
        gl.deleteShader(s);
        return null;
      }
      return s;
    };
    const vs = compile(gl.VERTEX_SHADER, vertSrc);
    const fs = compile(gl.FRAGMENT_SHADER, fragSrc);
    if (!vs || !fs) {
      disposeActiveEffect();
      return;
    }
    const prog = gl.createProgram();
    gl.attachShader(prog, vs);
    gl.attachShader(prog, fs);
    gl.linkProgram(prog);
    if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) {
      disposeActiveEffect();
      return;
    }

    const buf = gl.createBuffer();
    gl.bindBuffer(gl.ARRAY_BUFFER, buf);
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 1, -1, -1, 1, -1, 1, 1, -1, 1, 1]), gl.STATIC_DRAW);
    const posLoc = gl.getAttribLocation(prog, 'a_pos');
    gl.enableVertexAttribArray(posLoc);
    gl.vertexAttribPointer(posLoc, 2, gl.FLOAT, false, 0, 0);
    gl.useProgram(prog);

    const uRes = gl.getUniformLocation(prog, 'u_res');
    const uTime = gl.getUniformLocation(prog, 'u_time');
    const uBass = gl.getUniformLocation(prog, 'u_bass');
    const uMid = gl.getUniformLocation(prog, 'u_mid');
    const uHigh = gl.getUniformLocation(prog, 'u_high');
    const uIsBg = gl.getUniformLocation(prog, 'u_is_bg');

    const reducedMotion = window.matchMedia('(prefers-reduced-motion: reduce)');
    const startMs = performance.now();
    let rafId = 0;
    let lastTick = -Infinity;
    let disposed = false;

    const syncSize = () => {
      const w = Math.max(1, Math.min(1280, Math.floor(window.innerWidth * 0.75)));
      const h = Math.max(1, Math.min(720, Math.floor(window.innerHeight * 0.75)));
      if (canvas.width !== w || canvas.height !== h) {
        canvas.width = w;
        canvas.height = h;
        gl.viewport(0, 0, w, h);
      }
    };

    const drawFrame = (timeSec) => {
      syncSize();
      const levels = window.__TTRL_PRO__?.state?.audioLevels || { bass: 0, mid: 0, high: 0 };
      if (uRes) gl.uniform2f(uRes, canvas.width, canvas.height);
      if (uTime) gl.uniform1f(uTime, timeSec);
      if (uBass) gl.uniform1f(uBass, levels.bass || 0);
      if (uMid) gl.uniform1f(uMid, levels.mid || 0);
      if (uHigh) gl.uniform1f(uHigh, levels.high || 0);
      if (uIsBg) gl.uniform1f(uIsBg, 1.0);
      gl.drawArrays(gl.TRIANGLES, 0, 6);
    };

    const tick = (now) => {
      if (disposed || document.hidden || reducedMotion.matches || window.__TTRL_PRO__?.state?.gameModePaused) {
        rafId = 0;
        return;
      }
      if (now - lastTick >= 33) {
        lastTick = now;
        drawFrame((now - startMs) / 1000);
      }
      rafId = requestAnimationFrame(tick);
    };

    const syncPlayback = () => {
      cancelAnimationFrame(rafId);
      rafId = 0;
      if (disposed || document.hidden || window.__TTRL_PRO__?.state?.gameModePaused) return;
      if (reducedMotion.matches) {
        drawFrame(2.5);
        return;
      }
      lastTick = -Infinity;
      rafId = requestAnimationFrame(tick);
    };

    const onResize = () => {
      if (disposed) return;
      syncSize();
      if (reducedMotion.matches) drawFrame(2.5);
    };

    window.addEventListener('resize', onResize);
    document.addEventListener('visibilitychange', syncPlayback);
    reducedMotion.addEventListener?.('change', syncPlayback);
    syncPlayback();

    activeBgShaderId = shaderId;
    activeBgShaderCleanup = () => {
      disposed = true;
      cancelAnimationFrame(rafId);
      window.removeEventListener('resize', onResize);
      document.removeEventListener('visibilitychange', syncPlayback);
      reducedMotion.removeEventListener?.('change', syncPlayback);
    };
  }

  window.__TTRL_DISPOSE_EFFECT__ = disposeActiveEffect;

  // -------------------------------------------------------------------------
  // 3. Appearance CSS Engine (Fonts, Text, Accent, Backgrounds, Pure Video, Cinema)
  // -------------------------------------------------------------------------
  function ensureBackgroundBackdrop(hasBg) {
    if (!document.body) return;
    let scrim = document.getElementById('ttrl-bg-scrim');
    if (!hasBg) {
      scrim?.remove();
      document.getElementById('ttrl-bg-image-layer')?.remove();
      return;
    }
    if (!scrim) {
      scrim = document.createElement('div');
      scrim.id = 'ttrl-bg-scrim';
      scrim.setAttribute('aria-hidden', 'true');
      document.body.prepend(scrim);
    }
  }

  function applyAppearanceBundle(bundle) {
    if (!bundle || !bundle.appearance) return;
    const app = bundle.appearance;
    state.appearance = { ...state.appearance, ...app };

    const hasImageBg = Boolean(bundle.bg_image_data_uri);
    const hasShaderBg = Boolean(bundle.bg_shader_id && bundle.bg_shader_frag);
    const hasBg = hasImageBg || hasShaderBg;

    if (document.body) {
      ensureBackgroundBackdrop(hasBg);
      let imgLayer = document.getElementById('ttrl-bg-image-layer');
      if (hasImageBg) {
        if (!imgLayer) {
          imgLayer = document.createElement('div');
          imgLayer.id = 'ttrl-bg-image-layer';
          imgLayer.setAttribute('aria-hidden', 'true');
          document.body.prepend(imgLayer);
        }
        imgLayer.style.backgroundImage = `url("${bundle.bg_image_data_uri}")`;
      } else {
        imgLayer?.remove();
      }
      if (hasShaderBg) {
        mountBgShader(bundle.bg_shader_id, bundle.bg_color || '#05060b', bundle.bg_shader_frag);
      } else {
        disposeActiveEffect();
      }
      window.__TTRL_PRO__?.applySticker(bundle.sticker_data_uri, app.sticker_corner, app.sticker_size);
      window.__TTRL_PRO__?.applyShader(bundle.shader_frag || '');
    } else {
      document.addEventListener('DOMContentLoaded', () => applyAppearanceBundle(bundle), { once: true });
    }

    const accent = /^#[0-9a-fA-F]{6}$/.test(app.accent_color || '') ? app.accent_color : '#22d3ee';
    const textCol = /^#[0-9a-fA-F]{6}$/.test(app.text_color || '') ? app.text_color : '';
    const scale = Math.max(0.85, Math.min(1.25, Number(app.font_scale) || 1.0));
    const dim = Math.max(0, Math.min(0.85, Number(app.bg_dim) || 0));
    const blur = Math.max(0, Math.min(24, Number(app.bg_blur) || 0));
    const surfaceAlpha = Math.max(0.35, Math.min(1.0, Number(app.surface_opacity) || 0.92));

    let css = `
      :root {
        --ttrl-accent: ${accent};
        --ttrl-surface-alpha: ${surfaceAlpha};
        ${textCol ? `--ttrl-text: ${textCol};` : ''}
      }
      #ttrl-bg-effect,
      #ttrl-bg-image-layer {
        position: fixed !important;
        inset: 0 !important;
        z-index: -2 !important;
        pointer-events: none !important;
        overflow: hidden !important;
        contain: strict !important;
        will-change: transform !important;
        transform: translateZ(0) !important;
        background-size: cover !important;
        background-position: center !important;
        background-repeat: no-repeat !important;
        ${blur > 0 ? `filter: blur(${blur}px) !important; transform: translateZ(0) scale(1.04) !important;` : ''}
      }
      #ttrl-bg-effect canvas {
        position: absolute !important;
        inset: 0 !important;
        width: 100% !important;
        height: 100% !important;
        display: block !important;
        border: 0 !important;
      }
      #ttrl-bg-effect[data-pixelated="1"] canvas {
        image-rendering: pixelated !important;
        image-rendering: crisp-edges !important;
      }
      #ttrl-bg-scrim {
        position: fixed !important;
        inset: 0 !important;
        z-index: -1 !important;
        pointer-events: none !important;
        background: rgba(0, 0, 0, ${dim.toFixed(2)}) !important;
      }
    `;

    const safeFontName = String(app.font_family || '').replace(/[^a-zA-Z0-9 _-]/g, '').trim();
    if (bundle.font_data_uri && safeFontName) {
      const weightRule = bundle.font_weight ? `font-weight: ${bundle.font_weight};` : '';
      css += `
        :root { --ttrl-font: TtrlCustomFont; }
        @font-face {
          font-family: 'TtrlCustomFont';
          src: url('${bundle.font_data_uri}');
          ${weightRule}
          font-display: swap;
        }
        :root, body, * {
          font-family: 'TtrlCustomFont', -apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif !important;
        }
      `;
    } else if (safeFontName) {
      css += `
        :root { --ttrl-font: ${safeFontName}; }
        :root, body, * {
          font-family: "${safeFontName}", -apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif !important;
        }
      `;
    }

    if (Math.abs(scale - 1.0) > 0.01) {
      css += `html { font-size: ${(scale * 100).toFixed(1)}% !important; }`;
    }

    if (textCol) {
      css += `
        :root, body, [data-theme] {
          --tux-colorTextPrimary: ${textCol} !important;
          --tux-colorTextSecondary: color-mix(in srgb, ${textCol} 84%, transparent) !important;
          --tux-colorTextTertiary: color-mix(in srgb, ${textCol} 68%, transparent) !important;
          --tux-colorTextQuaternary: color-mix(in srgb, ${textCol} 52%, transparent) !important;
          --tux-colorConstTextInverse: ${textCol} !important;
          --tux-colorConstTextInverse2: color-mix(in srgb, ${textCol} 88%, transparent) !important;
          --tux-colorConstTextInverse3: color-mix(in srgb, ${textCol} 74%, transparent) !important;
          --ui-text-1: ${textCol} !important;
          --ui-text-2: color-mix(in srgb, ${textCol} 84%, transparent) !important;
          --ui-text-3: color-mix(in srgb, ${textCol} 68%, transparent) !important;
          --tux-v2-color-ui-text-1: ${textCol} !important;
          --tux-v2-color-ui-text-2: color-mix(in srgb, ${textCol} 84%, transparent) !important;
          --tux-v2-color-ui-text-3: color-mix(in srgb, ${textCol} 68%, transparent) !important;
        }
        html body,
        html body #app h1, html body #app h2, html body #app h3, html body #app h4,
        html body #app h5, html body #app h6, html body #app p, html body #app span,
        html body #app a, html body #app li, html body #app strong, html body #app label,
        html body #app button, html body #app input, html body #app textarea,
        html body #app .TUXText, html body #app .TUXText.TUXText--tiktok-sans,
        html body #app .TUXButton-label, html body #app .tux-web-canary,
        html body #app [class*="TUXText"], html body #app [class*="SpanText"],
        html body #app [class*="SpanCopyright"], html body #app [class*="DivCaption"],
        html body #app [class*="AuthorTitle"], html body #app [class*="UniqueId"],
        html body #app [data-e2e="video-desc"], html body #app [data-e2e="browse-video-desc"],
        html body #app [data-e2e="video-author-uniqueid"], html body #app [data-e2e="comment-level-1"],
        html body #app [data-e2e="comment-level-2"], html body #app [data-e2e="user-title"],
        html body #app [data-e2e="user-subtitle"], html body #app [data-e2e="user-bio"],
        html body #app aside div, html body #app nav div,
        html body [role="dialog"] div, html body [role="dialog"] p,
        html body [role="dialog"] span, html body [role="dialog"] a,
        html body [role="dialog"] h1, html body [role="dialog"] h2 {
          color: ${textCol} !important;
        }
      `;
    }

    if (app.text_shadow) {
      css += `
        html body #app, html body #app .TUXButton-label, html body #app .tux-web-canary,
        html body #app .TUXText, html body #app [data-e2e="video-desc"] {
          text-shadow: 0 1px 6px rgba(0, 0, 0, 0.85) !important;
        }
      `;
    }

    css += `
      :root, body, [data-theme] {
        --tux-colorPrimary: ${accent} !important;
        --tux-colorPrimary-opacity-12: color-mix(in srgb, ${accent} 16%, transparent) !important;
        --ui-theme-primary: ${accent} !important;
      }
      ::-webkit-scrollbar-thumb:hover { background: ${accent} !important; }
      html body #app aside a[aria-current="page"],
      html body #app nav a[aria-current="page"],
      html body #app a[aria-current="page"] span,
      html body #app a[aria-current="page"] div,
      html body #app a[aria-current="page"] svg,
      html body #app button[aria-current="page"] .TUXButton-label,
      html body #app button[aria-current="page"] svg {
        color: ${accent} !important;
        fill: ${accent} !important;
      }
      html body #app button[data-e2e="top-login-button"],
      html body #app button[data-e2e="nav-login-button"],
      html body #app [class*="TUXButton--primary"] {
        background-color: ${accent} !important;
        border-color: ${accent} !important;
        color: #ffffff !important;
      }
      html body #app button[data-e2e="top-login-button"] *,
      html body #app button[data-e2e="nav-login-button"] *,
      html body #app [class*="TUXButton--primary"] * {
        color: #ffffff !important;
      }
    `;

    if (hasBg) {
      css += `
        :root, body, [data-theme] {
          --ui-page-flat-1: transparent !important;
          --ui-page-flat-2: transparent !important;
          --ui-page-grouped-1: transparent !important;
          --tux-colorBGPrimary: transparent !important;
          --tux-colorBGSecondary: rgba(8, 9, 13, ${surfaceAlpha.toFixed(2)}) !important;
          --tux-colorBGView: transparent !important;
          --tux-v2-color-ui-page-flat-1: transparent !important;
          --tux-v2-color-ui-page-flat-2: transparent !important;
          --tux-v2-color-ui-page-grouped-1: transparent !important;
        }
        html { background: ${bundle.bg_color || '#05060b'} !important; }
        body, #app, #app > div, main,
        [class*="BaseBodyContainer"], [class*="DivBodyContainer"], [class*="DivMainContainer"],
        [class*="DivContentContainer"], [class*="DivExploreContainer"], [class*="DivFeedContainer"],
        [class*="DivColumnListContainer"], [class*="DivLayoutContainer"],
        [data-e2e="recommend-list-item-container"] {
          background: transparent !important;
          background-color: transparent !important;
        }
        aside, nav, [data-e2e="nav-side-bar"], [class*="DivSideNav"],
        [class*="DivFixedHeader"], [class*="DivCategoryList"], header {
          background-color: rgba(8, 9, 13, ${surfaceAlpha.toFixed(2)}) !important;
        }
      `;
    }

    if (app.remove_video_pillarbox !== false) {
      css += `
        [data-e2e="anchoring-ambient"],
        [class*="DivAmbientLayer"],
        [class*="DivExtractedGradient"],
        canvas[class*="CanvasMediaCard"],
        [class*="CanvasMediaCardPlaceholder"],
        [class*="DivBlurBackground"],
        [data-e2e="feed-video"] > canvas,
        [data-e2e="feed-video"] [class*="DivContainer"]:has(video) > div[class*="--Box"],
        [data-e2e="feed-video"] [class*="DivContainer"]:has(video) > span > img,
        [data-e2e="feed-video"] [class*="DivBackground"] {
          display: none !important;
          opacity: 0 !important;
          visibility: hidden !important;
        }
        [class*="DivColumnListContainer"],
        [data-e2e="recommend-list-item-container"],
        [data-e2e="feed-video"],
        [class*="SectionMediaCardContainer"],
        [class*="BasePlayerContainer"],
        [class*="DivBasicPlayerWrapper"],
        [data-e2e="feed-video"] [class*="DivContainer"],
        [data-e2e="feed-video"] [class*="DivMediaCardOverlay"] {
          background: transparent !important;
          background-color: transparent !important;
          background-image: none !important;
          box-shadow: none !important;
        }
        [data-e2e="feed-video"] video {
          border-radius: 14px !important;
          box-shadow: 0 14px 44px rgba(0, 0, 0, 0.55) !important;
        }
      `;
    }

    // Cinema Auto-Hide Sidebar (Fase 3 — OFF by default)
    if (app.cinema_auto_hide_sidebar) {
      css += `
        div[class*="DivSideNavContainer"] {
          position: fixed !important;
          left: 0 !important;
          top: 0 !important;
          bottom: 0 !important;
          z-index: 900 !important;
          transform: translateX(calc(-100% + 12px)) !important;
          transition: transform 180ms ease !important;
        }
        div[class*="DivSideNavContainer"]:hover {
          transform: translateX(0) !important;
        }
        main[class*="DivMainContainer"] {
          margin-left: 0 !important;
          width: 100vw !important;
          max-width: 100vw !important;
        }
      `;
    }

    if (app.floating_comments_drawer) {
      css += `
        [class*="DivCommentMain"],
        [class*="DivCommentListContainer"] {
          background: rgba(10, 11, 16, 0.88) !important;
          border-left: 1px solid rgba(255, 255, 255, 0.1) !important;
        }
      `;
    }

    ensureStyleEl('__ttrl_appearance_style').textContent = css;
    if (shadowRoot) shadowRoot.host.style.setProperty('--ttrl-ui-accent', accent);
    renderPanel();
  }

  window.__TTRL_APPLY_APPEARANCE__ = applyAppearanceBundle;

  // -------------------------------------------------------------------------
  // 4. Event-Driven Playback Prefs
  // -------------------------------------------------------------------------
  function applyPlayerPrefsToVideo(v) {
    if (!v || v.tagName !== 'VIDEO') return;
    if (Math.abs((v.playbackRate || 1) - state.playbackRate) > 0.01) {
      try {
        v.playbackRate = state.playbackRate;
      } catch {
        // Ignore
      }
    }
    if (v.loop !== state.loopVideo) v.loop = state.loopVideo;
    try {
      v.preservesPitch = state.preservesPitch;
    } catch {
      // Ignore
    }
  }

  function applyPlayerPrefsAll() {
    for (const v of document.querySelectorAll('video')) applyPlayerPrefsToVideo(v);
  }

  document.addEventListener('play', (e) => applyPlayerPrefsToVideo(e.target), true);
  document.addEventListener('loadedmetadata', (e) => applyPlayerPrefsToVideo(e.target), true);

  function savePlayerPrefs() {
    if (window.__TTRL_PRO__) {
      window.__TTRL_PRO__.state.preservesPitch = state.preservesPitch;
      window.__TTRL_PRO__.state.defaultLoop = state.loopVideo;
      window.__TTRL_PRO__.state.autoAdvance = state.autoAdvance;
    }
    applyPlayerPrefsAll();
    postIpc({
      cmd: 'set_player_prefs',
      enable_player_hud: state.enablePlayerHud,
      default_playback_rate: state.playbackRate,
      default_loop: state.loopVideo,
      auto_advance: state.autoAdvance,
      preserves_pitch: state.preservesPitch,
    });
  }

  function cycleSpeed() {
    const idx = SPEEDS.findIndex((s) => Math.abs(s - state.playbackRate) < 0.02);
    state.playbackRate = SPEEDS[(idx + 1) % SPEEDS.length];
    savePlayerPrefs();
    showToast(`Velocidade: ${state.playbackRate}x`);
    renderHud();
    renderPanel();
  }

  function toggleLoop() {
    state.loopVideo = !state.loopVideo;
    savePlayerPrefs();
    showToast(state.loopVideo ? 'Loop ATIVADO' : 'Loop DESATIVADO');
    renderHud();
    renderPanel();
  }

  function pushAppearancePatch(patch) {
    const next = { ...state.appearance, ...patch };
    state.appearance = next;
    postIpc({ cmd: 'update_appearance', appearance: next });
  }

  // -------------------------------------------------------------------------
  // 5. Shadow DOM 6-Tab Studio UI (Alt+L) + Compact Top-Right HUD + Toast
  // -------------------------------------------------------------------------
  let shadowRoot = null;
  let toastTimer = null;

  function formatMb(bytes) {
    return `${((Number(bytes) || 0) / (1024 * 1024)).toFixed(1)} MB`;
  }

  function escapeHtml(str) {
    return String(str || '')
      .replace(/&/g, '&amp;')
      .replace(/</g, '&lt;')
      .replace(/>/g, '&gt;')
      .replace(/"/g, '&quot;');
  }

  function showToast(msg) {
    if (!shadowRoot) return;
    const el = shadowRoot.getElementById('ttrl-toast');
    if (!el) return;
    el.textContent = String(msg || '');
    el.classList.add('visible');
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => el.classList.remove('visible'), 2900);
  }

  function renderHud() {
    if (!shadowRoot) return;
    const hud = shadowRoot.getElementById('ttrl-hud');
    if (!hud) return;
    hud.style.display = state.enablePlayerHud ? 'flex' : 'none';
    hud.style.top = state.frameless ? '38px' : '12px';

    const speedBtn = shadowRoot.getElementById('ttrl-hud-speed');
    if (speedBtn) {
      speedBtn.textContent = `${state.playbackRate}x`;
      speedBtn.classList.toggle('active', Math.abs(state.playbackRate - 1.0) > 0.01);
    }
    shadowRoot.getElementById('ttrl-hud-loop')?.classList.toggle('active', state.loopVideo);
    shadowRoot.getElementById('ttrl-hud-pip')?.classList.toggle('active', state.miniPlayer);

    const netBtn = shadowRoot.getElementById('ttrl-hud-net');
    if (netBtn) {
      const fails = state.network.engagement_fail_total || 0;
      const mode = state.network.filter_mode || 'off';
      if (state.network.diagnostic_bypass) {
        netBtn.textContent = 'BYPASS';
        netBtn.className = 'hud-btn hud-extra warn';
      } else if (fails > 0) {
        netBtn.textContent = `FAV !${fails}`;
        netBtn.className = 'hud-btn warn';
      } else if (mode === 'off') {
        netBtn.textContent = 'NET OFF';
        netBtn.className = 'hud-btn hud-extra';
      } else {
        netBtn.textContent = `${mode.toUpperCase()} -${state.network.blocked_total || 0}`;
        netBtn.className = 'hud-btn hud-extra active';
      }
    }
  }

  function setVal(id, val) {
    const el = shadowRoot?.getElementById(id);
    if (el && shadowRoot.activeElement !== el) el.value = String(val);
  }
  function setChk(id, val) {
    const el = shadowRoot?.getElementById(id);
    if (el) el.checked = Boolean(val);
  }
  function setTxt(id, val) {
    const el = shadowRoot?.getElementById(id);
    if (el) el.textContent = String(val);
  }

  function renderPluginStudioCards() {
    if (!shadowRoot) return;
    const host = shadowRoot.getElementById('ttrl-plugin-cards');
    if (!host) return;
    const cards = window.__TTRL_PRO__?.getPluginStudioCards?.() || [];
    if (!cards.length) {
      host.style.display = 'none';
      host.innerHTML = '';
      return;
    }
    host.style.display = 'block';
    host.innerHTML = cards
      .map(
        ([id, html]) => `<div class="plugin-card" data-plugin-card="${escapeHtml(id)}">
          <div class="plugin-card-hdr">${escapeHtml(id)}</div>
          <div class="plugin-card-body">${sanitizePluginCardHtml(html)}</div>
        </div>`
      )
      .join('');
  }

  window.__TTRL_ON_PLUGIN_CARDS_CHANGE__ = renderPluginStudioCards;

  function renderLibraryRows() {
    if (!shadowRoot) return;
    const listEl = shadowRoot.getElementById('ttrl-lib-list');
    if (!listEl) return;
    const rows = state.libraryRows || [];
    if (!rows.length) {
      listEl.innerHTML = '<div class="empty-log">Nenhum video encontrado no cofre local SQLite ainda.</div>';
      return;
    }
    listEl.innerHTML = rows
      .map((v) => {
        const isEditing = state.editingVideoId === v.video_id;
        return `
        <div class="lib-row-wrap">
          <div class="lib-row">
            <div class="lib-main">
              <div class="lib-head">
                <strong>${escapeHtml(v.author || '@_')}</strong>
                <span>${v.local_favorite ? '★ Local' : ''} · ${v.watched_count}x</span>
              </div>
              <div class="lib-desc">${escapeHtml(v.description || v.url)}</div>
              ${v.tags ? `<div class="lib-tags">${escapeHtml(v.tags)}</div>` : ''}
              ${v.notes ? `<div class="lib-desc" style="color:#93c5fd">Nota: ${escapeHtml(v.notes)}</div>` : ''}
            </div>
            <div class="lib-acts">
              <button class="mini-btn" data-nav-url="${escapeHtml(v.url)}">Abrir</button>
              <button class="mini-btn" data-mpv-url="${escapeHtml(v.url)}">MPV</button>
              <button class="mini-btn" data-edit-meta="${escapeHtml(v.video_id)}" title="Editar tags e nota">${isEditing ? 'Fechar' : 'Nota'}</button>
              <button class="mini-btn" data-add-col="${escapeHtml(v.video_id)}" title="Adicionar à coleção selecionada">+Col</button>
            </div>
          </div>
          ${
            isEditing
              ? `<div class="lib-edit-box" data-edit-box="${escapeHtml(v.video_id)}">
                  <input type="text" class="lib-edit-tags" value="${escapeHtml(v.tags || '')}" placeholder="Tags (ex: edicao, referencia, musica)" />
                  <input type="text" class="lib-edit-notes" value="${escapeHtml(v.notes || '')}" placeholder="Nota pessoal para este vídeo..." />
                  <div class="lib-edit-btns">
                    <button class="mini-btn" data-save-meta="${escapeHtml(v.video_id)}">Salvar</button>
                    <button class="mini-btn" data-clip-meta="${escapeHtml(v.video_id)}">Exportar Nota</button>
                  </div>
                </div>`
              : ''
          }
        </div>`;
      })
      .join('');
  }

  function syncCatalogSelects() {
    if (!shadowRoot) return;
    const app = state.appearance;
    const fonts = state.catalog.fonts || [];
    syncSelectOptions(
      'ttrl-font-select',
      `fonts:${fonts.map((f) => f.family).join(',')}`,
      '<option value="">(Fonte padrão do TikTok)</option>' +
        fonts.map((f) => `<option value="${escapeHtml(f.family)}">${escapeHtml(f.label)}</option>`).join(''),
      app.font_family || ''
    );

    const shaders = state.catalog.shaders || [];
    const bCustom = state.catalog.custom_bg_files || [];
    const opt = (v, l) => `<option value="${escapeHtml(v)}">${escapeHtml(l)}</option>`;
    syncSelectOptions(
      'ttrl-bg-select',
      `bg:${shaders.join(',')}:${bCustom.join(',')}`,
      [
        opt('none', 'Nenhum (Preto OLED / Sólido)'),
        '<optgroup label="Shaders GLSL Originais (MIT)">',
        ...shaders.map((s) => opt(`shader:${s}`, `GLSL · ${s}`)),
        '</optgroup>',
        ...(bCustom.length ? ['<optgroup label="Suas Imagens Locais">', ...bCustom.map((f) => opt(`custom:${f}`, f)), '</optgroup>'] : []),
      ].join(''),
      app.background || 'none'
    );

    const cStks = state.catalog.custom_sticker_files || [];
    syncSelectOptions(
      'ttrl-sticker-select',
      `stk:${cStks.join(',')}`,
      '<option value="none">Nenhum</option>' +
        cStks.map((f) => `<option value="custom:${escapeHtml(f)}">Custom: ${escapeHtml(f)}</option>`).join(''),
      app.sticker || 'none'
    );

    syncSelectOptions(
      'ttrl-shader-select',
      `shd:${shaders.join(',')}`,
      '<option value="none">Desligado</option>' +
        shaders.map((s) => `<option value="${escapeHtml(s)}">${escapeHtml(s)}.frag</option>`).join(''),
      app.shader || 'none'
    );
  }

  function renderPanel() {
    if (!shadowRoot) return;
    const wrap = shadowRoot.getElementById('ttrl-panel-wrap');
    if (!wrap) return;
    wrap.classList.toggle('open', state.panelOpen);
    if (!state.panelOpen) return;

    syncCatalogSelects();

    const tab = state.activeTab;
    for (const b of shadowRoot.querySelectorAll('.tab-btn')) {
      b.classList.toggle('active', b.dataset.tab === tab);
    }
    for (const p of shadowRoot.querySelectorAll('.tab-pane')) {
      p.classList.toggle('active', p.dataset.pane === tab);
    }

    const app = state.appearance;

    // Tab 1: Style
    if (tab === 'style') {
      const presetGrid = shadowRoot.getElementById('ttrl-preset-grid');
      if (presetGrid) {
        const all = [...(state.catalog.builtin_presets || []), ...(state.customPresets || [])];
        presetGrid.innerHTML = all
          .map((p) => {
            const active = app.preset_id === p.id ? ' selected' : '';
            const del = !p.builtin ? `<button class="mini-del" data-del-preset="${escapeHtml(p.id)}">x</button>` : '';
            return `<div class="preset-card${active}" data-preset="${escapeHtml(p.id)}">
              <div class="preset-top"><span class="preset-name">${escapeHtml(p.name)}</span>${del}</div>
              <div class="preset-meta">
                <span class="dot" style="background:${escapeHtml(p.accent || '#22d3ee')}"></span>
                <span class="dot" style="background:${escapeHtml(p.text_color || '#f4f4f5')}"></span>
                <span>${escapeHtml(p.font || 'Padrão')}</span>
              </div>
            </div>`;
          })
          .join('');
      }
      setVal('ttrl-text-color', app.text_color || '#f4f4f5');
      setVal('ttrl-accent-color', app.accent_color || '#22d3ee');
      setVal('ttrl-font-scale', app.font_scale || 1.0);
      setTxt('ttrl-font-scale-val', `${Math.round((app.font_scale || 1.0) * 100)}%`);
      setChk('ttrl-text-shadow', app.text_shadow);
      setChk('ttrl-cinema-sidebar', app.cinema_auto_hide_sidebar);
      setChk('ttrl-float-comments', app.floating_comments_drawer);
      return;
    }

    // Tab 2: Backgrounds & FX
    if (tab === 'fx') {
      setVal('ttrl-bg-dim', Math.round((app.bg_dim || 0) * 100));
      setTxt('ttrl-bg-dim-val', `${Math.round((app.bg_dim || 0) * 100)}%`);
      setVal('ttrl-bg-blur', app.bg_blur || 0);
      setTxt('ttrl-bg-blur-val', `${app.bg_blur || 0}px`);
      setVal('ttrl-surface-op', Math.round((app.surface_opacity || 0.92) * 100));
      setTxt('ttrl-surface-op-val', `${Math.round((app.surface_opacity || 0.92) * 100)}%`);
      setChk('ttrl-remove-pillarbox', app.remove_video_pillarbox !== false);
      setVal('ttrl-sticker-corner', app.sticker_corner || 'bottom-left');
      setVal('ttrl-sticker-size', app.sticker_size || 110);
      setTxt('ttrl-sticker-size-val', `${app.sticker_size || 110}px`);
      return;
    }

    // Tab 3: Player & Audio
    if (tab === 'player') {
      setChk('ttrl-chk-hud', state.enablePlayerHud);
      setChk('ttrl-chk-loop', state.loopVideo);
      setChk('ttrl-chk-autoadv', state.autoAdvance);
      setChk('ttrl-chk-pitch', state.preservesPitch);
      setVal('ttrl-vf-bright', Math.round((state.videoFilters.brightness || 1) * 100));
      setVal('ttrl-vf-contrast', Math.round((state.videoFilters.contrast || 1) * 100));
      setVal('ttrl-vf-sat', Math.round((state.videoFilters.saturate || 1) * 100));
      setChk('ttrl-audio-norm', state.audio.normalizer_enabled);
      setChk('ttrl-audio-eq', state.audio.eq_enabled);
      setChk('ttrl-audio-reactive', state.audio.audio_reactive);
      for (let i = 0; i < 5; i++) setVal(`ttrl-eq-${i}`, state.audio.eq_bands[i] || 0);
      return;
    }

    // Tab 4: Vault, Collections, Watch Queue, Watchlist & Batch DL
    if (tab === 'vault') {
      setTxt(
        'ttrl-lib-summary',
        `Histórico: ${state.librarySummary.total_videos} | Favs: ${state.librarySummary.local_favorites} | Coleções: ${state.librarySummary.collections_count || 0} | Fila: ${state.librarySummary.watch_queue_count || 0} | Watchlist: ${state.librarySummary.watchlist_count || 0} | Anti-Perda: ${state.librarySummary.pending_favorites}`
      );
      const cols = state.collections || [];
      syncSelectOptions(
        'ttrl-col-select',
        `col:${cols.map((c) => `${c.id}:${c.name}:${c.item_count}`).join('|')}`,
        '<option value="">Todas as coleções</option>' +
          cols.map((c) => `<option value="${c.id}">${escapeHtml(c.name)} (${c.item_count})</option>`).join(''),
        state.selectedCollectionId ? String(state.selectedCollectionId) : ''
      );
      renderLibraryRows();

      const wqEl = shadowRoot.getElementById('ttrl-watch-queue-list');
      if (wqEl) {
        const q = state.watchQueue || [];
        wqEl.innerHTML = q.length
          ? q
              .map(
                (item) => `<div class="log-row">
                  <span class="ok-tag">#${item.id}</span>
                  <span class="url">${escapeHtml(item.author || '@_')} · ${escapeHtml(item.description || item.url)}</span>
                  <button class="mini-btn" data-nav-url="${escapeHtml(item.url)}">Abrir</button>
                  <button class="mini-del" data-del-wq="${item.id}">x</button>
                </div>`
              )
              .join('')
          : '<div class="empty-log">Fila Assistir Depois vazia (aperte Shift+Q em qualquer vídeo).</div>';
      }

      const wlEl = shadowRoot.getElementById('ttrl-watchlist-list');
      if (wlEl) {
        const wl = state.watchlist || [];
        wlEl.innerHTML = wl.length
          ? wl
              .map(
                (c) => `<div class="log-row">
                  <strong style="color:#67e8f9">${escapeHtml(c.author)}</strong>
                  <span class="url">${c.last_seen_video_id ? `visto até ${escapeHtml(c.last_seen_video_id)}` : 'novo'}${c.notes ? ` · ${escapeHtml(c.notes)}` : ''}</span>
                  <button class="mini-btn" data-wl-seen="${escapeHtml(c.author)}" title="Marcar vídeo atual como visto até aqui">Visto</button>
                  <button class="mini-btn" data-nav-url="https://www.tiktok.com/${escapeHtml(c.author)}">Perfil</button>
                  <button class="mini-del" data-del-wl="${escapeHtml(c.author)}">x</button>
                </div>`
              )
              .join('')
          : '<div class="empty-log">Nenhum criador na Watchlist offline.</div>';
      }

      const bd = state.batchDownloads || { total: 0, queued: 0, running: 0, done: 0, failed: 0, items: [] };
      setTxt(
        'ttrl-batch-summary',
        `Batch Queue: ${bd.running} rodando · ${bd.queued} na fila · ${bd.done} concluídos · ${bd.failed} falhas`
      );
      const bdEl = shadowRoot.getElementById('ttrl-batch-list');
      if (bdEl) {
        bdEl.innerHTML = bd.items?.length
          ? bd.items
              .slice(0, 12)
              .map(
                (it) => `<div class="log-row">
                  <span class="${it.status === 'done' ? 'ok-tag' : it.status === 'failed' ? 'err-tag' : ''}">[${escapeHtml(it.status)}]</span>
                  <span class="url">${escapeHtml(it.author || it.url)} · ${escapeHtml(it.message)}</span>
                </div>`
              )
              .join('')
          : '<div class="empty-log">Nenhum download em lote enfileirado.</div>';
      }
      const pendEl = shadowRoot.getElementById('ttrl-pending-list');
      if (pendEl) {
        const pends = state.pendingFavorites || [];
        if (!pends.length) {
          pendEl.innerHTML = '<div class="empty-log">Nenhum favorito falhou (fila anti-perda zerada).</div>';
        } else {
          pendEl.innerHTML = pends
            .map(
              (p) => `<div class="log-row">
                <span class="err-tag">HTTP ${p.status_code}</span>
                <span class="url">${escapeHtml(p.author)} ${escapeHtml(p.url)}</span>
                <button class="mini-btn" data-nav-url="${escapeHtml(p.url)}">Abrir</button>
                <button class="mini-btn" data-resolve-pend="${p.id}">OK</button>
              </div>`
            )
            .join('');
        }
      }
      return;
    }

    // Tab 5: Network, Feed Rules & Plugins
    if (tab === 'net') {
      setChk('ttrl-feed-enabled', state.feedRules?.enabled);
      setChk('ttrl-feed-sponsor', state.feedRules?.skip_sponsored);
      setChk('ttrl-feed-live', state.feedRules?.skip_live);
      setVal('ttrl-filter-mode', state.network.filter_mode || 'off');
      const bypassBtn = shadowRoot.getElementById('ttrl-btn-bypass');
      if (bypassBtn) {
        bypassBtn.textContent = state.network.diagnostic_bypass ? 'Desativar Bypass' : 'Bypass 1-Clique (Alt+Shift+B)';
        bypassBtn.classList.toggle('danger', state.network.diagnostic_bypass);
      }
      setTxt(
        'ttrl-eng-stats',
        `Favoritos/Likes OK: ${state.network.engagement_ok_total} | Falhas HTTP: ${state.network.engagement_fail_total} | Bloqueados: ${state.network.blocked_total} | net_rules: ${state.network.custom_rules_count}`
      );
      const engLog = shadowRoot.getElementById('ttrl-eng-log');
      if (engLog) {
        const rows = state.network.recent_engagement || [];
        engLog.innerHTML = rows.length
          ? rows
              .slice(0, 10)
              .map(
                (ev) =>
                  `<div class="log-row"><span class="${ev.ok ? 'ok-tag' : 'err-tag'}">${escapeHtml(ev.action)} ${ev.status_code}</span><span class="url">[${escapeHtml(ev.filter_mode)}] ${escapeHtml(ev.endpoint)}</span></div>`
              )
              .join('')
          : '<div class="empty-log">Aguardando clique em Favoritar ou Curtir...</div>';
      }
      const plugEl = shadowRoot.getElementById('ttrl-plugins-list');
      if (plugEl) {
        const list = state.plugins || [];
        plugEl.innerHTML = list.length
          ? list
              .map(
                (pl) => `<label class="row">
                  <div><strong>${escapeHtml(pl.name)}</strong> <small style="color:#94a3b8">v${escapeHtml(pl.version)} (${escapeHtml(pl.id)})</small><div class="meta" style="margin:2px 0 0">${escapeHtml(pl.description)}</div></div>
                  <input type="checkbox" data-plugin-toggle="${escapeHtml(pl.id)}" ${pl.enabled ? 'checked' : ''} />
                </label>`
              )
              .join('')
          : '<div class="empty-log">Nenhum plugin em plugins/.</div>';
      }
      renderPluginStudioCards();
      return;
    }

    // Tab 6: Window, Split View, Monitor Snap, Profiles & Hardware Guard
    if (tab === 'sys') {
      setChk('ttrl-chk-top', state.alwaysOnTop);
      setChk('ttrl-chk-frameless', state.frameless);
      setVal('ttrl-backdrop-mat', state.backdropMaterial || 'none');
      setVal('ttrl-win-opacity', Math.round((state.windowOpacity || 1) * 100));
      setTxt('ttrl-win-opacity-val', `${Math.round((state.windowOpacity || 1) * 100)}%`);
      setChk('ttrl-chk-tray-close', state.minimizeToTrayOnClose);
      setChk('ttrl-chk-ghk', state.enableGlobalHotkeys);
      setChk('ttrl-chk-smtc', state.enableSmtc);
      setChk('ttrl-chk-split', state.splitViewEnabled);
      setVal('ttrl-split-url', state.splitViewUrl || 'https://www.tiktok.com/explore');
      setVal('ttrl-split-ratio', Math.round((state.splitViewRatio || 0.62) * 100));
      setTxt('ttrl-split-ratio-val', `${Math.round((state.splitViewRatio || 0.62) * 100)}%`);

      const mons = state.monitors || [];
      syncSelectOptions(
        'ttrl-mon-select',
        `mon:${mons.map((m) => `${m.index}:${m.name}:${m.width}x${m.height}`).join('|')}`,
        mons.length
          ? mons
              .map((m) => `<option value="${m.index}">#${m.index + 1} ${escapeHtml(m.name)} (${m.width}x${m.height})</option>`)
              .join('')
          : '<option value="0">Monitor 1</option>',
        shadowRoot.getElementById('ttrl-mon-select')?.value || '0'
      );

      setVal('ttrl-disk-cache-mb', state.diskCacheMb || 0);
      setChk('ttrl-chk-gamemode', state.gameModeAuto);
      setChk('ttrl-chk-perfhud', state.perfHud);
      setChk('ttrl-chk-lowmem', state.lowMemoryWhenMinimized);
      setChk('ttrl-chk-purge-exit', state.purgeCacheOnExit);
      setTxt(
        'ttrl-cache-stats',
        `Cache limpavel: ${formatMb(state.cache.disposable_cache_bytes)} | Perfil: ${formatMb(state.cache.total_profile_bytes)} | Rust RAM: ${state.rustRamMb} MB${state.gameModeActiveProcess ? ` | Game Mode ATIVO (${state.gameModeActiveProcess})` : ''}`
      );

      const profs = state.availableProfiles || ['default'];
      syncSelectOptions(
        'ttrl-profile-select',
        `prof:${profs.join('|')}`,
        profs.map((p) => `<option value="${escapeHtml(p)}">${escapeHtml(p)}</option>`).join(''),
        state.activeProfile
      );
      const themes = state.availableThemes || ['oled-obsidian'];
      syncSelectOptions(
        'ttrl-theme-select',
        `thm:${themes.join('|')}`,
        themes.map((t) => `<option value="${escapeHtml(t)}">${escapeHtml(t)}</option>`).join(''),
        state.activeTheme
      );
    }
  }

  function mountUi() {
    if (shadowRoot || !document.body) return;
    const host = document.createElement('div');
    host.id = '__ttrl_ui_host';
    host.style.setProperty('--ttrl-ui-accent', state.appearance.accent_color || '#22d3ee');
    shadowRoot = host.attachShadow({ mode: 'open' });

    const accentSwatchHtml = ACCENT_SWATCHES.map(
      (hex) => `<button class="swatch" data-accent-swatch="${hex}" style="background:${hex}" title="${hex}"></button>`
    ).join('');
    const textSwatchHtml = TEXT_SWATCHES.map((hex) =>
      hex
        ? `<button class="swatch" data-text-swatch="${hex}" style="background:${hex}" title="${hex}"></button>`
        : `<button class="swatch reset-swatch" data-text-swatch="" title="Padrão">A</button>`
    ).join('');

    shadowRoot.innerHTML = `
      <style>
        :host { all: initial; font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif; --acc: var(--ttrl-ui-accent, #22d3ee); }
        #ttrl-hud { position: fixed; right: 16px; top: 12px; z-index: 2147483640; display: flex; align-items: center; gap: 4px; padding: 4px; border-radius: 10px; background: rgba(10, 10, 14, 0.88); border: 1px solid rgba(255, 255, 255, 0.12); box-shadow: 0 6px 18px rgba(0, 0, 0, 0.45); opacity: 0.55; transition: opacity 150ms ease; }
        #ttrl-hud:hover { opacity: 1; }
        #ttrl-hud .hud-extra { display: none; }
        #ttrl-hud:hover .hud-extra { display: inline-flex; }
        .hud-btn { appearance: none; border: 1px solid transparent; background: rgba(255, 255, 255, 0.06); color: #e4e4e7; font-size: 11px; font-weight: 600; padding: 4px 8px; border-radius: 6px; cursor: pointer; line-height: 1.2; }
        .hud-btn:hover { background: rgba(255, 255, 255, 0.14); }
        .hud-btn.active { background: color-mix(in srgb, var(--acc) 22%, transparent); border-color: color-mix(in srgb, var(--acc) 65%, transparent); color: #fff; }
        .hud-btn.warn { background: rgba(245, 158, 11, 0.22); border-color: rgba(245, 158, 11, 0.7); color: #fcd34d; }
        #ttrl-toast { position: fixed; left: 50%; bottom: 24px; transform: translateX(-50%) translateY(10px); z-index: 2147483646; background: #111217; color: #f4f4f5; border: 1px solid color-mix(in srgb, var(--acc) 55%, transparent); padding: 8px 14px; border-radius: 8px; font-size: 12px; font-weight: 500; opacity: 0; pointer-events: none; transition: opacity 140ms ease, transform 140ms ease; }
        #ttrl-toast.visible { opacity: 1; transform: translateX(-50%) translateY(0); }
        #ttrl-panel-wrap { position: fixed; inset: 0; z-index: 2147483645; background: rgba(0, 0, 0, 0.64); display: none; align-items: center; justify-content: center; }
        #ttrl-panel-wrap.open { display: flex; }
        #ttrl-panel { width: min(748px, 95vw); max-height: 88vh; display: flex; flex-direction: column; background: #0c0d11; color: #f4f4f5; border: 1px solid rgba(255, 255, 255, 0.12); border-radius: 14px; overflow: hidden; box-shadow: 0 24px 60px rgba(0, 0, 0, 0.8); }
        .hdr { display: flex; align-items: center; justify-content: space-between; padding: 13px 18px; border-bottom: 1px solid rgba(255, 255, 255, 0.08); }
        .hdr h2 { margin: 0; font-size: 15px; font-weight: 700; }
        .hdr small { color: #a1a1aa; font-size: 11px; }
        .tabs { display: flex; flex-wrap: nowrap; overflow-x: auto; gap: 5px; padding: 9px 18px; background: #101218; border-bottom: 1px solid rgba(255, 255, 255, 0.07); }
        .tab-btn { appearance: none; border: 1px solid rgba(255, 255, 255, 0.08); background: #171a23; color: #a1a1aa; font-size: 11.5px; font-weight: 600; padding: 6px 10px; border-radius: 8px; cursor: pointer; white-space: nowrap; flex-shrink: 0; }
        .tab-btn.active { background: color-mix(in srgb, var(--acc) 20%, #171a23); border-color: var(--acc); color: #fff; }
        .body-scroll { padding: 14px 18px 18px; overflow-y: auto; }
        .tab-pane { display: none; }
        .tab-pane.active { display: block; }
        .sec { margin-bottom: 12px; padding: 12px; border-radius: 10px; background: #13151c; border: 1px solid rgba(255, 255, 255, 0.06); }
        .sec:last-child { margin-bottom: 0; }
        .sec-title { font-size: 11px; text-transform: uppercase; letter-spacing: 0.08em; color: #94a3b8; margin: 0 0 10px 0; font-weight: 700; }
        .preset-grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(136px, 1fr)); gap: 8px; margin-bottom: 10px; }
        .preset-card { background: #191c26; border: 1px solid rgba(255, 255, 255, 0.08); border-radius: 9px; padding: 8px 10px; cursor: pointer; }
        .preset-card:hover { border-color: rgba(255, 255, 255, 0.28); }
        .preset-card.selected { border-color: var(--acc); background: color-mix(in srgb, var(--acc) 14%, #191c26); }
        .preset-top { display: flex; align-items: center; justify-content: space-between; gap: 4px; margin-bottom: 4px; }
        .preset-name { font-size: 12px; font-weight: 700; }
        .preset-meta { display: flex; align-items: center; gap: 5px; font-size: 10px; color: #a1a1aa; overflow: hidden; white-space: nowrap; text-overflow: ellipsis; }
        .dot { width: 9px; height: 9px; border-radius: 999px; flex-shrink: 0; border: 1px solid rgba(255, 255, 255, 0.25); }
        .mini-del, .mini-btn { appearance: none; border: 1px solid rgba(255,255,255,0.14); background: #222634; color: #e4e4e7; font-size: 10px; border-radius: 5px; padding: 2px 7px; cursor: pointer; }
        .mini-del { background: rgba(239,68,68,0.2); color: #fca5a5; border-color: transparent; }
        .row { display: flex; align-items: center; justify-content: space-between; gap: 10px; margin-bottom: 8px; font-size: 12.5px; }
        .row:last-child { margin-bottom: 0; }
        .swatches { display: flex; align-items: center; gap: 5px; flex-wrap: wrap; }
        .swatch { width: 19px; height: 19px; border-radius: 999px; border: 1px solid rgba(255, 255, 255, 0.3); cursor: pointer; padding: 0; }
        .reset-swatch { background: #27272a; color: #e4e4e7; font-size: 10px; font-weight: 700; }
        .btn-row { display: flex; flex-wrap: wrap; gap: 7px; margin-top: 8px; }
        button.action { appearance: none; border: 1px solid rgba(255, 255, 255, 0.14); background: #1b1e28; color: #f4f4f5; font-size: 11.5px; font-weight: 600; padding: 6px 10px; border-radius: 8px; cursor: pointer; }
        button.action:hover { background: #262b38; }
        button.action.danger { border-color: rgba(245, 158, 11, 0.65); background: rgba(245, 158, 11, 0.16); color: #fde68a; }
        select, input[type="text"], input[type="number"] { background: #1b1e28; color: #f4f4f5; border: 1px solid rgba(255, 255, 255, 0.16); border-radius: 8px; padding: 5px 9px; font-size: 12px; }
        input[type="range"] { width: 140px; accent-color: var(--acc); }
        input[type="color"] { width: 26px; height: 22px; border: 1px solid rgba(255,255,255,0.2); border-radius: 6px; background: transparent; padding: 0; cursor: pointer; }
        .eq-grid { display: grid; grid-template-columns: repeat(5, 1fr); gap: 6px; margin-top: 8px; }
        .eq-col { display: flex; flex-direction: column; align-items: center; gap: 4px; font-size: 10px; color: #a1a1aa; }
        .eq-col input { width: 100%; }
        .meta { font-size: 11px; color: #a1a1aa; margin-top: 6px; line-height: 1.45; }
        .log-box { margin-top: 8px; max-height: 140px; overflow-y: auto; background: #090a0d; border: 1px solid rgba(255, 255, 255, 0.06); border-radius: 8px; padding: 6px; font-family: ui-monospace, Consolas, monospace; font-size: 11px; }
        .log-row { display: flex; align-items: center; gap: 6px; padding: 3px 0; border-bottom: 1px solid rgba(255, 255, 255, 0.04); }
        .lib-row-wrap { border-bottom: 1px solid rgba(255,255,255,0.05); }
        .lib-row { display: flex; align-items: center; justify-content: space-between; gap: 8px; padding: 6px 4px; font-family: system-ui, sans-serif; }
        .lib-edit-box { display: flex; flex-direction: column; gap: 5px; padding: 6px 6px 8px; background: #12141c; border-radius: 6px; margin-bottom: 6px; }
        .lib-edit-box input { width: 100%; box-sizing: border-box; font-size: 11px; padding: 4px 7px; }
        .lib-edit-btns { display: flex; gap: 6px; }
        .plugin-card { margin-top: 8px; padding: 8px 10px; border-radius: 8px; background: #171a24; border: 1px solid rgba(255,255,255,0.08); font-size: 12px; }
        .plugin-card-hdr { font-size: 10px; text-transform: uppercase; letter-spacing: 0.06em; color: var(--acc); margin-bottom: 4px; font-weight: 700; }
        .lib-main { min-width: 0; flex: 1; }
        .lib-head { display: flex; gap: 8px; font-size: 11.5px; color: #e4e4e7; }
        .lib-desc { font-size: 11px; color: #a1a1aa; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
        .lib-tags { font-size: 10px; color: var(--acc); }
        .lib-acts { display: flex; gap: 4px; flex-shrink: 0; }
        .ok-tag { color: #4ade80; flex-shrink: 0; font-weight: 700; }
        .err-tag { color: #fbbf24; flex-shrink: 0; font-weight: 700; }
        .url { color: #a1a1aa; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; flex: 1; }
        .empty-log { color: #71717a; padding: 4px; }
      </style>

      <div id="ttrl-hud" role="toolbar" aria-label="Controles do Launcher">
        <button id="ttrl-hud-speed" class="hud-btn hud-extra" title="Velocidade">1x</button>
        <button id="ttrl-hud-loop" class="hud-btn hud-extra" title="Loop">Loop</button>
        <button id="ttrl-hud-snap" class="hud-btn hud-extra" title="Snapshot 1:1 (Alt+Shift+S)">Snap</button>
        <button id="ttrl-hud-pip" class="hud-btn hud-extra" title="Mini-Player PiP (Alt+P)">Mini</button>
        <button id="ttrl-hud-net" class="hud-btn hud-extra" title="Rede & Favoritos">NET OFF</button>
        <button id="ttrl-hud-panel" class="hud-btn" title="Abrir TokForge Studio v0.4 (Alt+L)">Studio</button>
      </div>

      <div id="ttrl-panel-wrap">
        <div id="ttrl-panel" role="dialog" aria-label="TokForge Studio v0.4">
          <div class="hdr">
            <div>
              <h2>TokForge Studio · v0.4</h2>
              <small>Alt+L (Studio) · Alt+T (Clean Engine) · Alt+S (Notas) · Shift+Q (Fila) · Alt+P (PiP)</small>
            </div>
            <button id="ttrl-close" class="action">Fechar</button>
          </div>

          <div class="tabs">
            <button class="tab-btn active" data-tab="style">Presets &amp; Estilo</button>
            <button class="tab-btn" data-tab="fx">Shaders &amp; Fundo</button>
            <button class="tab-btn" data-tab="player">Player &amp; Áudio</button>
            <button class="tab-btn" data-tab="vault">Cofre &amp; Favs</button>
            <button class="tab-btn" data-tab="net">Rede &amp; Plugins</button>
            <button class="tab-btn" data-tab="sys">Janela &amp; Sistema</button>
          </div>

          <div class="body-scroll">
            <div class="tab-pane active" data-pane="style">
              <div class="sec">
                <div class="sec-title">Presets TokForge (MIT) &amp; Personalizados</div>
                <div id="ttrl-preset-grid" class="preset-grid"></div>
                <div class="btn-row">
                  <input id="ttrl-preset-name" type="text" placeholder="Nome do preset..." />
                  <button id="ttrl-save-preset" class="action">Salvar visual</button>
                </div>
              </div>
              <div class="sec">
                <div class="sec-title">Tipografia (Sistema + Custom), Cores &amp; Modo Cinema</div>
                <div class="row"><label>Fonte</label><select id="ttrl-font-select"></select></div>
                <div class="row"><span>Escala (<span id="ttrl-font-scale-val">100%</span>)</span><input id="ttrl-font-scale" type="range" min="0.85" max="1.25" step="0.05" value="1" /></div>
                <label class="row"><span>Sombra de legibilidade no texto</span><input id="ttrl-text-shadow" type="checkbox" /></label>
                <div class="row"><span>Cor do texto</span><div class="swatches">${textSwatchHtml}<input id="ttrl-text-color" type="color" value="#f4f4f5" /></div></div>
                <div class="row"><span>Cor de acento</span><div class="swatches">${accentSwatchHtml}<input id="ttrl-accent-color" type="color" value="#22d3ee" /></div></div>
                <label class="row"><span>Modo Cinema: auto-esconder sidebar (hover na borda esquerda)</span><input id="ttrl-cinema-sidebar" type="checkbox" /></label>
                <label class="row"><span>Comentários em drawer flutuante translúcido</span><input id="ttrl-float-comments" type="checkbox" /></label>
              </div>
            </div>

            <div class="tab-pane" data-pane="fx">
              <div class="sec">
                <div class="sec-title">Background (Shaders GLSL MIT · Imagem Local)</div>
                <div class="row"><label>Fundo ativo</label><select id="ttrl-bg-select"></select></div>
                <div class="btn-row">
                  <button id="ttrl-upload-bg-btn" class="action">Subir imagem de fundo</button>
                  <input id="ttrl-upload-bg-input" type="file" accept="image/webp,image/png,image/jpeg,image/gif" style="display:none" />
                </div>
                <div class="row" style="margin-top:8px"><span>Escurecer (<span id="ttrl-bg-dim-val">42%</span>)</span><input id="ttrl-bg-dim" type="range" min="0" max="85" step="2" value="42" /></div>
                <div class="row"><span>Blur (<span id="ttrl-bg-blur-val">0px</span>)</span><input id="ttrl-bg-blur" type="range" min="0" max="24" step="1" value="0" /></div>
                <div class="row"><span>Opacidade sidebar (<span id="ttrl-surface-op-val">92%</span>)</span><input id="ttrl-surface-op" type="range" min="35" max="100" step="2" value="92" /></div>
                <label class="row"><span>Remover barras laterais do vídeo (Pure Video)</span><input id="ttrl-remove-pillarbox" type="checkbox" checked /></label>
              </div>
              <div class="sec">
                <div class="sec-title">Shaders GLSL Overlay (.frag) &amp; Stickers Locais</div>
                <div class="row"><label>Shader GLSL overlay (assets/shaders/*.frag)</label><select id="ttrl-shader-select"></select></div>
                <div class="row"><label>Sticker local (upload GIF/WebP/PNG)</label><select id="ttrl-sticker-select"></select></div>
                <div class="row">
                  <span>Posição / Tamanho (<span id="ttrl-sticker-size-val">110px</span>)</span>
                  <div style="display:flex;gap:6px;align-items:center">
                    <select id="ttrl-sticker-corner">
                      <option value="bottom-left">Inf. Esq.</option>
                      <option value="bottom-right">Inf. Dir.</option>
                      <option value="top-left">Sup. Esq.</option>
                      <option value="top-right">Sup. Dir.</option>
                    </select>
                    <input id="ttrl-sticker-size" type="range" min="48" max="240" step="6" value="110" style="width:90px" />
                  </div>
                </div>
                <div class="btn-row">
                  <button id="ttrl-upload-stk-btn" class="action">Subir sticker GIF/WebP</button>
                  <input id="ttrl-upload-stk-input" type="file" accept="image/webp,image/png,image/gif" style="display:none" />
                </div>
              </div>
            </div>

            <div class="tab-pane" data-pane="player">
              <div class="sec">
                <div class="sec-title">Player Pro (Frame-step ,/. · Loop A-B [/]/\\ · Ctrl+Scroll Zoom)</div>
                <label class="row"><span>Mostrar barra compacta no topo direito</span><input id="ttrl-chk-hud" type="checkbox" /></label>
                <label class="row"><span>Loop automático no vídeo</span><input id="ttrl-chk-loop" type="checkbox" /></label>
                <label class="row"><span>Auto-Advance (avançar ao terminar — fila ou feed)</span><input id="ttrl-chk-autoadv" type="checkbox" /></label>
                <label class="row"><span>Preservar pitch do áudio ao mudar velocidade</span><input id="ttrl-chk-pitch" type="checkbox" checked /></label>
                <div class="btn-row">
                  <button id="ttrl-btn-speed" class="action">Velocidade +</button>
                  <button id="ttrl-btn-fprev" class="action">Frame -1 (,)</button>
                  <button id="ttrl-btn-fnext" class="action">Frame +1 (.)</button>
                  <button id="ttrl-btn-loopa" class="action">Marcar A ([)</button>
                  <button id="ttrl-btn-loopb" class="action">Marcar B (])</button>
                  <button id="ttrl-btn-loopc" class="action">Limpar A-B</button>
                  <button id="ttrl-btn-zreset" class="action">Zoom 100%</button>
                  <button id="ttrl-btn-snap" class="action">Snapshot 1:1</button>
                </div>
                <div class="row" style="margin-top:10px"><span>Brilho / Contraste / Saturação</span>
                  <div style="display:flex;gap:6px">
                    <input id="ttrl-vf-bright" type="range" min="50" max="170" value="100" style="width:75px" title="Brilho" />
                    <input id="ttrl-vf-contrast" type="range" min="50" max="170" value="100" style="width:75px" title="Contraste" />
                    <input id="ttrl-vf-sat" type="range" min="50" max="170" value="100" style="width:75px" title="Saturação" />
                  </div>
                </div>
              </div>
              <div class="sec">
                <div class="sec-title">Áudio Pro (WebAudio — OFF por padrão)</div>
                <label class="row"><span>Normalizador de Loudness (Compressor)</span><input id="ttrl-audio-norm" type="checkbox" /></label>
                <label class="row"><span>Equalizador 5 bandas</span><input id="ttrl-audio-eq" type="checkbox" /></label>
                <label class="row"><span>Áudio Reativo (alimenta u_bass/u_mid/u_high nos shaders .frag)</span><input id="ttrl-audio-reactive" type="checkbox" /></label>
                <div class="eq-grid">
                  <div class="eq-col"><span>60Hz</span><input id="ttrl-eq-0" type="range" min="-12" max="12" step="1" value="0" /></div>
                  <div class="eq-col"><span>230Hz</span><input id="ttrl-eq-1" type="range" min="-12" max="12" step="1" value="0" /></div>
                  <div class="eq-col"><span>910Hz</span><input id="ttrl-eq-2" type="range" min="-12" max="12" step="1" value="0" /></div>
                  <div class="eq-col"><span>3.6k</span><input id="ttrl-eq-3" type="range" min="-12" max="12" step="1" value="0" /></div>
                  <div class="eq-col"><span>14k</span><input id="ttrl-eq-4" type="range" min="-12" max="12" step="1" value="0" /></div>
                </div>
                <div class="row" style="margin-top:8px"><label>Saída de áudio</label><select id="ttrl-audio-sink"><option value="">Padrão do sistema</option></select></div>
              </div>
              <div class="sec">
                <div class="sec-title">Suíte Criador &amp; Clipe A-B → Ctrl+V (MPV · yt-dlp · ffmpeg · Obsidian)</div>
                <div class="btn-row">
                  <button id="ttrl-btn-mpv" class="action">Abrir no MPV (NVDEC)</button>
                  <button id="ttrl-btn-dl-vid" class="action">Baixar MP4</button>
                  <button id="ttrl-btn-dl-wav" class="action">WAV</button>
                  <button id="ttrl-btn-dl-mp3" class="action">MP3</button>
                  <button id="ttrl-btn-dl-ab" class="action">Clipe A-B MP4</button>
                  <button id="ttrl-btn-dl-gif" class="action">A-B GIF (Ctrl+V)</button>
                  <button id="ttrl-btn-dl-webp" class="action">A-B WebP (Ctrl+V)</button>
                  <button id="ttrl-btn-dl-disc" class="action">A-B Discord &lt;10MB (Ctrl+V)</button>
                  <button id="ttrl-btn-enqueue-q" class="action">+ Fila (Shift+Q)</button>
                  <button id="ttrl-btn-obs" class="action">Obsidian (Alt+S)</button>
                  <button id="ttrl-btn-dl-dir" class="action">Pasta Downloads</button>
                </div>
              </div>
            </div>

            <div class="tab-pane" data-pane="vault">
              <div class="sec">
                <div class="sec-title">Cofre Local SQLite v2 (Coleções, Export, Import Oficial &amp; Backup zstd)</div>
                <div id="ttrl-lib-summary" class="meta" style="margin:0 0 8px"></div>
                <div class="btn-row" style="margin-top:0">
                  <input id="ttrl-lib-q" type="text" placeholder="Buscar por @autor, legenda, tag ou nota..." style="flex:1" />
                  <select id="ttrl-col-select" style="max-width:160px"><option value="">Todas as coleções</option></select>
                  <label style="display:flex;align-items:center;gap:4px;font-size:12px"><input id="ttrl-lib-onlyfav" type="checkbox" /> Só Favs</label>
                  <button id="ttrl-btn-local-fav" class="action">★ Fav Atual</button>
                </div>
                <div class="btn-row">
                  <input id="ttrl-new-col" type="text" placeholder="Nova coleção..." style="width:130px" />
                  <button id="ttrl-btn-create-col" class="action">Criar</button>
                  <button id="ttrl-btn-del-col" class="action" title="Excluir coleção selecionada">Excluir Col.</button>
                  <button id="ttrl-btn-exp-json" class="action">Exp. JSON</button>
                  <button id="ttrl-btn-exp-csv" class="action">Exp. CSV</button>
                  <button id="ttrl-btn-exp-base" class="action">Exp. .base</button>
                  <button id="ttrl-btn-backup-zstd" class="action">Backup zstd</button>
                </div>
                <div class="btn-row">
                  <input id="ttrl-import-json-path" type="text" placeholder="Caminho de user_data_tiktok.json..." style="flex:1" />
                  <button id="ttrl-btn-import-json" class="action">Importar JSON Oficial</button>
                </div>
                <div id="ttrl-lib-list" class="log-box" style="max-height:150px"></div>
              </div>
              <div class="sec">
                <div class="sec-title">Fila "Assistir Depois" (Shift+Q) &amp; Watchlist Offline de Criadores</div>
                <div class="btn-row" style="margin-top:0">
                  <button id="ttrl-btn-wq-next" class="action">▶ Tocar Próximo da Fila</button>
                  <input id="ttrl-wl-author" type="text" placeholder="@criador prioritário..." style="width:155px" />
                  <input id="ttrl-wl-note" type="text" placeholder="Nota..." style="flex:1" />
                  <button id="ttrl-btn-wl-add" class="action">+ Watchlist</button>
                </div>
                <div id="ttrl-watch-queue-list" class="log-box" style="max-height:85px"></div>
                <div id="ttrl-watchlist-list" class="log-box" style="max-height:85px"></div>
              </div>
              <div class="sec">
                <div class="sec-title">Download em Lote (Batch Queue Rust) &amp; Fila Anti-Perda</div>
                <div id="ttrl-batch-summary" class="meta" style="margin:0 0 6px"></div>
                <div class="btn-row" style="margin-top:0">
                  <button id="ttrl-btn-batch-favs" class="action">Baixar Favs (MP4)</button>
                  <button id="ttrl-btn-batch-col" class="action">Baixar Coleção</button>
                  <button id="ttrl-btn-batch-wq" class="action">Baixar Fila</button>
                  <button id="ttrl-btn-batch-pend" class="action">Baixar Anti-Perda</button>
                  <button id="ttrl-btn-batch-clear" class="action">Limpar Concluídos</button>
                </div>
                <div id="ttrl-batch-list" class="log-box" style="max-height:85px"></div>
                <div id="ttrl-pending-list" class="log-box" style="max-height:85px"></div>
              </div>
            </div>

            <div class="tab-pane" data-pane="net">
              <div class="sec">
                <div class="sec-title">Filtro Nativo Seletivo (Zero Wildcard "*") &amp; Monitor Passivo</div>
                <div class="row">
                  <label>Nível</label>
                  <select id="ttrl-filter-mode">
                    <option value="off">OFF — Zero bloqueio (0 IPC)</option>
                    <option value="safe">SAFE — 3rd-party/Ads + net_rules.toml</option>
                    <option value="strict">STRICT — Experimental (risco 80/8)</option>
                  </select>
                </div>
                <div class="btn-row">
                  <button id="ttrl-btn-bypass" class="action">Bypass 1-Clique (Alt+Shift+B)</button>
                  <button id="ttrl-btn-netrules" class="action">Editar net_rules.toml</button>
                  <button id="ttrl-btn-clear-eng" class="action">Limpar Log</button>
                </div>
                <div id="ttrl-eng-stats" class="meta"></div>
                <div id="ttrl-eng-log" class="log-box"></div>
              </div>
              <div class="sec">
                <div class="sec-title">Filtros de Feed (feed_rules.toml — 100% DOM) &amp; Hotfix DOM</div>
                <label class="row"><span>Ativar filtros automáticos de feed (OFF por padrão)</span><input id="ttrl-feed-enabled" type="checkbox" /></label>
                <label class="row"><span>Pular vídeos patrocinados/anúncios no DOM</span><input id="ttrl-feed-sponsor" type="checkbox" /></label>
                <label class="row"><span>Pular cards de LIVE no feed</span><input id="ttrl-feed-live" type="checkbox" /></label>
                <div class="btn-row">
                  <button id="ttrl-btn-feedrules" class="action">Editar feed_rules.toml</button>
                  <button id="ttrl-btn-seloverride" class="action">Editar selectors_override.toml</button>
                  <button id="ttrl-btn-selreload" class="action">Recarregar Hotfix DOM</button>
                </div>
              </div>
              <div class="sec">
                <div class="sec-title">Plugins SDK v2 (plugins/*/plugin.toml — Hot-Reload &amp; .zip Auditado)</div>
                <div id="ttrl-plugins-list"></div>
                <div id="ttrl-plugin-cards" style="display:none"></div>
                <div class="btn-row">
                  <input id="ttrl-plug-zip-path" type="text" placeholder="Caminho do plugin .zip..." style="flex:1" />
                  <button id="ttrl-btn-plug-zip" class="action">Instalar .zip</button>
                  <button id="ttrl-btn-plugins-dir" class="action">Pasta plugins/</button>
                </div>
              </div>
            </div>

            <div class="tab-pane" data-pane="sys">
              <div class="sec">
                <div class="sec-title">Janela Win32, Tray, Hotkeys &amp; Protocolo</div>
                <label class="row"><span>Fixar no topo (Always-on-Top)</span><input id="ttrl-chk-top" type="checkbox" /></label>
                <label class="row"><span>Modo Frameless (barra superior fina customizada)</span><input id="ttrl-chk-frameless" type="checkbox" /></label>
                <div class="row">
                  <label>Material Windows 11 (DWM)</label>
                  <select id="ttrl-backdrop-mat">
                    <option value="none">Desligado</option>
                    <option value="mica">Mica</option>
                    <option value="acrylic">Acrylic</option>
                    <option value="tabbed">Mica Alt (Tabbed)</option>
                  </select>
                </div>
                <div class="row"><span>Opacidade da janela (<span id="ttrl-win-opacity-val">100%</span>)</span><input id="ttrl-win-opacity" type="range" min="35" max="100" step="5" value="100" /></div>
                <label class="row"><span>Fechar minimiza para a System Tray</span><input id="ttrl-chk-tray-close" type="checkbox" /></label>
                <label class="row"><span>Global Hotkeys (Boss Key Ctrl+Alt+H, Mídia Ctrl+Alt+Space/Setas/M)</span><input id="ttrl-chk-ghk" type="checkbox" /></label>
                <label class="row"><span>SMTC Windows 11 (teclas físicas/Bluetooth + overlay de mídia)</span><input id="ttrl-chk-smtc" type="checkbox" checked /></label>
                <div class="btn-row">
                  <button id="ttrl-btn-mini" class="action">Mini-Player (Alt+P)</button>
                  <button id="ttrl-btn-reg-proto" class="action">Registrar tiktok-rust://</button>
                  <button id="ttrl-btn-unreg-proto" class="action">Remover protocolo</button>
                </div>
              </div>
              <div class="sec">
                <div class="sec-title">Split View Nativo (Mesma Sessão) &amp; Presets por Monitor</div>
                <label class="row"><span>Ativar Split View (2 WebViews lado a lado)</span><input id="ttrl-chk-split" type="checkbox" /></label>
                <div class="row"><span>Proporção (<span id="ttrl-split-ratio-val">62%</span>)</span><input id="ttrl-split-ratio" type="range" min="35" max="80" step="2" value="62" /></div>
                <div class="btn-row">
                  <input id="ttrl-split-url" type="text" value="https://www.tiktok.com/explore" style="flex:1" />
                  <button id="ttrl-btn-split-apply" class="action">Aplicar Split</button>
                </div>
                <div class="btn-row">
                  <select id="ttrl-mon-select" style="max-width:210px"></select>
                  <button class="action" data-mon-preset="principal">Principal</button>
                  <button class="action" data-mon-preset="coluna_esquerda">Coluna Esq.</button>
                  <button class="action" data-mon-preset="coluna_direita">Coluna Dir.</button>
                  <button class="action" data-mon-preset="cinema">Cinema</button>
                  <button class="action" data-mon-preset="mini_topo_dir">Mini Topo</button>
                </div>
              </div>
              <div class="sec">
                <div class="sec-title">Hardware Guard (NVMe DRAM-less), Perfis &amp; Cache</div>
                <div class="row"><span>Cota cache disco NVMe em MB (0 = padrao)</span><input id="ttrl-disk-cache-mb" type="number" min="0" max="4096" step="32" value="0" style="width:90px" /></div>
                <label class="row"><span>Game / Render Mode automatico (pausa FX quando OBS/jogos abrem)</span><input id="ttrl-chk-gamemode" type="checkbox" /></label>
                <label class="row"><span>Perf HUD ao vivo (FPS / p95 / drops / RAM)</span><input id="ttrl-chk-perfhud" type="checkbox" /></label>
                <label class="row"><span>Low-Memory WebView2 ao minimizar</span><input id="ttrl-chk-lowmem" type="checkbox" /></label>
                <label class="row"><span>Limpar cache descartavel ao fechar (preserva login)</span><input id="ttrl-chk-purge-exit" type="checkbox" /></label>
                <div id="ttrl-cache-stats" class="meta"></div>
                <div class="btn-row">
                  <select id="ttrl-profile-select"></select>
                  <input id="ttrl-new-profile" type="text" placeholder="Novo perfil..." style="width:120px" />
                  <button id="ttrl-btn-create-prof" class="action">Criar</button>
                  <button id="ttrl-btn-switch-prof" class="action">Usar Perfil</button>
                </div>
                <div class="btn-row">
                  <select id="ttrl-theme-select"></select>
                  <button id="ttrl-btn-themes-dir" class="action">Pasta themes/</button>
                  <button id="ttrl-btn-purge" class="action">Limpar Cache</button>
                  <button id="ttrl-btn-reload" class="action">Recarregar</button>
                  <button id="ttrl-btn-devtools" class="action">DevTools</button>
                </div>
              </div>
            </div>
          </div>
        </div>
      </div>

      <div id="ttrl-toast" role="status" aria-live="polite"></div>
    `;

    document.body.appendChild(host);
    const on = (id, evt, fn) => shadowRoot.getElementById(id)?.addEventListener(evt, fn);

    // HUD & Modal close
    on('ttrl-hud-speed', 'click', cycleSpeed);
    on('ttrl-hud-loop', 'click', toggleLoop);
    on('ttrl-hud-snap', 'click', () => window.__TTRL_PRO__?.captureSnapshot());
    on('ttrl-hud-pip', 'click', () => postIpc({ cmd: 'toggle_mini_player' }));
    on('ttrl-hud-net', 'click', () => {
      state.activeTab = 'net';
      togglePanel(true);
    });
    on('ttrl-hud-panel', 'click', () => togglePanel());
    on('ttrl-close', 'click', () => togglePanel(false));
    shadowRoot.getElementById('ttrl-panel-wrap')?.addEventListener('click', (e) => {
      if (e.target && e.target.id === 'ttrl-panel-wrap') togglePanel(false);
    });

    for (const btn of shadowRoot.querySelectorAll('.tab-btn')) {
      btn.addEventListener('click', () => {
        state.activeTab = btn.dataset.tab || 'style';
        if (state.activeTab === 'vault') {
          postIpc({
            cmd: 'search_library',
            query: state.libraryQuery,
            only_favorites: state.libraryOnlyFav,
            collection_id: state.selectedCollectionId,
          });
        }
        if (state.activeTab === 'player') populateAudioOutputs();
        renderPanel();
      });
    }

    // Tab 1 events
    on('ttrl-preset-grid', 'click', (e) => {
      const del = e.target?.closest?.('[data-del-preset]');
      if (del) {
        e.stopPropagation();
        postIpc({ cmd: 'delete_custom_preset', preset_id: del.dataset.delPreset });
        return;
      }
      const card = e.target?.closest?.('[data-preset]');
      if (card) postIpc({ cmd: 'apply_preset', preset_id: card.dataset.preset });
    });
    on('ttrl-save-preset', 'click', () => {
      const inp = shadowRoot.getElementById('ttrl-preset-name');
      const name = (inp?.value || '').trim();
      if (!name) return showToast('Digite um nome para o preset');
      postIpc({ cmd: 'save_custom_preset', name });
      inp.value = '';
    });
    on('ttrl-font-select', 'change', (e) => pushAppearancePatch({ font_family: e.target.value }));
    on('ttrl-font-scale', 'input', (e) => setTxt('ttrl-font-scale-val', `${Math.round((parseFloat(e.target.value) || 1) * 100)}%`));
    on('ttrl-font-scale', 'change', (e) => pushAppearancePatch({ font_scale: parseFloat(e.target.value) || 1.0 }));
    on('ttrl-text-shadow', 'change', (e) => pushAppearancePatch({ text_shadow: e.target.checked }));
    on('ttrl-text-color', 'change', (e) => pushAppearancePatch({ text_color: e.target.value }));
    on('ttrl-accent-color', 'change', (e) => pushAppearancePatch({ accent_color: e.target.value }));
    on('ttrl-cinema-sidebar', 'change', (e) => pushAppearancePatch({ cinema_auto_hide_sidebar: e.target.checked }));
    on('ttrl-float-comments', 'change', (e) => pushAppearancePatch({ floating_comments_drawer: e.target.checked }));
    for (const sw of shadowRoot.querySelectorAll('[data-accent-swatch]')) {
      sw.addEventListener('click', () => pushAppearancePatch({ accent_color: sw.dataset.accentSwatch }));
    }
    for (const sw of shadowRoot.querySelectorAll('[data-text-swatch]')) {
      sw.addEventListener('click', () => pushAppearancePatch({ text_color: sw.dataset.textSwatch }));
    }

    // Tab 2 events
    on('ttrl-bg-select', 'change', (e) => pushAppearancePatch({ background: e.target.value }));
    on('ttrl-bg-dim', 'input', (e) => setTxt('ttrl-bg-dim-val', `${e.target.value}%`));
    on('ttrl-bg-dim', 'change', (e) => pushAppearancePatch({ bg_dim: (parseFloat(e.target.value) || 0) / 100 }));
    on('ttrl-bg-blur', 'input', (e) => setTxt('ttrl-bg-blur-val', `${e.target.value}px`));
    on('ttrl-bg-blur', 'change', (e) => pushAppearancePatch({ bg_blur: parseInt(e.target.value, 10) || 0 }));
    on('ttrl-surface-op', 'input', (e) => setTxt('ttrl-surface-op-val', `${e.target.value}%`));
    on('ttrl-surface-op', 'change', (e) => pushAppearancePatch({ surface_opacity: (parseFloat(e.target.value) || 92) / 100 }));
    on('ttrl-remove-pillarbox', 'change', (e) => pushAppearancePatch({ remove_video_pillarbox: e.target.checked }));
    on('ttrl-sticker-select', 'change', (e) => pushAppearancePatch({ sticker: e.target.value }));
    on('ttrl-sticker-corner', 'change', (e) => pushAppearancePatch({ sticker_corner: e.target.value }));
    on('ttrl-sticker-size', 'input', (e) => setTxt('ttrl-sticker-size-val', `${e.target.value}px`));
    on('ttrl-sticker-size', 'change', (e) => pushAppearancePatch({ sticker_size: parseInt(e.target.value, 10) || 110 }));
    on('ttrl-shader-select', 'change', (e) => pushAppearancePatch({ shader: e.target.value }));

    const bindUpload = (btnId, inpId, cmd, maxMb) => {
      const fi = shadowRoot.getElementById(inpId);
      on(btnId, 'click', () => fi?.click());
      fi?.addEventListener('change', () => {
        const f = fi.files?.[0];
        if (!f) return;
        if (f.size > maxMb * 1024 * 1024) return showToast(`Imagem excede ${maxMb} MB`);
        const rd = new FileReader();
        rd.onload = () => {
          if (typeof rd.result === 'string') postIpc({ cmd, filename: f.name, data_url: rd.result });
        };
        rd.readAsDataURL(f);
        fi.value = '';
      });
    };
    bindUpload('ttrl-upload-bg-btn', 'ttrl-upload-bg-input', 'upload_custom_bg', 8);
    bindUpload('ttrl-upload-stk-btn', 'ttrl-upload-stk-input', 'upload_custom_sticker', 4);

    // Tab 3 events (Player, Audio & Creator)
    on('ttrl-chk-hud', 'change', (e) => {
      state.enablePlayerHud = e.target.checked;
      savePlayerPrefs();
      renderHud();
    });
    on('ttrl-chk-loop', 'change', toggleLoop);
    on('ttrl-chk-autoadv', 'change', (e) => {
      state.autoAdvance = e.target.checked;
      savePlayerPrefs();
    });
    on('ttrl-chk-pitch', 'change', (e) => {
      state.preservesPitch = e.target.checked;
      savePlayerPrefs();
    });
    on('ttrl-btn-speed', 'click', cycleSpeed);
    on('ttrl-btn-fprev', 'click', () => window.__TTRL_PRO__?.stepFrame(-1));
    on('ttrl-btn-fnext', 'click', () => window.__TTRL_PRO__?.stepFrame(1));
    on('ttrl-btn-loopa', 'click', () => window.__TTRL_PRO__?.setLoopPoint('A'));
    on('ttrl-btn-loopb', 'click', () => window.__TTRL_PRO__?.setLoopPoint('B'));
    on('ttrl-btn-loopc', 'click', () => window.__TTRL_PRO__?.setLoopPoint('clear'));
    on('ttrl-btn-zreset', 'click', () => window.__TTRL_PRO__?.resetZoom());
    on('ttrl-btn-snap', 'click', () => window.__TTRL_PRO__?.captureSnapshot());

    const pushVf = () => {
      state.videoFilters = {
        brightness: (parseFloat(shadowRoot.getElementById('ttrl-vf-bright')?.value) || 100) / 100,
        contrast: (parseFloat(shadowRoot.getElementById('ttrl-vf-contrast')?.value) || 100) / 100,
        saturate: (parseFloat(shadowRoot.getElementById('ttrl-vf-sat')?.value) || 100) / 100,
      };
      window.__TTRL_PRO__?.applyVideoFilters(state.videoFilters);
      postIpc({ cmd: 'update_video_filters', filters: state.videoFilters });
    };
    on('ttrl-vf-bright', 'change', pushVf);
    on('ttrl-vf-contrast', 'change', pushVf);
    on('ttrl-vf-sat', 'change', pushVf);

    const pushAudio = () => {
      state.audio = {
        normalizer_enabled: Boolean(shadowRoot.getElementById('ttrl-audio-norm')?.checked),
        eq_enabled: Boolean(shadowRoot.getElementById('ttrl-audio-eq')?.checked),
        eq_bands: [0, 1, 2, 3, 4].map((i) => parseFloat(shadowRoot.getElementById(`ttrl-eq-${i}`)?.value) || 0),
        output_device_id: shadowRoot.getElementById('ttrl-audio-sink')?.value || '',
        audio_reactive: Boolean(shadowRoot.getElementById('ttrl-audio-reactive')?.checked),
      };
      window.__TTRL_PRO__?.applyAudioConfig(state.audio);
      postIpc({ cmd: 'update_audio', audio: state.audio });
    };
    on('ttrl-audio-norm', 'change', pushAudio);
    on('ttrl-audio-eq', 'change', pushAudio);
    on('ttrl-audio-reactive', 'change', pushAudio);
    for (let i = 0; i < 5; i++) on(`ttrl-eq-${i}`, 'change', pushAudio);
    on('ttrl-audio-sink', 'change', pushAudio);

    on('ttrl-btn-mpv', 'click', () => {
      const m = window.__TTRL_PRO__?.extractActiveVideoMeta();
      if (m?.url) postIpc({ cmd: 'open_in_mpv', url: m.url });
    });
    const reqDl = (mode, copyClip = false) => {
      const m = window.__TTRL_PRO__?.extractActiveVideoMeta();
      if (!m?.url) return showToast('Nenhum vídeo ativo');
      const ps = window.__TTRL_PRO__?.state;
      postIpc({
        cmd: 'download_media',
        url: m.url,
        mode,
        a_sec: ps?.loopA ?? null,
        b_sec: ps?.loopB ?? null,
        copy_to_clipboard: copyClip,
      });
    };
    on('ttrl-btn-dl-vid', 'click', () => reqDl('video', false));
    on('ttrl-btn-dl-wav', 'click', () => reqDl('audio_wav', false));
    on('ttrl-btn-dl-mp3', 'click', () => reqDl('audio_mp3', false));
    on('ttrl-btn-dl-ab', 'click', () => reqDl('clip_ab', false));
    on('ttrl-btn-dl-gif', 'click', () => reqDl('clip_gif', true));
    on('ttrl-btn-dl-webp', 'click', () => reqDl('clip_webp', true));
    on('ttrl-btn-dl-disc', 'click', () => reqDl('clip_discord', true));
    on('ttrl-btn-enqueue-q', 'click', () => {
      const m = window.__TTRL_PRO__?.extractActiveVideoMeta();
      if (!m?.url) return showToast('Nenhum vídeo ativo');
      postIpc({ cmd: 'enqueue_watch', video_id: m.videoId || '', url: m.url, author: m.author || '', description: m.description || '' });
    });
    on('ttrl-btn-obs', 'click', () => {
      const m = window.__TTRL_PRO__?.extractActiveVideoMeta();
      if (!m?.url) return showToast('Nenhum vídeo ativo');
      postIpc({ cmd: 'clip_to_obsidian', author: m.author, video_id: m.videoId || 'clip', url: m.url, description: m.description, note: '', tags: '' });
    });
    on('ttrl-btn-dl-dir', 'click', () => postIpc({ cmd: 'open_downloads_folder' }));

    // Tab 4 events (Vault v2, Collections, Queue, Watchlist, Batch DL & Pending Favorites)
    let libSearchTimer = null;
    const runSearch = () => {
      state.libraryQuery = shadowRoot.getElementById('ttrl-lib-q')?.value || '';
      state.libraryOnlyFav = Boolean(shadowRoot.getElementById('ttrl-lib-onlyfav')?.checked);
      const colRaw = shadowRoot.getElementById('ttrl-col-select')?.value || '';
      state.selectedCollectionId = colRaw ? parseInt(colRaw, 10) : null;
      postIpc({
        cmd: 'search_library',
        query: state.libraryQuery,
        only_favorites: state.libraryOnlyFav,
        collection_id: state.selectedCollectionId,
      });
    };
    on('ttrl-lib-q', 'input', () => {
      clearTimeout(libSearchTimer);
      libSearchTimer = setTimeout(runSearch, 150);
    });
    on('ttrl-lib-onlyfav', 'change', runSearch);
    on('ttrl-col-select', 'change', runSearch);
    on('ttrl-btn-create-col', 'click', () => {
      const inp = shadowRoot.getElementById('ttrl-new-col');
      const name = (inp?.value || '').trim();
      if (!name) return showToast('Digite o nome da coleção');
      postIpc({ cmd: 'create_collection', name });
      inp.value = '';
    });
    on('ttrl-btn-del-col', 'click', () => {
      if (!state.selectedCollectionId) return showToast('Selecione uma coleção para excluir');
      postIpc({ cmd: 'delete_collection', id: state.selectedCollectionId });
      state.selectedCollectionId = null;
      runSearch();
    });
    on('ttrl-btn-exp-json', 'click', () => postIpc({ cmd: 'export_library', format: 'json' }));
    on('ttrl-btn-exp-csv', 'click', () => postIpc({ cmd: 'export_library', format: 'csv' }));
    on('ttrl-btn-exp-base', 'click', () => postIpc({ cmd: 'export_library', format: 'obsidian_base' }));
    on('ttrl-btn-backup-zstd', 'click', () => postIpc({ cmd: 'backup_library_zstd' }));
    on('ttrl-btn-import-json', 'click', () => {
      const path = (shadowRoot.getElementById('ttrl-import-json-path')?.value || '').trim();
      if (!path) return showToast('Informe o caminho de user_data_tiktok.json');
      postIpc({ cmd: 'import_official_json', path });
    });
    on('ttrl-btn-wq-next', 'click', () => {
      postIpc({ cmd: 'play_next_watch_queue' });
      togglePanel(false);
    });
    on('ttrl-btn-wl-add', 'click', () => {
      const a = (shadowRoot.getElementById('ttrl-wl-author')?.value || '').trim();
      const n = (shadowRoot.getElementById('ttrl-wl-note')?.value || '').trim();
      if (!a) return showToast('Informe o @autor para a Watchlist');
      postIpc({ cmd: 'upsert_watchlist', author: a, notes: n });
      shadowRoot.getElementById('ttrl-wl-author').value = '';
      shadowRoot.getElementById('ttrl-wl-note').value = '';
    });
    on('ttrl-btn-batch-favs', 'click', () => postIpc({ cmd: 'enqueue_batch_download', source: 'favorites', mode: 'video', collection_id: null }));
    on('ttrl-btn-batch-col', 'click', () => {
      if (!state.selectedCollectionId) return showToast('Selecione uma coleção primeiro');
      postIpc({ cmd: 'enqueue_batch_download', source: 'collection', mode: 'video', collection_id: state.selectedCollectionId });
    });
    on('ttrl-btn-batch-wq', 'click', () => postIpc({ cmd: 'enqueue_batch_download', source: 'watch_queue', mode: 'video', collection_id: null }));
    on('ttrl-btn-batch-pend', 'click', () => postIpc({ cmd: 'enqueue_batch_download', source: 'pending', mode: 'video', collection_id: null }));
    on('ttrl-btn-batch-clear', 'click', () => postIpc({ cmd: 'clear_batch_finished' }));

    on('ttrl-btn-local-fav', 'click', () => {
      const m = window.__TTRL_PRO__?.extractActiveVideoMeta();
      if (!m?.videoId) return showToast('Abra/reproduza um vídeo primeiro');
      postIpc({ cmd: 'toggle_local_favorite', video_id: m.videoId, url: m.url, author: m.author, description: m.description });
    });
    const onVaultClick = (e) => {
      const nav = e.target?.closest?.('[data-nav-url]');
      if (nav) {
        postIpc({ cmd: 'navigate_url', url: nav.dataset.navUrl });
        togglePanel(false);
        return;
      }
      const mpv = e.target?.closest?.('[data-mpv-url]');
      if (mpv) return postIpc({ cmd: 'open_in_mpv', url: mpv.dataset.mpvUrl });
      const editMeta = e.target?.closest?.('[data-edit-meta]');
      if (editMeta) {
        const vid = editMeta.dataset.editMeta;
        state.editingVideoId = state.editingVideoId === vid ? null : vid;
        renderLibraryRows();
        return;
      }
      const saveMeta = e.target?.closest?.('[data-save-meta]');
      if (saveMeta) {
        const vid = saveMeta.dataset.saveMeta;
        const box = saveMeta.closest('[data-edit-box]');
        const tags = (box?.querySelector('.lib-edit-tags')?.value || '').trim();
        const notes = (box?.querySelector('.lib-edit-notes')?.value || '').trim();
        postIpc({ cmd: 'set_video_tags', video_id: vid, tags });
        postIpc({ cmd: 'set_video_notes', video_id: vid, notes });
        const row = (state.libraryRows || []).find((r) => r.video_id === vid);
        if (row) {
          row.tags = tags;
          row.notes = notes;
        }
        state.editingVideoId = null;
        renderLibraryRows();
        return;
      }
      const clipMeta = e.target?.closest?.('[data-clip-meta]');
      if (clipMeta) {
        const vid = clipMeta.dataset.clipMeta;
        const box = clipMeta.closest('[data-edit-box]');
        const tags = (box?.querySelector('.lib-edit-tags')?.value || '').trim();
        const note = (box?.querySelector('.lib-edit-notes')?.value || '').trim();
        const row = (state.libraryRows || []).find((r) => r.video_id === vid);
        if (row) {
          postIpc({
            cmd: 'clip_to_obsidian',
            author: row.author || '@_',
            video_id: row.video_id,
            url: row.url,
            description: row.description || '',
            note,
            tags,
          });
        }
        return;
      }
      const addCol = e.target?.closest?.('[data-add-col]');
      if (addCol) {
        if (!state.selectedCollectionId) return showToast('Selecione uma coleção no seletor acima primeiro');
        return postIpc({ cmd: 'add_to_collection', collection_id: state.selectedCollectionId, video_id: addCol.dataset.addCol });
      }
      const delWq = e.target?.closest?.('[data-del-wq]');
      if (delWq) return postIpc({ cmd: 'remove_watch_queue', id: parseInt(delWq.dataset.delWq, 10) });
      const wlSeen = e.target?.closest?.('[data-wl-seen]');
      if (wlSeen) {
        const meta = window.__TTRL_PRO__?.extractActiveVideoMeta?.();
        if (!meta?.videoId) return showToast('Abra ou reproduza um vídeo primeiro para marcar "visto até"');
        return postIpc({ cmd: 'mark_watchlist_seen', author: wlSeen.dataset.wlSeen, video_id: meta.videoId });
      }
      const delWl = e.target?.closest?.('[data-del-wl]');
      if (delWl) return postIpc({ cmd: 'remove_watchlist', author: delWl.dataset.delWl });
      const res = e.target?.closest?.('[data-resolve-pend]');
      if (res) return postIpc({ cmd: 'resolve_pending_favorite', id: parseInt(res.dataset.resolvePend, 10) });
    };
    on('ttrl-lib-list', 'click', onVaultClick);
    on('ttrl-watch-queue-list', 'click', onVaultClick);
    on('ttrl-watchlist-list', 'click', onVaultClick);
    on('ttrl-pending-list', 'click', onVaultClick);

    // Tab 5 events (Network, Feed Rules, Selectors Override & Plugins SDK v2)
    on('ttrl-filter-mode', 'change', (e) => postIpc({ cmd: 'set_filter_mode', mode: e.target.value }));
    on('ttrl-btn-bypass', 'click', () => postIpc({ cmd: 'toggle_diagnostic_bypass' }));
    on('ttrl-btn-netrules', 'click', () => postIpc({ cmd: 'open_net_rules_file' }));
    on('ttrl-btn-clear-eng', 'click', () => postIpc({ cmd: 'clear_engagement_log' }));
    const pushFeedRules = () => {
      state.feedRules = {
        ...state.feedRules,
        enabled: Boolean(shadowRoot.getElementById('ttrl-feed-enabled')?.checked),
        skip_sponsored: Boolean(shadowRoot.getElementById('ttrl-feed-sponsor')?.checked),
        skip_live: Boolean(shadowRoot.getElementById('ttrl-feed-live')?.checked),
      };
      window.__TTRL_PRO__?.applyFeedRules(state.feedRules);
      postIpc({ cmd: 'update_feed_rules', rules: state.feedRules });
    };
    on('ttrl-feed-enabled', 'change', pushFeedRules);
    on('ttrl-feed-sponsor', 'change', pushFeedRules);
    on('ttrl-feed-live', 'change', pushFeedRules);
    on('ttrl-btn-feedrules', 'click', () => postIpc({ cmd: 'open_feed_rules_file' }));
    on('ttrl-btn-seloverride', 'click', () => postIpc({ cmd: 'open_selectors_override_file' }));
    on('ttrl-btn-selreload', 'click', () => postIpc({ cmd: 'reload_selectors_override' }));
    on('ttrl-btn-plug-zip', 'click', () => {
      const zp = (shadowRoot.getElementById('ttrl-plug-zip-path')?.value || '').trim();
      if (!zp) return showToast('Informe o caminho do arquivo .zip do plugin');
      postIpc({ cmd: 'install_plugin_zip', zip_path: zp });
    });
    on('ttrl-btn-plugins-dir', 'click', () => postIpc({ cmd: 'open_plugins_folder' }));
    on('ttrl-plugins-list', 'change', (e) => {
      const id = e.target?.dataset?.pluginToggle;
      if (id) postIpc({ cmd: 'set_plugin_enabled', id, enabled: e.target.checked });
    });

    // Tab 6 events (Window, SMTC, Split View, Monitor Presets, Hardware Guard, Profiles)
    const pushWinOpts = () => {
      postIpc({
        cmd: 'set_window_options',
        always_on_top: Boolean(shadowRoot.getElementById('ttrl-chk-top')?.checked),
        frameless: Boolean(shadowRoot.getElementById('ttrl-chk-frameless')?.checked),
        backdrop_material: shadowRoot.getElementById('ttrl-backdrop-mat')?.value || 'none',
        opacity: (parseFloat(shadowRoot.getElementById('ttrl-win-opacity')?.value) || 100) / 100,
        minimize_to_tray_on_close: Boolean(shadowRoot.getElementById('ttrl-chk-tray-close')?.checked),
        enable_global_hotkeys: Boolean(shadowRoot.getElementById('ttrl-chk-ghk')?.checked),
        enable_smtc: Boolean(shadowRoot.getElementById('ttrl-chk-smtc')?.checked),
      });
    };
    on('ttrl-chk-top', 'change', pushWinOpts);
    on('ttrl-chk-frameless', 'change', pushWinOpts);
    on('ttrl-backdrop-mat', 'change', pushWinOpts);
    on('ttrl-win-opacity', 'input', (e) => setTxt('ttrl-win-opacity-val', `${e.target.value}%`));
    on('ttrl-win-opacity', 'change', pushWinOpts);
    on('ttrl-chk-tray-close', 'change', pushWinOpts);
    on('ttrl-chk-ghk', 'change', pushWinOpts);
    on('ttrl-chk-smtc', 'change', pushWinOpts);
    const pushSplitView = () => {
      postIpc({
        cmd: 'set_split_view',
        enabled: Boolean(shadowRoot.getElementById('ttrl-chk-split')?.checked),
        url: shadowRoot.getElementById('ttrl-split-url')?.value || 'https://www.tiktok.com/explore',
        ratio: (parseFloat(shadowRoot.getElementById('ttrl-split-ratio')?.value) || 62) / 100,
      });
    };
    on('ttrl-chk-split', 'change', pushSplitView);
    on('ttrl-split-ratio', 'input', (e) => setTxt('ttrl-split-ratio-val', `${e.target.value}%`));
    on('ttrl-split-ratio', 'change', pushSplitView);
    on('ttrl-btn-split-apply', 'click', pushSplitView);
    for (const btn of shadowRoot.querySelectorAll('[data-mon-preset]')) {
      btn.addEventListener('click', () => {
        const idx = parseInt(shadowRoot.getElementById('ttrl-mon-select')?.value || '0', 10) || 0;
        postIpc({ cmd: 'apply_monitor_preset', monitor_index: idx, preset: btn.dataset.monPreset });
      });
    }
    on('ttrl-btn-mini', 'click', () => postIpc({ cmd: 'toggle_mini_player' }));
    on('ttrl-btn-reg-proto', 'click', () => postIpc({ cmd: 'register_protocol', enable: true }));
    on('ttrl-btn-unreg-proto', 'click', () => postIpc({ cmd: 'register_protocol', enable: false }));

    const pushHwGuard = () => {
      postIpc({
        cmd: 'update_hardware_guard',
        disk_cache_mb: parseInt(shadowRoot.getElementById('ttrl-disk-cache-mb')?.value, 10) || 0,
        game_mode_auto: Boolean(shadowRoot.getElementById('ttrl-chk-gamemode')?.checked),
        perf_hud: Boolean(shadowRoot.getElementById('ttrl-chk-perfhud')?.checked),
        low_memory_when_minimized: Boolean(shadowRoot.getElementById('ttrl-chk-lowmem')?.checked),
        purge_cache_on_exit: Boolean(shadowRoot.getElementById('ttrl-chk-purge-exit')?.checked),
      });
    };
    on('ttrl-disk-cache-mb', 'change', pushHwGuard);
    on('ttrl-chk-gamemode', 'change', pushHwGuard);
    on('ttrl-chk-perfhud', 'change', pushHwGuard);
    on('ttrl-chk-lowmem', 'change', pushHwGuard);
    on('ttrl-chk-purge-exit', 'change', pushHwGuard);

    on('ttrl-btn-create-prof', 'click', () => {
      const inp = shadowRoot.getElementById('ttrl-new-profile');
      const name = (inp?.value || '').trim();
      if (!name) return showToast('Digite o nome do novo perfil');
      postIpc({ cmd: 'create_profile', name });
      inp.value = '';
    });
    on('ttrl-btn-switch-prof', 'click', () => {
      const name = shadowRoot.getElementById('ttrl-profile-select')?.value || 'default';
      postIpc({ cmd: 'switch_profile', name });
    });

    on('ttrl-theme-select', 'change', (e) => postIpc({ cmd: 'set_theme', name: e.target.value }));
    on('ttrl-btn-themes-dir', 'click', () => postIpc({ cmd: 'open_themes_folder' }));
    on('ttrl-btn-purge', 'click', () => postIpc({ cmd: 'purge_cache' }));
    on('ttrl-btn-reload', 'click', () => postIpc({ cmd: 'reload_page' }));
    on('ttrl-btn-devtools', 'click', () => postIpc({ cmd: 'open_dev_tools' }));

    window.__TTRL_PRO__?.syncFramelessTitlebar(state.frameless);
    renderHud();
    renderPanel();
    postIpc({ cmd: 'ready' });
  }

  async function populateAudioOutputs() {
    const sel = shadowRoot?.getElementById('ttrl-audio-sink');
    if (!sel || !navigator.mediaDevices?.enumerateDevices) return;
    try {
      const devices = await navigator.mediaDevices.enumerateDevices();
      const outs = devices.filter((d) => d.kind === 'audiooutput');
      sel.innerHTML =
        '<option value="">Padrão do sistema</option>' +
        outs
          .map(
            (d, i) =>
              `<option value="${escapeHtml(d.deviceId)}"${d.deviceId === state.audio.output_device_id ? ' selected' : ''}>${escapeHtml(d.label || `Saida ${i + 1}`)}</option>`
          )
          .join('');
    } catch {
      // Ignore permission blocks
    }
  }

  function togglePanel(force) {
    state.panelOpen = typeof force === 'boolean' ? force : !state.panelOpen;
    if (state.panelOpen) postIpc({ cmd: 'get_state' });
    renderPanel();
  }

  // Native Rust push callbacks
  window.__TTRL_SET_PANEL_OPEN__ = (open) => togglePanel(Boolean(open));
  window.__TTRL_SET_ACTIVE_TAB__ = (tab) => {
    if (tab) {
      state.activeTab = String(tab);
      renderPanel();
    }
  };
  window.__TTRL_APPLY_THEME__ = (name, css) => applyThemeCss(name, css);
  window.__TTRL_TOAST__ = (msg) => showToast(msg);
  window.__TTRL_ON_LIBRARY__ = (rows) => {
    state.libraryRows = Array.isArray(rows) ? rows : [];
    renderLibraryRows();
  };
  window.__TTRL_ON_STATE__ = (payload) => {
    if (!payload || typeof payload !== 'object') return;
    state.version = payload.version || state.version;
    state.safeMode = Boolean(payload.safe_mode);
    state.activeTheme = payload.active_theme || state.activeTheme;
    if (Array.isArray(payload.available_themes)) state.availableThemes = payload.available_themes;
    state.activeProfile = payload.active_profile || 'default';
    if (Array.isArray(payload.available_profiles)) state.availableProfiles = payload.available_profiles;
    if (payload.appearance) state.appearance = { ...state.appearance, ...payload.appearance };
    if (payload.audio) {
      state.audio = { ...state.audio, ...payload.audio };
      window.__TTRL_PRO__?.applyAudioConfig(state.audio);
    }
    if (payload.video_filters) {
      state.videoFilters = { ...state.videoFilters, ...payload.video_filters };
      window.__TTRL_PRO__?.applyVideoFilters(state.videoFilters);
    }
    if (payload.feed_rules) {
      state.feedRules = payload.feed_rules;
      window.__TTRL_PRO__?.applyFeedRules(state.feedRules);
    }
    if (Array.isArray(payload.custom_presets)) state.customPresets = payload.custom_presets;
    if (Array.isArray(payload.plugins)) state.plugins = payload.plugins;
    if (Array.isArray(payload.monitors)) state.monitors = payload.monitors;
    if (payload.catalog) state.catalog = payload.catalog;
    state.alwaysOnTop = Boolean(payload.always_on_top);
    state.frameless = Boolean(payload.frameless);
    state.backdropMaterial = payload.backdrop_material || 'none';
    state.windowOpacity = Number(payload.window_opacity) || 1.0;
    state.splitViewEnabled = Boolean(payload.split_view_enabled);
    state.splitViewUrl = payload.split_view_url || 'https://www.tiktok.com/explore';
    state.splitViewRatio = Number(payload.split_view_ratio) || 0.62;
    state.miniPlayer = Boolean(payload.mini_player);
    state.minimizeToTrayOnClose = Boolean(payload.minimize_to_tray_on_close);
    state.enableGlobalHotkeys = Boolean(payload.enable_global_hotkeys);
    state.enableSmtc = payload.enable_smtc !== false;
    state.enablePlayerHud = Boolean(payload.enable_player_hud);
    if (typeof payload.default_playback_rate === 'number' && Number.isFinite(payload.default_playback_rate)) {
      state.playbackRate = payload.default_playback_rate;
    }
    if (typeof payload.default_loop === 'boolean') {
      state.loopVideo = payload.default_loop;
    }
    state.autoAdvance = Boolean(payload.auto_advance);
    state.preservesPitch = payload.preserves_pitch !== false;
    state.diskCacheMb = Number(payload.disk_cache_mb) || 0;
    state.gameModeAuto = Boolean(payload.game_mode_auto);
    state.gameModeActiveProcess = payload.game_mode_active_process || null;
    state.perfHud = Boolean(payload.perf_hud);
    state.rustRamMb = Number(payload.rust_ram_mb) || 0;
    state.lowMemoryWhenMinimized = Boolean(payload.low_memory_when_minimized);
    state.purgeCacheOnExit = Boolean(payload.purge_cache_on_exit);
    if (payload.network) state.network = payload.network;
    if (payload.cache) state.cache = payload.cache;
    if (payload.library_summary) state.librarySummary = payload.library_summary;
    if (Array.isArray(payload.collections)) state.collections = payload.collections;
    if (Array.isArray(payload.watch_queue)) state.watchQueue = payload.watch_queue;
    if (Array.isArray(payload.watchlist)) state.watchlist = payload.watchlist;
    if (payload.batch_downloads) state.batchDownloads = payload.batch_downloads;
    if (Array.isArray(payload.pending_favorites)) state.pendingFavorites = payload.pending_favorites;

    if (window.__TTRL_PRO__) {
      window.__TTRL_PRO__.state.rustRamMb = state.rustRamMb;
      window.__TTRL_PRO__.state.enableSmtc = state.enableSmtc;
      window.__TTRL_PRO__.state.frameless = state.frameless;
      window.__TTRL_PRO__.state.defaultLoop = state.loopVideo;
      window.__TTRL_PRO__.state.autoAdvance = state.autoAdvance;
      window.__TTRL_PRO__.state.watchQueueCount = (state.watchQueue || []).length;
      window.__TTRL_PRO__.syncFramelessTitlebar(state.frameless);
      window.__TTRL_PRO__.syncPerfHud(state.perfHud);
    }
    renderHud();
    renderPanel();
  };

  // Clipboard mirror fallback
  if (navigator.clipboard && typeof navigator.clipboard.writeText === 'function') {
    const origWriteText = navigator.clipboard.writeText.bind(navigator.clipboard);
    navigator.clipboard.writeText = function (text) {
      return origWriteText(text).catch(() => {
        postIpc({ cmd: 'copy_clipboard', text: String(text || '') });
      });
    };
  }

  window.addEventListener(
    'keydown',
    (e) => {
      const tag = (e.target && e.target.tagName) || '';
      if (tag === 'INPUT' || tag === 'TEXTAREA' || (e.target && e.target.isContentEditable)) return;
      if (e.altKey && !e.ctrlKey && !e.shiftKey && e.code === 'KeyL') {
        e.preventDefault();
        togglePanel();
      } else if (e.altKey && !e.ctrlKey && !e.shiftKey && e.code === 'KeyP') {
        e.preventDefault();
        postIpc({ cmd: 'toggle_mini_player' });
      } else if (e.altKey && e.shiftKey && !e.ctrlKey && e.code === 'KeyB') {
        e.preventDefault();
        postIpc({ cmd: 'toggle_diagnostic_bypass' });
      } else if (e.key === 'Escape' && state.panelOpen) {
        togglePanel(false);
      }
    },
    true
  );

  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', mountUi, { once: true });
  } else {
    mountUi();
  }
})();
