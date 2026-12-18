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
    let events = EventLoopBuilder::<Option<Value>>::with_user_event().build();
    let proxy = events.create_proxy();
    let window = WindowBuilder::new()
        .with_title("Yappr")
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
    let web = wry::WebViewBuilder::new()
        .with_incognito(true)
        .with_devtools(false)
        .with_navigation_handler(|url| url == "about:blank")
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
