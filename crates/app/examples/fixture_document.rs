//! Check the probe's synthetic WebView document without printing window contents.
use std::time::Duration;
use windows_sys::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId;

fn main() {
    assert!(std::env::var("YAPPR_TEST_VAULT")
        .unwrap()
        .starts_with("YapprFixture-"));
    let mut args = std::env::args().skip(1);
    let hwnd: usize = args.next().unwrap().parse().unwrap();
    let pid: u32 = args.next().unwrap().parse().unwrap();
    let mut owner = 0;
    unsafe { GetWindowThreadProcessId(hwnd as _, &mut owner) };
    assert_eq!(owner, pid);
    assert_ne!(owner, 0);
    let api = yappr::uia::Automation::new().unwrap();
    let text = api
        .window_text(hwnd, Duration::from_millis(1500), 300000)
        .unwrap();
    for word in [
        "FixtureDocumentVisible",
        "FixturePasswordNeverRead",
        "FixtureToolbarNeverRead",
        "FixtureTabNeverRead",
        "FixtureMenuNeverRead",
        "FixtureFrameNeverRead",
    ] {
        println!("{word} present={}", text.contains(word));
        assert_eq!(text.contains(word), word == "FixtureDocumentVisible");
    }
    let short = api
        .window_text(hwnd, Duration::from_millis(1500), 7)
        .unwrap();
    assert_eq!(short.chars().count(), 7);
    println!("7-character budget respected");
}
