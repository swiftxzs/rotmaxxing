//! Download queue. Videos go through yt-dlp, with the signed-in session's
//! cookies handed over in a temporary cookies.txt. Pictures (which yt-dlp
//! can't get) are saved straight from the image links the page shows via
//! native WinHTTP.
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const MAX_PARALLEL: usize = 2;
const RELEASE: &str = "https://github.com/yt-dlp/yt-dlp/releases/latest/download/";
const ASSET: &str = "yt-dlp.exe";

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Item {
    pub id: String,
    pub url: String,
    pub platform: Option<String>,
    pub title: String,
    pub status: String, // queued | running | done | error
    pub percent: f64,
    pub speed: String,
    pub eta: String,
    pub files: Vec<String>,
    pub error: String,
    pub added: u64,
    /// Picture links for a picture download; empty for a yt-dlp download.
    #[serde(default)]
    pub media: Vec<String>,
    /// File name stem for pictures, e.g. "nasa - DgqSvVqn29N".
    #[serde(default)]
    pub name: String,
    /// Extract audio only (MP3) via yt-dlp.
    #[serde(default)]
    pub audio_only: bool,
    /// Quality preset ("best", "1080p", "720p", "mp3").
    #[serde(default)]
    pub quality: crate::store::DownloadQuality,
    #[serde(skip)]
    cookies: Option<String>,
}

struct Inner {
    items: Vec<Item>,
    procs: HashMap<String, Child>,
    cancels: HashMap<String, Arc<AtomicBool>>,
    running: usize,
}

#[derive(Clone)]
pub struct Downloads {
    inner: Arc<Mutex<Inner>>,
    notify: Arc<dyn Fn() + Send + Sync>,
    pub bin_dir: PathBuf,
}

pub struct Ytdlp {
    pub path: String,
    pub version: String,
}

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

fn new_id() -> String {
    let mut h = Sha256::new();
    h.update(now_ms().to_le_bytes());
    h.update(std::process::id().to_le_bytes());
    h.update((&h as *const _ as usize).to_le_bytes());
    static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    h.update(N.fetch_add(1, std::sync::atomic::Ordering::Relaxed).to_le_bytes());
    h.finalize()[..8].iter().map(|b| format!("{b:02x}")).collect()
}

impl Downloads {
    /// Remove any leftover temporary cookie files (called on startup and shutdown).
    pub fn sweep_temp_cookies(&self) {
        if let Some(tmp_dir) = self.bin_dir.parent().map(|p| p.join("tmp"))
            && let Ok(entries) = std::fs::read_dir(&tmp_dir)
        {
            for entry in entries.flatten() {
                if entry.file_name().to_string_lossy().starts_with("cookies-") {
                    wipe_and_remove(&entry.path());
                }
            }
        }
    }

    pub fn new(saved: Vec<Item>, bin_dir: PathBuf, notify: Arc<dyn Fn() + Send + Sync>) -> Self {
        let mut items = saved;
        for it in items.iter_mut().filter(|i| i.status == "running" || i.status == "queued") {
            it.status = "error".into();
            it.error = "Interrupted when RotMaxxing closed".into();
        }
        let dl = Self { inner: Arc::new(Mutex::new(Inner { items, procs: HashMap::new(), cancels: HashMap::new(), running: 0 })), notify, bin_dir };
        dl.sweep_temp_cookies();
        dl
    }

    pub fn items(&self) -> Vec<Item> {
        self.inner.lock().unwrap().items.clone()
    }

    pub fn add(
        &self,
        url: String,
        platform: Option<String>,
        cookies: Option<String>,
        dir: PathBuf,
        ytdlp_custom: String,
        quality: crate::store::DownloadQuality,
    ) {
        {
            let mut g = self.inner.lock().unwrap();
            g.items.insert(0, Item {
                id: new_id(),
                url,
                platform,
                status: "queued".into(),
                added: now_ms(),
                audio_only: quality.is_audio_only(),
                quality,
                cookies,
                ..Default::default()
            });
            g.items.truncate(200);
        }
        (self.notify)();
        self.pump(dir, ytdlp_custom);
    }

