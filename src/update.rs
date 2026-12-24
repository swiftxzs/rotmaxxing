//! Update checks against the project's GitHub releases, and installing a newer
//! release's MSI via native WinHTTP and a self-hosted Rust updater step
//! (no curl.exe or PowerShell).
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const LATEST: &str = "https://api.github.com/repos/swiftxzs/rotmaxxing/releases/latest";
const WEB_LATEST: &str = "https://github.com/swiftxzs/rotmaxxing/releases/latest";
const MSI: &str = "RotMaxxing-x64.msi";
const UA: &str = "RotMaxxing-updater";
/// GitHub sends release assets from these hosts only.
const ASSET_HOSTS: [&str; 2] = ["https://github.com/", "https://objects.githubusercontent.com/"];
const REPO_PREFIX: &str = "https://github.com/swiftxzs/rotmaxxing/";

pub const CURRENT: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone)]
pub struct Release {
    pub version: String,
    pub notes: String,
    pub page: String,
    msi_url: String,
    msi_size: u64,
    /// SHA-256 GitHub computed for the MSI when it was uploaded (hex), if given.
    msi_sha256: Option<String>,
}

/// Remove any leftover updater binary copied to TEMP during an earlier update.
pub fn cleanup_temp_updater() {
    let dir = std::env::temp_dir().join("RotMaxxing-update");
    let _ = std::fs::remove_file(dir.join("rotmaxxing-updater.exe"));
}

/// If launched with `--finish-update <pid> <msi> <exe>`, wait for `<pid>` to
/// exit, run `msiexec /i <msi> /passive /norestart`, relaunch `<exe>`, delete
/// `<msi>`, and return `true` so `main()` exits immediately.
pub fn maybe_run_finish_update() -> bool {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) != Some("--finish-update") || args.len() < 5 {
        return false;
    }
    let pid: u32 = args[2].parse().unwrap_or(0);
    let msi = &args[3];
    let exe = &args[4];
    if pid != 0 {
        use windows::Win32::Foundation::CloseHandle;
        use windows::Win32::System::Threading::{OpenProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE};
        unsafe {
            if let Ok(h) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) {
                let _ = WaitForSingleObject(h, 20_000);
                let _ = CloseHandle(h);
            }
        }
    }
    let status = Command::new("msiexec.exe")
        .args(["/i", msi, "/passive", "/norestart"])
        .stdin(Stdio::null())
        .status();
    // Relaunch after a successful install (0 / 3010 reboot-required) or user cancel (1602).
    let should_relaunch = match status.ok().and_then(|s| s.code()) {
        Some(0 | 3010 | 1602) | None => true,
        Some(_) => false,
    };
    if should_relaunch {
        let _ = Command::new(exe).stdin(Stdio::null()).spawn();
    }
    let _ = std::fs::remove_file(msi);
    true
}

fn is_safe_version(version: &str) -> bool {
    !version.is_empty()
        && !version.contains("..")
        && version.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
}

fn verify_msi_bytes(bytes: &[u8], expected_size: u64, expected_sha256: Option<&str>) -> Result<(), &'static str> {
    if expected_size != 0 && bytes.len() as u64 != expected_size {
        return Err("The download was incomplete");
    }
    if bytes.get(..8) != Some(&[0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1]) {
        return Err("The download isn't an installer");
    }
    let Some(expected) = expected_sha256 else {
        return Err("GitHub did not provide a checksum for this installer");
    };
    let actual: String = Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect();
    if actual != expected {
        return Err("The installer's checksum didn't match, so it was discarded");
    }
    Ok(())
}

/// "0.1.14" -> [0, 1, 14]
fn parse(v: &str) -> Vec<u64> {
    v.trim().trim_start_matches(['v', 'V']).split(['.', '-', '+']).map_while(|p| p.parse().ok()).collect()
}

pub fn is_newer(candidate: &str, current: &str) -> bool {
    let (a, b) = (parse(candidate), parse(current));
    !a.is_empty() && a > b
}

/// The latest release, if it is newer than this copy.
pub fn check() -> Result<Option<Release>, String> {
    check_against(CURRENT)
}

fn parse_msi_sha256_from_html(html: &str) -> Option<String> {
    let idx = html.find(MSI)?;
    let tail = &html[idx..];
    let end = tail
        .find("</li>")
        .unwrap_or_else(|| tail.floor_char_boundary(tail.len().min(4096)));
    let slice = &tail[..end];
    let s = slice.find("sha256:")?;
    let hex = slice.get(s + 7..s + 7 + 64)?;
    hex.bytes().all(|b| b.is_ascii_hexdigit()).then(|| hex.to_ascii_lowercase())
}

