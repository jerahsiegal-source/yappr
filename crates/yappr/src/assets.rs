//! Files baked into yappr.exe: the window's page, Skip's pictures and the icon.
use base64::Engine;

pub const APP_HTML: &str = include_str!("../../../yappr/web/app.html");
pub const APP_CSS: &str = include_str!("../../../yappr/web/app.css");
pub const APP_JS: &str = include_str!("../../../yappr/web/app.js");
pub const SKIP_SVG: &[u8] = include_bytes!("../../../yappr/assets/skip.svg");
pub const SKIP_BAR_PNG: &[u8] = include_bytes!("../../../yappr/assets/skip-bar.png");
pub const SKIP_BAR_LISTEN_PNG: &[u8] = include_bytes!("../../../yappr/assets/skip-bar-listen.png");
pub const ICON_64_PNG: &[u8] = include_bytes!("../../../yappr/assets/yappr-64.png");
pub const ICON_ICO: &[u8] = include_bytes!("../../../yappr/assets/yappr.ico");

pub fn skip_data_url() -> String {
    format!("data:image/svg+xml;base64,{}", base64::engine::general_purpose::STANDARD.encode(SKIP_SVG))
}

/// Decoded PNG as RGBA8 (width, height).
pub fn decode_png(bytes: &[u8]) -> Option<(Vec<u8>, u32, u32)> {
    let img = image::load_from_memory_with_format(bytes, image::ImageFormat::Png).ok()?.to_rgba8();
    let (w, h) = img.dimensions();
    Some((img.into_raw(), w, h))
}

pub fn window_icon_rgba() -> Option<(Vec<u8>, u32, u32)> {
    decode_png(ICON_64_PNG)
}