    /// Queues pictures taken from a post: saved as "<name> (1).jpg", "<name> (2).jpg"...
    pub fn add_pictures(&self, page_url: String, platform: Option<String>, name: String, media: Vec<String>, dir: PathBuf, ytdlp_custom: String) {
        {
            let mut g = self.inner.lock().unwrap();
            g.items.insert(0, Item {
                id: new_id(),
                title: format!("{} ({} picture{})", name, media.len(), if media.len() == 1 { "" } else { "s" }),
                url: page_url,
                platform,
                status: "queued".into(),
                added: now_ms(),
                media,
                name,
                ..Default::default()
            });
            g.items.truncate(200);
        }
        (self.notify)();
        self.pump(dir, ytdlp_custom);
    }

    pub fn retry(&self, id: &str, cookies: Option<String>, dir: PathBuf, ytdlp_custom: String) {
        {
            let mut g = self.inner.lock().unwrap();
            let Some(it) = g.items.iter_mut().find(|i| i.id == id && i.status == "error") else { return };
            it.status = "queued".into();
            it.percent = 0.0;
            it.error.clear();
            it.files.clear();
            it.cookies = cookies;
        }
        (self.notify)();
        self.pump(dir, ytdlp_custom);
    }

    pub fn platform_of(&self, id: &str) -> Option<String> {
        self.inner.lock().unwrap().items.iter().find(|i| i.id == id).and_then(|i| i.platform.clone())
    }

    pub fn first_file(&self, id: &str) -> Option<String> {
        self.inner.lock().unwrap().items.iter().find(|i| i.id == id).and_then(|i| i.files.first().cloned())
    }

    pub fn cancel(&self, id: &str) {
        let mut g = self.inner.lock().unwrap();
        if let Some(it) = g.items.iter_mut().find(|i| i.id == id && (i.status == "queued" || i.status == "running")) {
            it.status = "error".into();
            it.error = "Cancelled".into();
        }
        if let Some(child) = g.procs.get_mut(id) {
            let _ = child.kill();
        }
        if let Some(flag) = g.cancels.get(id) {
            flag.store(true, Ordering::Relaxed);
        }
        drop(g);
        (self.notify)();
    }

    pub fn clear_finished(&self) {
        self.inner.lock().unwrap().items.retain(|i| i.status == "queued" || i.status == "running");
        (self.notify)();
    }

    fn pump(&self, dir: PathBuf, ytdlp_custom: String) {
        loop {
            let job = {
                let mut g = self.inner.lock().unwrap();
                if g.running >= MAX_PARALLEL {
                    return;
                }
                let Some(it) = g.items.iter_mut().rev().find(|i| i.status == "queued") else { return };
                it.status = "running".into();
                let effective_q = if it.audio_only { crate::store::DownloadQuality::Mp3 } else { it.quality };
                let job = (it.id.clone(), it.url.clone(), it.cookies.take(), it.media.clone(), it.name.clone(), effective_q);
                g.running += 1;
                job
            };
            (self.notify)();
            let me = self.clone();
            let (dir, custom) = (dir.clone(), ytdlp_custom.clone());
            std::thread::spawn(move || {
                let result = if job.3.is_empty() {
                    let had_cookies = job.2.is_some();
                    match me.run(&job.0, &job.1, job.2, &dir, &custom, job.5) {
                        // The sites sometimes refuse yt-dlp's requests when they carry
                        // the app's cookies (Instagram 401, TikTok 403) while serving
                        // the same public post without them.
                        Err(e) if had_cookies && !me.is_cancelled(&job.0) && (e.contains("HTTP Error 401") || e.contains("HTTP Error 403")) => {
                            me.update(&job.0, |it| it.percent = 0.0);
                            me.run(&job.0, &job.1, None, &dir, &custom, job.5)
                                .map_err(|e2| if e2.contains("HTTP Error 40") || e2.to_ascii_lowercase().contains("login") { format!("{e2} (the site refused this download, signed in or not)") } else { e2 })
                        }
                        r => r,
                    }
                } else {
                    me.run_pictures(&job.0, &job.1, &job.3, &job.4, &dir)
                };
                {
                    let mut g = me.inner.lock().unwrap();
                    g.running -= 1;
                    g.procs.remove(&job.0);
                    g.cancels.remove(&job.0);
                    if let Some(it) = g.items.iter_mut().find(|i| i.id == job.0)
                        && it.status == "running"
                    {
                        match result {
                            Ok(()) => {
                                it.status = "done".into();
                                it.percent = 100.0;
                                // Signed CDN URLs expire and bloat downloads.json / IPC.
                                it.media.clear();
                            }
                            Err(e) => {
                                it.status = "error".into();
                                it.error = e;
                            }
                        }
                    }
                }
                (me.notify)();
                me.pump(dir, custom);
            });
        }
    }

