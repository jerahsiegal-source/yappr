//! The Yappr window: Today, Notes, My words, Settings and the welcome (port of window.py).
//!
//! Runs as its own process (`yappr.exe --window <page>`), started by the app when you open it and gone when you
//! close it, so Yappr stays light while it sits in the background. The page is plain HTML/CSS/JS (yappr/web),
//! inlined into one document (no local web server, nothing loaded from the internet), shown with the Edge
//! WebView2 that comes with Windows. Every call goes back to the app over a named pipe (see pipe.rs, api.rs).

use crate::assets;
use crate::pipe::Client;
use anyhow::{Context, Result};
use parking_lot::Mutex;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tao::dpi::LogicalSize;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy};
use tao::window::{Icon, WindowBuilder};
use wry::{WebViewBuilder, WebViewBuilderExtWindows};

pub const TITLE: &str = "Yappr";

/// The window shows only Yappr's own page, so WebView2 has no reason to go online. These switch off its
/// background traffic (updater, SmartScreen, diagnostics, pings), which otherwise starts on its own.
pub const BROWSER_ARGS: &str = "--disable-features=ElasticOverscroll,msSmartScreenProtection,msEdgeEnhanceSecurityMode,msWebOOUI,msPdfOOUI \
--disable-background-networking --disable-component-update --disable-domain-reliability \
--disable-client-side-phishing-detection --no-pings --disable-sync --metrics-recording-only \
--disable-breakpad --no-first-run";

/// Exposes `window.pywebview.api.call(method, args)` and `browse_folder()` to the page, exactly the
/// interface app.js was written against, over WebView2's postMessage.
const BRIDGE_JS: &str = r#"(() => {
  let n = 0; const pending = {};
  window.__yappr_done = (id, ok, v) => { const p = pending[id]; if (!p) return; delete pending[id]; if (ok) p[0](v); else p[1](new Error(v)); };
  const send = (msg) => new Promise((res, rej) => { const id = ++n; pending[id] = [res, rej]; window.ipc.postMessage(JSON.stringify(Object.assign({id: id}, msg))); });
  window.pywebview = { api: { call: (m, a) => send({kind: "call", method: m, args: a || []}), browse_folder: () => send({kind: "browse"}) } };
  window.addEventListener("DOMContentLoaded", () => window.dispatchEvent(new Event("pywebviewready")));
})();"#;

pub fn build_html(page: &str) -> String {
    let page = if !page.is_empty() && page.chars().all(|c| c.is_ascii_alphabetic()) { page } else { "today" };
    assets::APP_HTML
        .replace("/*CSS*/", assets::APP_CSS)
        .replace("/*JS*/", assets::APP_JS)
        .replace("{{SKIP}}", &assets::skip_data_url())
        .replace("{{PAGE}}", page)
}

enum UserEvent {
    Eval(String),
    EvalForTest(String, PathBuf),
    NotOnTop,
}

fn js_string(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_else(|_| "\"\"".into())
}