fn check_via_web(current: &str) -> Result<Option<Release>, String> {
    let body = crate::http::get_bytes(WEB_LATEST, UA, &[("Accept", "application/json")], 128 * 1024)?;
    let v: Value = serde_json::from_slice(&body).map_err(|_| "GitHub sent something unexpected".to_string())?;
    let tag = v["tag_name"].as_str().ok_or("No release found")?;
    if !is_newer(tag, current) {
        return Ok(None);
    }
    let version = tag.trim_start_matches(['v', 'V']);
    if !is_safe_version(version) {
        return Err("Release version contains unexpected characters".into());
    }
    let assets_url = format!("{REPO_PREFIX}releases/expanded_assets/{tag}");
    let html_bytes = crate::http::get_bytes(&assets_url, UA, &[], 512 * 1024)?;
    let html = String::from_utf8_lossy(&html_bytes);
    let sha = parse_msi_sha256_from_html(&html).ok_or("The new release has no verified installer yet")?;
    Ok(Some(Release {
        version: version.to_string(),
        notes: format!("RotMaxxing {version} is ready to install."),
        page: format!("{REPO_PREFIX}releases/tag/{tag}"),
        msi_url: format!("{REPO_PREFIX}releases/download/{tag}/{MSI}"),
        msi_size: 0,
        msi_sha256: Some(sha),
    }))
}

fn check_against(current: &str) -> Result<Option<Release>, String> {
    let body = match crate::http::get_bytes(LATEST, UA, &[("Accept", "application/vnd.github+json")], 512 * 1024) {
        Ok(b) => b,
        Err(_) => return check_via_web(current),
    };
    let v: Value = serde_json::from_slice(&body).map_err(|_| "GitHub sent something unexpected".to_string())?;
    let tag = v["tag_name"].as_str().ok_or("No release found")?;
    if v["draft"].as_bool() == Some(true) || v["prerelease"].as_bool() == Some(true) || !is_newer(tag, current) {
        return Ok(None);
    }
    let asset = v["assets"]
        .as_array()
        .and_then(|a| a.iter().find(|x| x["name"] == MSI))
        .ok_or("The new release has no installer yet")?;
    let msi_url = asset["browser_download_url"].as_str().unwrap_or_default().to_string();
    if !ASSET_HOSTS.iter().any(|h| msi_url.starts_with(h)) {
        return Err("The installer link isn't on GitHub".into());
    }
    let version = tag.trim_start_matches(['v', 'V']);
    if !is_safe_version(version) {
        return Err("Release version contains unexpected characters".into());
    }
    let page = v["html_url"]
        .as_str()
        .filter(|u| u.starts_with(REPO_PREFIX))
        .unwrap_or("https://github.com/swiftxzs/rotmaxxing/releases/latest")
        .to_string();
    Ok(Some(Release {
        version: version.to_string(),
        notes: v["body"].as_str().unwrap_or_default().chars().take(2000).collect(),
        page,
        msi_url,
        msi_size: asset["size"].as_u64().unwrap_or(0),
        msi_sha256: asset["digest"].as_str().and_then(|d| d.strip_prefix("sha256:")).map(|d| d.to_ascii_lowercase()),
    }))
}

/// This copy was installed by the MSI (rather than run as the standalone exe),
/// so installing the new MSI replaces it.
pub fn installed_copy() -> bool {
    let (Ok(exe), Ok(local)) = (std::env::current_exe(), std::env::var("LOCALAPPDATA")) else { return false };
    let want = PathBuf::from(local).join("Programs").join("RotMaxxing").join("RotMaxxing.exe");
    exe.to_string_lossy().eq_ignore_ascii_case(&want.to_string_lossy())
}

/// Downloads the release's MSI and checks it is the file GitHub has on record.
/// Returns the path of the verified installer.
pub fn download(rel: &Release) -> Result<PathBuf, String> {
    let dir = std::env::temp_dir().join("RotMaxxing-update");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let dest = dir.join(format!("RotMaxxing-{}-x64.msi", rel.version));
    let part = dest.with_extension("part");
    let _ = std::fs::remove_file(&part);
    crate::http::download_file(&rel.msi_url, &part, UA, &[], None, |_, _| {}).inspect_err(|_| {
        let _ = std::fs::remove_file(&part);
    })?;
    let bytes = std::fs::read(&part).map_err(|e| e.to_string())?;
    let bad = |msg: &str| {
        let _ = std::fs::remove_file(&part);
        Err(msg.to_string())
    };
    if let Err(msg) = verify_msi_bytes(&bytes, rel.msi_size, rel.msi_sha256.as_deref()) {
        return bad(msg);
    }
    let _ = std::fs::remove_file(&dest);
    std::fs::rename(&part, &dest).map_err(|e| e.to_string())?;
    Ok(dest)
}