    fn is_cancelled(&self, id: &str) -> bool {
        self.inner
            .lock()
            .unwrap()
            .items
            .iter()
            .find(|it| it.id == id)
            .is_none_or(|it| it.status != "running")
    }

    fn update(&self, id: &str, f: impl FnOnce(&mut Item)) {
        if let Some(it) = self.inner.lock().unwrap().items.iter_mut().find(|i| i.id == id) {
            f(it);
        }
        (self.notify)();
    }

    fn run_pictures(&self, id: &str, page_url: &str, media: &[String], name: &str, dir: &Path) -> Result<(), String> {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        let stem = safe_name(name);
        let referer = if crate::platforms::is_web(page_url) {
            Some(page_url.split('/').take(3).collect::<Vec<_>>().join("/") + "/")
        } else {
            None
        };
        let cancel = Arc::new(AtomicBool::new(false));
        self.inner.lock().unwrap().cancels.insert(id.to_string(), cancel.clone());
        let mut saved = 0;
        let mut last_err = String::new();
        for (i, url) in media.iter().enumerate() {
            if cancel.load(Ordering::Relaxed) || self.is_cancelled(id) {
                return Err("Cancelled".into());
            }
            if !url.starts_with("https://") {
                continue;
            }
            let file = if media.len() == 1 { format!("{stem}.{}", ext_of(url)) } else { format!("{stem} ({}).{}", i + 1, ext_of(url)) };
            let dest = unique_path(&dir.join(file));
            let hdrs: Vec<(&str, &str)> = referer.as_deref().map(|r| vec![("Referer", r)]).unwrap_or_default();
            let res = crate::http::download_file(
                url,
                &dest,
                "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36",
                &hdrs,
                Some(&cancel),
                |_, _| {},
            );
            if cancel.load(Ordering::Relaxed) || self.is_cancelled(id) {
                let _ = std::fs::remove_file(&dest);
                return Err("Cancelled".into());
            }
            match res {
                Ok(_) => {
                    saved += 1;
                    let f = dest.to_string_lossy().to_string();
                    let pct = (i + 1) as f64 * 100.0 / media.len() as f64;
                    self.update(id, |it| {
                        it.files.push(f);
                        it.percent = pct;
                    });
                }
                Err(e) => {
                    let _ = std::fs::remove_file(&dest);
                    last_err = e;
                }
            }
        }
        match saved {
            0 => Err(if last_err.is_empty() { "No pictures could be saved".into() } else { last_err }),
            n if n < media.len() => Err(format!("Saved {n} of {} pictures: {last_err}", media.len())),
            _ => Ok(()),
        }
    }

    /// yt-dlp as set up, or fetched now the first time a video is downloaded.
    fn ytdlp_or_fetch(&self, id: &str, custom: &str) -> Result<Ytdlp, String> {
        static FETCHING: Mutex<()> = Mutex::new(());
        if let Some(b) = self.find_ytdlp(custom) {
            return Ok(b);
        }
        let _one_at_a_time = FETCHING.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(b) = self.find_ytdlp(custom) {
            return Ok(b);
        }
        self.update(id, |it| it.title = "Setting up yt-dlp (first download only)…".into());
        let b = self.fetch_ytdlp().map_err(|e| format!("Couldn't set up yt-dlp: {e}"))?;
        self.update(id, |it| it.title.clear());
        Ok(b)
    }

