//! Embeds the app icon and file details (name, version, description) in the
//! exe, so Explorer, the taskbar and download prompts show RotMaxxing properly.
//! The icon is drawn by the same code the app uses for its window icon.

#[allow(dead_code)]
mod icon {
    include!("src/icon.rs");
}

/// A Windows .ico with uncompressed 32-bit images at the usual sizes.
fn ico(sizes: &[u32]) -> Vec<u8> {
    let images: Vec<Vec<u8>> = sizes.iter().map(|&s| dib(s)).collect();
    let mut out = Vec::new();
    out.extend_from_slice(&[0, 0, 1, 0]);
    out.extend_from_slice(&(sizes.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * sizes.len() as u32;
    for (&s, img) in sizes.iter().zip(&images) {
        let dim = if s >= 256 { 0 } else { s as u8 };
        out.extend_from_slice(&[dim, dim, 0, 0, 1, 0, 32, 0]);
        out.extend_from_slice(&(img.len() as u32).to_le_bytes());
        out.extend_from_slice(&offset.to_le_bytes());
        offset += img.len() as u32;
    }
    for img in images {
        out.extend_from_slice(&img);
    }
    out
}

/// One icon image: BITMAPINFOHEADER, BGRA rows bottom-up, then the AND mask.
fn dib(size: u32) -> Vec<u8> {
    let rgba = icon::rgba(size);
    let mask_row = ((size + 31) / 32) * 4;
    let mut out = Vec::new();
    out.extend_from_slice(&40u32.to_le_bytes());
    out.extend_from_slice(&(size as i32).to_le_bytes());
    out.extend_from_slice(&((size * 2) as i32).to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&32u16.to_le_bytes());
    out.extend_from_slice(&[0u8; 24]);
    for y in (0..size).rev() {
        for x in 0..size {
            let o = ((y * size + x) * 4) as usize;
            out.extend_from_slice(&[rgba[o + 2], rgba[o + 1], rgba[o], rgba[o + 3]]);
        }
    }
    out.extend(std::iter::repeat(0u8).take((mask_row * size) as usize));
    out
}

fn main() {
    println!("cargo:rerun-if-changed=src/icon.rs");
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let out_dir = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let ico_path = out_dir.join("rotmaxxing.ico");
    std::fs::write(&ico_path, ico(&[16, 20, 24, 32, 40, 48, 64, 128])).expect("write icon");

    let mut res = winresource::WindowsResource::new();
    res.set_icon(ico_path.to_str().unwrap())
        .set("ProductName", "RotMaxxing")
        .set("FileDescription", "RotMaxxing - TikTok and Instagram desktop app")
        .set("CompanyName", "RotMaxxing contributors")
        .set("LegalCopyright", "MIT License")
        .set("OriginalFilename", "RotMaxxing.exe")
        .set("InternalName", "rotmaxxing");
    res.compile().expect("embed icon and version info");
}
