use crate::net_filter::{EngagementEvent, NetworkFilterState, classify_engagement_endpoint};
use crate::win32_native::to_wide_null;
use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_PNG, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
    ICoreWebView2, ICoreWebView2_2,
};
use webview2_com::{
    CapturePreviewCompletedHandler, WebResourceRequestedEventHandler,
    WebResourceResponseReceivedEventHandler, take_pwstr,
};
use windows::Win32::System::Com::{STGM_CREATE, STGM_READWRITE, STGM_SHARE_EXCLUSIVE};
use windows::Win32::UI::Shell::SHCreateStreamOnFileEx;
use windows_core::{HSTRING, Interface, PCWSTR, PWSTR};
use wry::WebViewExtWindows;

/// Manages narrow, host-scoped `WebResourceRequested` filters on `ICoreWebView2`.
/// NEVER registers global `"*"`: video chunks, TikTok APIs, images, and scripts have 0 ms IPC overhead.
pub struct NetworkFilterController {
    core_wv: ICoreWebView2,
    registered_patterns: Vec<String>,
}

impl NetworkFilterController {
    pub fn attach(webview: &wry::WebView, filter_state: NetworkFilterState) -> Result<Self, String> {
        let core_wv = webview.webview();
        let env = webview.environment();

        unsafe {
            let mut token: i64 = 0;
            let handler = WebResourceRequestedEventHandler::create(Box::new(move |_, args| {
                let Some(args) = args else {
                    return Ok(());
                };

                let req = args.Request()?;
                let uri = {
                    let mut raw = PWSTR::null();
                    req.Uri(&mut raw)?;
                    take_pwstr(raw)
                };

                let decision = filter_state.inspect_and_record(&uri);
                if decision.should_block()
                    && let Ok(resp) = env.CreateWebResourceResponse(
                        None,
                        204,
                        &HSTRING::from("No Content"),
                        &HSTRING::from(
                            "Access-Control-Allow-Origin: *\r\nCache-Control: no-store\r\n",
                        ),
                    )
                {
                    let _ = args.SetResponse(&resp);
                }

                Ok(())
            }));

            core_wv
                .add_WebResourceRequested(&handler, &mut token)
                .map_err(|e| format!("add_WebResourceRequested failed: {e}"))?;
        }

        Ok(Self {
            core_wv,
            registered_patterns: Vec::new(),
        })
    }

    pub fn registered_patterns(&self) -> &[String] {
        &self.registered_patterns
    }

    pub fn sync_patterns(&mut self, desired: Vec<String>) {
        unsafe {
            for old in self.registered_patterns.drain(..) {
                let _ = self.core_wv.RemoveWebResourceRequestedFilter(
                    &HSTRING::from(old),
                    COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
                );
            }
            for pat in desired {
                let p_low = pat.trim().to_ascii_lowercase();
                if p_low.is_empty()
                    || p_low == "*"
                    || p_low == "*://*"
                    || p_low == "*://*/*"
                    || p_low == "https://*/*"
                    || p_low == "http://*/*"
                    || p_low == "https://*.*/*"
                    || p_low == "http://*.*/*"
                {
                    continue;
                }
                if self
                    .core_wv
                    .AddWebResourceRequestedFilter(
                        &HSTRING::from(pat.as_str()),
                        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
                    )
                    .is_ok()
                {
                    self.registered_patterns.push(pat);
                }
            }
        }
    }
}

/// Passive read-only `ICoreWebView2_2::WebResourceResponseReceived` observer for Favorite / Like / Follow / Comment APIs.
pub fn attach_passive_engagement_monitor<F>(
    webview: &wry::WebView,
    filter_state: NetworkFilterState,
    on_event: F,
) -> Result<(), String>
where
    F: Fn(EngagementEvent) + 'static,
{
    let core_wv = webview.webview();
    let wv2: ICoreWebView2_2 = core_wv
        .cast()
        .map_err(|e| format!("ICoreWebView2_2 cast failed: {e}"))?;

    unsafe {
        let mut token: i64 = 0;
        let handler = WebResourceResponseReceivedEventHandler::create(Box::new(move |_, args| {
            let Some(args) = args else {
                return Ok(());
            };
            let req = args.Request()?;
            let uri = {
                let mut raw = PWSTR::null();
                req.Uri(&mut raw)?;
                take_pwstr(raw)
            };

            if classify_engagement_endpoint(&uri).is_none() {
                return Ok(());
            }

            let status = args
                .Response()
                .and_then(|resp| {
                    let mut code: i32 = 0;
                    resp.StatusCode(&mut code)?;
                    Ok(code)
                })
                .unwrap_or(0);

            if let Some(evt) = filter_state.record_engagement(&uri, status) {
                on_event(evt);
            }

            Ok(())
        }));

        wv2.add_WebResourceResponseReceived(&handler, &mut token)
            .map_err(|e| format!("add_WebResourceResponseReceived failed: {e}"))?;
    }

    Ok(())
}

/// Captures the live rendered WebView2 surface to a PNG file using `ICoreWebView2::CapturePreview`.
pub fn capture_preview_png<F>(webview: &wry::WebView, output_path: &std::path::Path, on_done: F)
where
    F: FnOnce(Result<(), String>) + 'static,
{
    let core_wv = webview.webview();
    let path_str = output_path.display().to_string();
    let path_w = to_wide_null(&path_str);
    let mode = (STGM_CREATE | STGM_READWRITE | STGM_SHARE_EXCLUSIVE).0;

    unsafe {
        let stream = match SHCreateStreamOnFileEx(PCWSTR(path_w.as_ptr()), mode, 0, true, None) {
            Ok(s) => s,
            Err(e) => {
                on_done(Err(format!("SHCreateStreamOnFileEx failed: {e}")));
                return;
            }
        };

        let mut cb = Some(on_done);
        let handler = CapturePreviewCompletedHandler::create(Box::new(move |res| {
            if let Some(done) = cb.take() {
                match res {
                    Ok(()) => done(Ok(())),
                    Err(e) => done(Err(format!("CapturePreview failed: {e}"))),
                }
            }
            Ok(())
        }));

        let _ = core_wv.CapturePreview(
            COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_PNG,
            &stream,
            &handler,
        );
    }
}