    fn run(
        &self,
        id: &str,
        url: &str,
        cookies: Option<String>,
        dir: &Path,
        custom: &str,
        quality: crate::store::DownloadQuality,
    ) -> Result<(), String> {
        let audio_only = quality.is_audio_only();
        if self.is_cancelled(id) {
            return Err("Cancelled".into());
        }
        let bin = self.ytdlp_or_fetch(id, custom)?;
        if self.is_cancelled(id) {
            return Err("Cancelled".into());
        }
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        let cookie_file = match cookies {
            Some(text) => {
                let tmp_dir = self.bin_dir.parent().map(|p| p.join("tmp")).unwrap_or_else(std::env::temp_dir);
                let _ = std::fs::create_dir_all(&tmp_dir);
                let p = tmp_dir.join(format!("cookies-{}.txt", new_id()));
                std::fs::write(&p, text).map_err(|e| e.to_string())?;
                Some(p)
            }
            None => None,
        };
        let _cleanup = TempFile(cookie_file.clone());

        let mut cmd = Command::new(&bin.path);
        cmd.args([
            "--newline", "--progress", "--no-colors",
            "--progress-template", "download:RDPROG|%(progress._percent_str)s|%(progress._speed_str)s|%(progress._eta_str)s",
            "--print", "before_dl:RDTITLE|%(title)s",
            "--print", "after_move:RDFILE|%(filepath)s",
            "--encoding", "utf-8",
            "-o", "%(uploader,channel,uploader_id|unknown)s - %(title).80B [%(id)s].%(ext)s",
        ]);
        cmd.arg("-P").arg(dir);
        if self.bin_dir.join("ffmpeg.exe").exists() {
            cmd.arg("--ffmpeg-location").arg(&self.bin_dir);
        }
        if audio_only {
            cmd.args(["-x", "--audio-format", "mp3"]);
        } else if let Some(max_h) = quality.max_height() {
            cmd.args(["-S", &format!("res:{max_h}")]);
        }
        if let Some(c) = &cookie_file {
            cmd.arg("--cookies").arg(c);
        }
        cmd.arg("--").arg(url);
        cmd.stdout(Stdio::piped()).stderr(Stdio::piped()).stdin(Stdio::null());
        cmd.creation_flags(CREATE_NO_WINDOW);
        let mut child = cmd.spawn().map_err(|e| format!("Couldn't start yt-dlp: {e}"))?;
        let stdout = child.stdout.take().unwrap();
        let mut stderr = child.stderr.take().unwrap();
        {
            let mut g = self.inner.lock().unwrap();
            let still_running = g.items.iter().any(|it| it.id == id && it.status == "running");
            if !still_running {
                let _ = child.kill();
                drop(g);
                let _ = child.wait();
                return Err("Cancelled".into());
            }
            g.procs.insert(id.to_string(), child);
        }

        let err_thread = std::thread::spawn(move || {
            let mut s = String::new();
            let _ = stderr.read_to_string(&mut s);
            s.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("").trim().to_string()
        });
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            let line = line.trim();
            if let Some(rest) = line.strip_prefix("RDPROG|") {
                let mut parts = rest.split('|');
                let pct = parts.next().unwrap_or("").trim().trim_end_matches('%').parse().unwrap_or(0.0);
                let speed = parts.next().unwrap_or("").trim().to_string();
                let eta = parts.next().unwrap_or("").trim().to_string();
                self.update(id, |it| {
                    it.percent = pct;
                    it.speed = speed;
                    it.eta = eta;
                });
            } else if let Some(t) = line.strip_prefix("RDTITLE|") {
                let t = t.to_string();
                self.update(id, |it| it.title = t);
            } else if let Some(f) = line.strip_prefix("RDFILE|") {
                let f = f.to_string();
                self.update(id, |it| it.files.push(f));
            }
        }
        let err = err_thread.join().unwrap_or_default();
        // Drop the mutex before blocking on Child::wait() so the UI thread never freezes.
        let child = self.inner.lock().unwrap().procs.remove(id);
        let status = child.map(|mut c| c.wait());
        match status {
            Some(Ok(s)) if s.success() => Ok(()),
            Some(Ok(s)) => {
                let mut msg = if err.is_empty() {
                    format!("yt-dlp exited with code {}", s.code().unwrap_or(-1))
                } else {
                    err.trim_start_matches("ERROR:").trim().to_string()
                };
                if audio_only && (msg.to_ascii_lowercase().contains("ffmpeg") || msg.to_ascii_lowercase().contains("ffprobe")) {
                    msg.push_str(" (install ffmpeg on PATH for MP3 conversion)");
                }
                Err(msg)
            }
            _ => Err("yt-dlp stopped unexpectedly".into()),
        }
    }

    pub fn bundled_path(&self) -> PathBuf {
        self.bin_dir.join(ASSET)
    }

    pub fn find_ytdlp(&self, custom: &str) -> Option<Ytdlp> {
        let bundled = self.bundled_path().to_string_lossy().to_string();
        for c in [custom, bundled.as_str(), "yt-dlp"] {
            if c.is_empty() {
                continue;
            }
            let out = Command::new(c).arg("--version").creation_flags(CREATE_NO_WINDOW).stdin(Stdio::null()).output();
            if let Ok(o) = out
                && o.status.success()
            {
                return Some(Ytdlp { path: c.to_string(), version: String::from_utf8_lossy(&o.stdout).trim().to_string() });
            }
        }
        None
    }

    pub fn find_ffmpeg(&self) -> Option<String> {
        let bundled = self.bin_dir.join("ffmpeg.exe").to_string_lossy().to_string();
        for c in [bundled.as_str(), "ffmpeg"] {
            let out = Command::new(c).arg("-version").creation_flags(CREATE_NO_WINDOW).stdin(Stdio::null()).output();
            if let Ok(o) = out
                && o.status.success()
            {
                return Some(c.to_string());
            }
        }
        None
    }

    /// Fetches yt-dlp.exe from its GitHub release via native WinHTTP and
    /// keeps it only if its SHA-256 matches the published checksum.
    pub fn fetch_ytdlp(&self) -> Result<Ytdlp, String> {
        self.fetch_ytdlp_with_progress(|_| {})
    }

    pub fn fetch_ytdlp_with_progress(&self, mut on_progress: impl FnMut(f32)) -> Result<Ytdlp, String> {
        let sums_bytes = crate::http::get_bytes(&format!("{RELEASE}SHA2-256SUMS"), "RotMaxxing", &[], 256 * 1024)?;
        let sums = String::from_utf8_lossy(&sums_bytes);
        let expected = sums
            .lines()
            .find(|l| l.split_whitespace().nth(1).map(|n| n.trim_start_matches('*')) == Some(ASSET))
            .and_then(|l| l.split_whitespace().next())
            .ok_or("No checksum published for yt-dlp.exe")?
            .to_ascii_lowercase();

        std::fs::create_dir_all(&self.bin_dir).map_err(|e| e.to_string())?;
        let dest = self.bundled_path();
        let part = dest.with_extension("part");
        let _ = std::fs::remove_file(&part);
        crate::http::download_file(&format!("{RELEASE}{ASSET}"), &part, "RotMaxxing", &[], None, |done, total| {
            if let Some(t) = total.filter(|&t| t > 0) {
                on_progress((done as f32 / t as f32).clamp(0.0, 1.0));
            }
        })
        .inspect_err(|_| {
            let _ = std::fs::remove_file(&part);
        })?;
        let bytes = std::fs::read(&part).map_err(|e| e.to_string())?;
        let actual: String = Sha256::digest(&bytes).iter().map(|b| format!("{b:02x}")).collect();
        if actual != expected {
            let _ = std::fs::remove_file(&part);
            return Err("Checksum mismatch: the downloaded yt-dlp was discarded".into());
        }
        let _ = std::fs::remove_file(&dest);
        std::fs::rename(&part, &dest).map_err(|e| e.to_string())?;
        self.find_ytdlp("").ok_or_else(|| "yt-dlp was saved but doesn't run".into())
    }
}

