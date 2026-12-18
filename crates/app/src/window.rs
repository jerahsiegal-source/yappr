use anyhow::Result;
use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::{json, Value};
use std::{sync::mpsc, thread, time::Duration};
use tao::{
    dpi::LogicalSize,
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder},
    window::WindowBuilder,
};
pub fn build_html(page: &str) -> String {
    include_str!("../../../yappr/web/app.html")
        .replace("/*CSS*/", include_str!("../../../yappr/web/app.css"))
        .replace("/*JS*/", include_str!("../../../yappr/web/app.js"))
        .replace(
            "{{SKIP}}",
            &format!(
                "data:image/svg+xml;base64,{}",
                STANDARD.encode(include_bytes!("../../../yappr/assets/skip.svg"))
            ),
        )
        .replace(
            "{{PAGE}}",
            if !page.is_empty() && page.chars().all(char::is_alphabetic) {
                page
            } else {
                "today"
            },
        )
}
const BRIDGE: &str = r#"(()=>{
let n=0, pending=new Map();
function call(method,args=[]){return new Promise((resolve,reject)=>{let id=++n; pending.set(id,[resolve,reject]);window.ipc.postMessage(JSON.stringify([id,method,args]));});}
window.yapprReply=([id,ok,value])=>{let p=pending.get(id);if(!p)return;pending.delete(id);if(ok)p[0](value);else p[1](new Error(value));};
window.pywebview={api:{call,browse_folder:()=>call("browse_folder")}};
})();"#;
pub fn run(page: &str) -> Result<()> {
    let mut client = crate::pipe::Client::connect(
        &std::env::var("YAPPR_WINDOW_PIPE")?,
        &hex::decode(std::env::var("YAPPR_WINDOW_KEY")?)?,
    )?;
    std::env::remove_var("YAPPR_WINDOW_KEY");
    std::env::set_var("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS","--disable-features=ElasticOverscroll,msSmartScreenProtection,msEdgeEnhanceSecurityMode --disable-background-networking --disable-component-update --disable-domain-reliability --disable-client-side-phishing-detection --no-pings --disable-sync --metrics-recording-only --disable-breakpad --no-first-run");
    let driver = yappr_core::config::getenv("YAPPR_WINDOW_TEST_DIR").map(std::path::PathBuf::from);
    let mut next = std::time::Instant::now();
    let icon = png::Decoder::new(&include_bytes!("../../../yappr/assets/yappr-64.png")[..])
        .read_info()
        .ok()
        .and_then(|mut r| {
            let mut data = vec![0; r.output_buffer_size()];
            let info = r.next_frame(&mut data).ok()?;
            tao::window::Icon::from_rgba(data, info.width, info.height).ok()
        });
    let events = EventLoopBuilder::<Option<Value>>::with_user_event().build();
    let proxy = events.create_proxy();
    let window = WindowBuilder::new()
        .with_title("Yappr")
        .with_window_icon(icon)
        .with_inner_size(LogicalSize::new(1040, 700))
        .with_min_inner_size(LogicalSize::new(760, 540))
        .with_always_on_top(page == "welcome")
        .build(&events)?;
    if page == "welcome" {
        let p = proxy.clone();
        thread::spawn(move || {
            thread::sleep(Duration::from_millis(1500));
            let _ = p.send_event(None);
        });
    }
    let (tx, rx) = mpsc::channel::<(u64, String, Vec<Value>)>();
    thread::spawn(move || {
        for (id, m, args) in rx {
            let result = if m == "browse_folder" {
                Ok(json!(rfd::FileDialog::new().pick_folder()))
            } else {
                client.call(&m, args)
            };
            let reply = match result {
                Ok(v) => json!([id, true, v]),
                Err(e) => json!([id, false, e.to_string()]),
            };
            if proxy.send_event(Some(reply)).is_err() {
                break;
            }
        }
    });
    if let Some(root) = yappr_core::config::getenv("YAPPR_DATA_DIR") {
        std::env::set_var(
            "WEBVIEW2_USER_DATA_FOLDER",
            std::path::PathBuf::from(root).join("WebView"),
        );
    }
    let initial = std::cell::Cell::new(true);
    let web = wry::WebViewBuilder::new()
        .with_incognito(true)
        .with_devtools(false)
        .with_navigation_handler(move |url| {
            (initial.replace(false) && (url.starts_with("data:text/html") || url == "about:blank"))
                || url.starts_with("about:blank#")
        })
        .with_new_window_req_handler(|_, _| wry::NewWindowResponse::Deny)
        .with_initialization_script(BRIDGE)
        .with_html(build_html(page))
        .with_ipc_handler(move |req| {
            if let Ok(call) = serde_json::from_str(req.body()) {
                let _ = tx.send(call);
            }
        })
        .build(&window)?;
    events.run(move |event, _, flow| {
        *flow = ControlFlow::Wait;
        if let Some(path) = &driver {
            if next <= std::time::Instant::now() {
                next = std::time::Instant::now() + Duration::from_millis(200);
                test_requests(path, &web);
            }
            *flow = ControlFlow::WaitUntil(next);
        }
        match event {
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => *flow = ControlFlow::Exit,
            Event::UserEvent(Some(reply)) => {
                let _ = web.evaluate_script(&format!("window.yapprReply({reply})"));
            }
            Event::UserEvent(None) => window.set_always_on_top(false),
            _ => {}
        }
    })
}
#[test]
fn page() {
    for (arg, expected) in [
        ("notes", "notes"),
        ("Settings", "Settings"),
        ("", "today"),
        ("a2", "today"),
        ("n-o", "today"),
        ("a b", "today"),
    ] {
        assert!(build_html(arg).contains(&format!(r#"data-start="{expected}""#)));
    }
    let h = build_html("x\" onload=\"alert(1)");
    assert!(h.contains("data-start=\"today\""));
    for s in [
        "/*CSS*/",
        "/*JS*/",
        "{{SKIP}}",
        "src=\"http",
        "href=\"http",
        "@import",
    ] {
        assert!(!h.contains(s))
    }
}

/// Test-only bridge for the installed-app probes and tools/bench. Publish each complete response atomically.
fn test_requests(path: &std::path::Path, web: &wry::WebView) {
    let Ok(files) = std::fs::read_dir(path) else {
        return;
    };
    let mut inputs = files
        .flatten()
        .map(|entry| entry.path())
        .filter(|p| p.extension().is_some_and(|s| s == "js"))
        .collect::<Vec<_>>();
    inputs.sort();
    for input in inputs {
        let Ok(code) = std::fs::read_to_string(&input) else {
            continue;
        };
        let output = input.with_extension("out");
        let script=format!("(()=>{{try{{return {{ok:true,value:(0,eval)({})}}}}catch(e){{return {{ok:false,value:String(e)}}}}}})()",json!(code));
        let publish = move |value: String| {
            let tmp = output.with_extension("part");
            if std::fs::write(&tmp, value).is_ok() {
                let _ = std::fs::rename(tmp, &output);
            }
        };
        if web.evaluate_script_with_callback(&script, publish).is_ok() {
            let _ = std::fs::remove_file(input);
        }
    }
}

/// Restore an existing --window process without navigating away from its current page.
pub fn focus_process(pid: u32) -> bool {
    use windows_sys::Win32::{Foundation::*, UI::WindowsAndMessaging::*};
    unsafe extern "system" fn each(h: HWND, data: LPARAM) -> i32 {
        let (wanted, found) = &mut *(data as *mut (u32, bool));
        let mut owner = 0;
        GetWindowThreadProcessId(h, &mut owner);
        if owner == *wanted && IsWindowVisible(h) != 0 && GetWindowTextLengthW(h) > 0 {
            ShowWindow(h, SW_RESTORE);
            *found = SetForegroundWindow(h) != 0;
            return 0;
        }
        1
    }
    let mut data = (pid, false);
    unsafe {
        EnumWindows(Some(each), (&mut data as *mut (u32, bool)) as _);
    }
    data.1
}
