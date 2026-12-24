//! Embeds the app icon (assets/icon.ico, the RotMaxxing logo) and file details
//! (name, version, description) in the exe, so Explorer, the taskbar, the
//! window and download prompts show RotMaxxing properly.

use std::path::Path;

fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    println!("cargo:rerun-if-changed=build.rs");
    for src in [
        "ui/src/types.ts",
        "ui/src/helpers.ts",
        "ui/src/common.ts",
        "ui/src/tiktok.ts",
        "ui/src/instagram.ts",
    ] {
        println!("cargo:rerun-if-changed={src}");
    }
    check_ui_bundles();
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

fn check_ui_bundles() {
    let srcs = [
        "ui/src/types.ts",
        "ui/src/helpers.ts",
        "ui/src/common.ts",
        "ui/src/tiktok.ts",
        "ui/src/instagram.ts",
    ];
    let dists = ["ui/dist/tiktok.js", "ui/dist/instagram.js"];
    let newest_src = srcs
        .iter()
        .filter_map(|p| std::fs::metadata(p).ok()?.modified().ok())
        .max();
    for d in dists {
        if !Path::new(d).exists() {
            println!("cargo:warning={d} is missing — run `npm ci && npm run build` inside ui/ before building Rust");
            continue;
        }
        if let (Some(src_t), Ok(meta)) = (newest_src, std::fs::metadata(d))
            && let Ok(dist_t) = meta.modified()
            && dist_t < src_t
        {
            println!("cargo:warning={d} is older than ui/src/*.ts — run `npm run build` inside ui/");
        }
    }
}