/// A file name Windows accepts, from an author and post id.
fn safe_name(s: &str) -> String {
    let cleaned: String = s
        .chars()
        .map(|c| if c.is_control() || r#"<>:"/\|?*"#.contains(c) { '_' } else { c })
        .collect();
    let cleaned = cleaned.trim().trim_end_matches('.').to_string();
    let cleaned: String = cleaned.chars().take(100).collect();
    if cleaned.is_empty() { "picture".into() } else { cleaned }
}

/// The image type from a link's path, e.g. ".../photo.jpeg?sig=..." -> "jpeg".
fn ext_of(url: &str) -> &'static str {
    let path = url.split(['?', '#']).next().unwrap_or("").to_ascii_lowercase();
    for e in ["mp4", "webm", "jpeg", "jpg", "png", "webp", "heic", "avif", "gif"] {
        if path.ends_with(&format!(".{e}")) {
            return e;
        }
    }
    "jpg"
}

/// `path`, or "name (2).ext" and so on if that file already exists.
fn unique_path(path: &Path) -> PathBuf {
    if !path.exists() {
        return path.to_path_buf();
    }
    let stem = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let ext = path.extension().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    (2..).map(|n| path.with_file_name(format!("{stem} [{n}].{ext}"))).find(|p| !p.exists()).unwrap()
}