pub fn run(page: &str) -> Result<()> {
    crate::platform::set_app_id();
    let address = std::env::var("YAPPR_WINDOW_PIPE").context("YAPPR_WINDOW_PIPE not set")?;
    let key = std::env::var("YAPPR_WINDOW_KEY").context("YAPPR_WINDOW_KEY not set")?;
    let client = Arc::new(Mutex::new(Client::connect(&address, &key)?));

    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();
    let welcome = page == "welcome";
    let icon = assets::window_icon_rgba().and_then(|(rgba, w, h)| Icon::from_rgba(rgba, w, h).ok());
    let window = WindowBuilder::new()
        .with_title(TITLE)
        .with_inner_size(LogicalSize::new(1040.0, 700.0))
        .with_min_inner_size(LogicalSize::new(760.0, 540.0))
        .with_window_icon(icon.clone())
        .with_always_on_top(welcome)
        .with_background_color((251, 248, 243, 255))
        .build(&event_loop)?;
    #[cfg(windows)]
    {
        use tao::platform::windows::WindowExtWindows;
        window.set_taskbar_icon(icon);
    }

    let worker_proxy = proxy.clone();
    let worker_client = client.clone();
    let (tx, rx) = crossbeam_channel::unbounded::<(u64, String, Vec<Value>)>();
    std::thread::spawn(move || {
        for (id, method, args) in rx {
            let r = worker_client.lock().call(&method, args);
            let js = match r {
                Ok(v) => format!("window.__yappr_done({id}, true, {})", v),
                Err(e) => format!("window.__yappr_done({id}, false, {})", js_string(&e.to_string())),
            };
            let _ = worker_proxy.send_event(UserEvent::Eval(js));
        }
    });

    let browse_proxy = proxy.clone();
    let hwnd = {
        use tao::platform::windows::WindowExtWindows;
        window.hwnd() as isize
    };
    let ipc = move |req: wry::http::Request<String>| {
        let Ok(msg) = serde_json::from_str::<Value>(req.body()) else { return };
        let id = msg.get("id").and_then(Value::as_u64).unwrap_or(0);
        match msg.get("kind").and_then(Value::as_str) {
            Some("call") => {
                let method = msg.get("method").and_then(Value::as_str).unwrap_or("").to_string();
                let args = msg.get("args").and_then(Value::as_array).cloned().unwrap_or_default();
                let _ = tx.send((id, method, args));
            }
            Some("browse") => {
                // Folder picker for the notes folder: a dialog of this window
                let picked = crate::platform::pick_folder(hwnd);
                let v = picked.map(|p| json!(p.to_string_lossy())).unwrap_or(Value::Null);
                let _ = browse_proxy.send_event(UserEvent::Eval(format!("window.__yappr_done({id}, true, {v})")));
            }
            _ => {}
        }
    };

    let data_dir = std::env::temp_dir().join("yappr-webview");
    let mut ctx = wry::WebContext::new(Some(data_dir));
    let webview = WebViewBuilder::new_with_web_context(&mut ctx)
        .with_initialization_script(BRIDGE_JS)
        .with_html(build_html(page))
        .with_ipc_handler(ipc)
        .with_incognito(true)
        .with_background_color((251, 248, 243, 255))
        .with_additional_browser_args(BROWSER_ARGS)
        // an app window, not a browser: no F5 or Ctrl+P, no right-click menu, but Ctrl+wheel still zooms
        .with_browser_accelerator_keys(false)
        .with_default_context_menus(false)
        .with_hotkeys_zoom(true)
        .with_navigation_handler(|url| url.starts_with("about:") || url.starts_with("data:") || url.is_empty())
        .with_new_window_req_handler(|_url, _features| wry::NewWindowResponse::Deny)
        .build(&window)?;
    no_reputation_checks(&webview);

    if welcome {
        let p = proxy.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(1500));
            let _ = p.send_event(UserEvent::NotOnTop);
        });
    }
    if let Some(dir) = crate::platform::env_nonempty("YAPPR_WINDOW_TEST_DIR") {
        start_test_driver(proxy.clone(), PathBuf::from(dir));
    }

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;
        match event {
            Event::UserEvent(UserEvent::Eval(js)) => {
                let _ = webview.evaluate_script(&js);
            }
            Event::UserEvent(UserEvent::EvalForTest(js, out)) => {
                let out2 = out.clone();
                let r = webview.evaluate_script_with_callback(&js, move |res| {
                    let value: Value = serde_json::from_str(&res).unwrap_or(Value::String(res));
                    let _ = std::fs::write(&out2, json!({"ok": true, "value": value}).to_string());
                });
                if let Err(e) = r {
                    let _ = std::fs::write(&out, json!({"ok": false, "value": e.to_string()}).to_string());
                }
            }
            Event::UserEvent(UserEvent::NotOnTop) => window.set_always_on_top(false),
            Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => *control_flow = ControlFlow::Exit,
            _ => {}
        }
    });
}

/// End-to-end tests drop <n>.js into `folder`; the result of running it lands in <n>.out.
fn start_test_driver(proxy: EventLoopProxy<UserEvent>, folder: PathBuf) {
    std::thread::spawn(move || loop {
        if let Ok(rd) = std::fs::read_dir(&folder) {
            let mut files: Vec<_> = rd.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "js")).collect();
            files.sort();
            for f in files {
                if let Ok(js) = std::fs::read_to_string(&f) {
                    let _ = std::fs::remove_file(&f);
                    let _ = proxy.send_event(UserEvent::EvalForTest(js, f.with_extension("out")));
                }
            }
        }
        std::thread::sleep(Duration::from_millis(200));
    });
}

/// Tell WebView2 not to send page addresses to SmartScreen (newer runtimes only).
fn no_reputation_checks(webview: &wry::WebView) {
    use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Settings8;
    use windows_core::Interface;
    use wry::WebViewExtWindows;
    unsafe {
        let Ok(core) = webview.controller().CoreWebView2() else { return };
        let Ok(settings) = core.Settings() else { return };
        if let Ok(s8) = settings.cast::<ICoreWebView2Settings8>() {
            let _ = s8.SetIsReputationCheckingRequired(false);
        }
    }
}
