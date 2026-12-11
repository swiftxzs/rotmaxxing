//! Update checks against the project's GitHub releases, and installing a newer
//! release's MSI. Uses Windows' own curl.exe, like the yt-dlp download.
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const LATEST: &str = "https://api.github.com/repos/swiftxzs/rotmaxxing/releases/latest";
const MSI: &str = "RotMaxxing-x64.msi";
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

impl Release {
    pub fn to_json(&self) -> Value {
        json!({ "version": self.version, "notes": self.notes, "page": self.page, "current": CURRENT, "canInstall": installed_copy() })
    }
}

fn curl(args: &[&str]) -> Result<Vec<u8>, String> {
    let out = Command::new("curl.exe")
        .args(["-sSL", "--proto", "=https", "--proto-redir", "=https", "--fail", "--retry", "2", "--max-time", "120", "-H", "User-Agent: RotMaxxing-updater"])
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("curl is not available: {e}"))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(err.trim().trim_start_matches("curl: ").to_string());
    }
    Ok(out.stdout)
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

fn check_against(current: &str) -> Result<Option<Release>, String> {
    let body = curl(&["-H", "Accept: application/vnd.github+json", LATEST])?;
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
    if version.is_empty() || !version.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-') {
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
    let part_s = part.to_string_lossy().to_string();
    let _ = std::fs::remove_file(&part);
    curl(&["-o", &part_s, &rel.msi_url]).inspect_err(|_| {
        let _ = std::fs::remove_file(&part);
    })?;
    let bytes = std::fs::read(&part).map_err(|e| e.to_string())?;
    let bad = |msg: &str| {
        let _ = std::fs::remove_file(&part);
        Err(msg.to_string())
    };
    if rel.msi_size != 0 && bytes.len() as u64 != rel.msi_size {
        return bad("The download was incomplete");
    }
    if bytes.get(..8) != Some(&[0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1]) {
        return bad("The download isn't an installer");
    }
    let Some(expected) = &rel.msi_sha256 else {
        return bad("GitHub did not provide a checksum for this installer");
    };
    let actual: String = Sha256::digest(&bytes).iter().map(|b| format!("{b:02x}")).collect();
    if &actual != expected {
        return bad("The installer's checksum didn't match, so it was discarded");
    }
    let _ = std::fs::remove_file(&dest);
    std::fs::rename(&part, &dest).map_err(|e| e.to_string())?;
    Ok(dest)
}

/// Starts the installer once this app has closed, then opens the app again.
/// The caller exits right after.
pub fn install_after_exit(msi: &PathBuf) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let pid = std::process::id();
    // Wait for this process to end (up to ~20 s), install with a progress bar only,
    // then start the (new) app. Paths are passed via env vars to avoid shell quoting issues.
    let script = format!(
        "$p = Get-Process -Id {pid} -ErrorAction SilentlyContinue; if ($p) {{ $p.WaitForExit(20000) | Out-Null }}; \
         $msi = $env:ROTMAXXING_MSI; $exe = $env:ROTMAXXING_EXE; \
         Start-Process msiexec.exe -ArgumentList @('/i', ('\"' + $msi + '\"'), '/passive', '/norestart') -Wait; \
         Start-Process -FilePath $exe; Remove-Item -LiteralPath $msi -ErrorAction SilentlyContinue"
    );
    Command::new("powershell.exe")
        .env("ROTMAXXING_MSI", msi)
        .env("ROTMAXXING_EXE", &exe)
        .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-WindowStyle", "Hidden", "-Command", &script])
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
}
