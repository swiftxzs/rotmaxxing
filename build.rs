//! Embeds the app icon (assets/icon.ico, the RotMaxxing logo) and file details
//! (name, version, description) in the exe, so Explorer, the taskbar, the
//! window and download prompts show RotMaxxing properly.

fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=ui/dist/tiktok.js");
    println!("cargo:rerun-if-changed=ui/dist/instagram.js");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut res = winresource::WindowsResource::new();
    // Resource 1: the window and the picture-in-picture window load it by number.
    res.set_icon_with_id("assets/icon.ico", "1")
        .set("ProductName", "RotMaxxing")
        .set("FileDescription", "RotMaxxing - TikTok and Instagram desktop app")
        .set("CompanyName", "RotMaxxing contributors")
        .set("LegalCopyright", "MIT License")
        .set("OriginalFilename", "RotMaxxing.exe")
        .set("InternalName", "rotmaxxing");
    res.compile().expect("embed icon and version info");
}