fn wipe_and_remove(path: &Path) {
    if let Ok(meta) = std::fs::metadata(path) {
        let len = (meta.len() as usize).min(2 * 1024 * 1024);
        if len > 0 {
            let _ = std::fs::write(path, vec![0u8; len]);
        }
    }
    let _ = std::fs::remove_file(path);
}

struct TempFile(Option<PathBuf>);
impl Drop for TempFile {
    fn drop(&mut self) {
        if let Some(p) = &self.0 {
            wipe_and_remove(p);
        }
    }
}

pub struct CookieEntry {
    pub domain: String,
    pub path: String,
    pub secure: bool,
    pub expires: i64,
    pub name: String,
    pub value: String,
}

/// Netscape cookies.txt for yt-dlp.
pub fn cookies_txt(cookies: &[CookieEntry]) -> Option<String> {
    if cookies.is_empty() {
        return None;
    }
    let mut out = String::from("# Netscape HTTP Cookie File\n");
    for c in cookies {
        if c.domain.is_empty() {
            continue;
        }
        let sub = c.domain.starts_with('.');
        out.push_str(&format!(
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
            c.domain,
            if sub { "TRUE" } else { "FALSE" },
            if c.path.is_empty() { "/" } else { c.path.as_str() },
            if c.secure { "TRUE" } else { "FALSE" },
            c.expires.max(0),
            c.name,
            c.value
        ));
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn picture_names() {
        assert_eq!(ext_of("https://p16.tiktokcdn.com/a/b~tplv-photomode-image.jpeg?x=1"), "jpeg");
        assert_eq!(ext_of("https://scontent.cdninstagram.com/v/t51/123_n.jpg?stp=dst-jpg"), "jpg");
        assert_eq!(ext_of("https://x/y/z"), "jpg");
        assert_eq!(safe_name("nasa - Dg:qS/v?"), "nasa - Dg_qS_v_");
        assert_eq!(safe_name("  "), "picture");
    }

    #[test]
    fn temp_file_wipe_and_remove_deletes_cookie_file() {
        let dir = std::env::temp_dir().join(format!("rotmaxxing-dl-test-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let p = dir.join("cookies-test.txt");
        std::fs::write(&p, "sessionid=supersecret\n").unwrap();
        assert!(p.exists());
        {
            let _tf = TempFile(Some(p.clone()));
        }
        assert!(!p.exists(), "TempFile drop must wipe and remove the cookie file");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn sweep_temp_cookies_cleans_leftover_files() {
        let base = std::env::temp_dir().join(format!("rotmaxxing-sweep-test-{}", std::process::id()));
        let tmp = base.join("tmp");
        std::fs::create_dir_all(&tmp).unwrap();
        let c1 = tmp.join("cookies-1.txt");
        let c2 = tmp.join("cookies-2.txt");
        let other = tmp.join("keep.txt");
        std::fs::write(&c1, "secret1").unwrap();
        std::fs::write(&c2, "secret2").unwrap();
        std::fs::write(&other, "keep").unwrap();

        let dl = Downloads::new(vec![], base.join("bin"), Arc::new(|| {}));
        assert!(!c1.exists() && !c2.exists(), "Downloads::new must sweep leftover cookies-*.txt");
        assert!(other.exists(), "Non-cookie files should not be removed");

        std::fs::write(&c1, "secret3").unwrap();
        dl.sweep_temp_cookies();
        assert!(!c1.exists(), "sweep_temp_cookies must remove new cookies-*.txt");
        let _ = std::fs::remove_dir_all(&base);
    }
}
