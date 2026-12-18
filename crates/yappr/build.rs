fn main() {
    // The exe's own icon (Explorer, taskbar, Start Menu shortcut) and version info.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("../../yappr/assets/yappr.ico");
        res.set("FileDescription", "Yappr");
        res.set("ProductName", "Yappr");
        res.set("CompanyName", "Yappr");
        res.set("LegalCopyright", "MIT License");
        if let Err(e) = res.compile() {
            println!("cargo:warning=icon resource not embedded: {e}");
        }
    }
    println!("cargo:rerun-if-changed=../../yappr/assets/yappr.ico");
}