/// Copies the current exe to a temporary helper and spawns it with
/// `--finish-update` so it can wait for this process to exit, run `msiexec`,
/// and relaunch the updated app — completely in Rust without PowerShell.
pub fn install_after_exit(msi: &PathBuf) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let pid = std::process::id();
    let dir = std::env::temp_dir().join("RotMaxxing-update");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let helper = dir.join("rotmaxxing-updater.exe");
    let _ = std::fs::remove_file(&helper);
    std::fs::copy(&exe, &helper).map_err(|e| format!("Couldn't prepare updater: {e}"))?;
    Command::new(&helper)
        .arg("--finish-update")
        .arg(pid.to_string())
        .arg(msi)
        .arg(&exe)
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("Couldn't start the installer: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Talks to GitHub: `cargo test -- --ignored live`.
    #[test]
    #[ignore]
    fn live_check_and_download() {
        assert!(check().unwrap().is_none() || is_newer(&check().unwrap().unwrap().version, CURRENT));
        let rel = check_against("0.0.1").unwrap().expect("a release");
        println!("latest {} size {} sha256 {:?}", rel.version, rel.msi_size, rel.msi_sha256);
        assert!(rel.msi_sha256.is_some(), "GitHub gave no digest");
        let msi = download(&rel).unwrap();
        println!("verified {}", msi.display());
        let _ = std::fs::remove_file(msi);
        let mut bad = rel.clone();
        bad.msi_sha256 = Some("00".repeat(32));
        assert!(download(&bad).unwrap_err().contains("checksum"));
    }
    #[test]
    fn versions() {
        assert!(is_newer("v0.1.15", "0.1.14"));
        assert!(is_newer("0.2.0", "0.1.99"));
        assert!(is_newer("v0.1.10", "0.1.9"));
        assert!(!is_newer("v0.1.14", "0.1.14"));
        assert!(!is_newer("v0.1.13", "0.1.14"));
        assert!(!is_newer("garbage", "0.1.14"));
    }

    #[test]
    fn rejects_unsafe_versions() {
        assert!(is_safe_version("0.4.1"));
        assert!(is_safe_version("0.4.1-beta1"));
        assert!(!is_safe_version(""));
        assert!(!is_safe_version("../0.4.1"));
        assert!(!is_safe_version("0.4..1"));
        assert!(!is_safe_version("0.4.1\\evil"));
        assert!(!is_safe_version("0.4.1;calc"));
    }

    #[test]
    fn verify_msi_fails_closed_on_missing_or_bad_checksum() {
        let mut valid_ole = vec![0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1, 1, 2, 3, 4];
        let digest: String = Sha256::digest(&valid_ole).iter().map(|b| format!("{b:02x}")).collect();
        assert!(verify_msi_bytes(&valid_ole, valid_ole.len() as u64, Some(&digest)).is_ok());
        // Missing checksum must fail closed
        assert!(verify_msi_bytes(&valid_ole, valid_ole.len() as u64, None).is_err());
        // Mismatched checksum must fail
        assert!(verify_msi_bytes(&valid_ole, valid_ole.len() as u64, Some(&"00".repeat(32))).is_err());
        // Size mismatch must fail
        assert!(verify_msi_bytes(&valid_ole, 999, Some(&digest)).is_err());
        // Invalid magic header must fail
        valid_ole[0] = 0x00;
        assert!(verify_msi_bytes(&valid_ole, 0, Some(&digest)).is_err());
    }

    #[test]
    fn parse_expanded_assets_extracts_msi_sha256() {
        let fake_html = r#"<li><a href="/x/RotMaxxing-x64.msi"><span>RotMaxxing-x64.msi</span></a>
            <span>sha256:c05cc8a508830a46daea4009a6c3bb46778a6be1388a277ccc9427e2b53f96f0</span></li>"#;
        assert_eq!(
            parse_msi_sha256_from_html(fake_html).as_deref(),
            Some("c05cc8a508830a46daea4009a6c3bb46778a6be1388a277ccc9427e2b53f96f0")
        );
        assert_eq!(parse_msi_sha256_from_html("<li>no msi here</li>"), None);
        // Must not panic when byte 4096 falls inside a multi-byte UTF-8 character and </li> is absent.
        let mut multibyte = String::from("RotMaxxing-x64.msi");
        multibyte.push_str(&"é".repeat(2500));
        assert_eq!(parse_msi_sha256_from_html(&multibyte), None);
    }
}
