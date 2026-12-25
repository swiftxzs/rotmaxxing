//! Strongly-typed settings, screen-time, and download state persisted as JSON.
//! Resilient per-field/per-entry merging ensures a single malformed field in an
//! existing file or backup never wipes valid user data.
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::path::PathBuf;

fn yes() -> bool {
    true
}
fn default_start_platform() -> String {
    "tiktok".into()
}
fn default_home() -> String {
    "home".into()
}
fn default_volume_cap() -> u64 {
    100
}
fn default_close_hidden() -> u64 {
    10
}
fn default_dpi() -> u32 {
    96
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct StartPage {
    #[serde(default = "default_home")]
    pub tiktok: String,
    #[serde(default = "default_home")]
    pub instagram: String,
}

impl Default for StartPage {
    fn default() -> Self {
        Self { tiktok: default_home(), instagram: default_home() }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct FilterSettings {
    #[serde(default = "yes")]
    pub hide_sponsored: bool,
    #[serde(default = "yes")]
    pub hide_suggested: bool,
    pub hide_reels_tab: bool,
    pub hide_explore: bool,
    pub hide_live: bool,
    #[serde(default = "yes")]
    pub hide_shop: bool,
    pub hide_counts: bool,
    pub grayscale: bool,
    pub auto_advance: bool,
    pub muted_keywords: String,
    #[serde(default = "default_volume_cap")]
    pub volume_cap: u64,
    pub lock_pip_size: bool,
    pub dms_only_instagram: bool,
}

impl Default for FilterSettings {
    fn default() -> Self {
        Self {
            hide_sponsored: true,
            hide_suggested: true,
            hide_reels_tab: false,
            hide_explore: false,
            hide_live: false,
            hide_shop: true,
            hide_counts: false,
            grayscale: false,
            auto_advance: false,
            muted_keywords: String::new(),
            volume_cap: 100,
            lock_pip_size: false,
            dms_only_instagram: false,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum DownloadQuality {
    #[default]
    Best,
    #[serde(rename = "1080p")]
    P1080,
    #[serde(rename = "720p")]
    P720,
    Mp3,
}

impl<'de> Deserialize<'de> for DownloadQuality {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let s = Option::<String>::deserialize(deserializer)?;
        Ok(s.as_deref().map(Self::from_str).unwrap_or(Self::Best))
    }
}

impl DownloadQuality {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Best => "best",
            Self::P1080 => "1080p",
            Self::P720 => "720p",
            Self::Mp3 => "mp3",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "1080p" => Self::P1080,
            "720p" => Self::P720,
            "mp3" => Self::Mp3,
            _ => Self::Best,
        }
    }

    pub fn is_audio_only(self) -> bool {
        matches!(self, Self::Mp3)
    }

    pub fn max_height(self) -> Option<u32> {
        match self {
            Self::P1080 => Some(1080),
            Self::P720 => Some(720),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct WindowState {
    pub x: Option<f64>,
    pub y: Option<f64>,
    pub width: Option<f64>,
    pub height: Option<f64>,
    pub maximized: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PipPrefs {
    pub area: f64,
    pub right: bool,
    pub bottom: bool,
    pub corner_x: i32,
    pub corner_y: i32,
    #[serde(default = "default_dpi")]
    pub dpi: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    #[serde(default = "default_start_platform")]
    pub start_platform: String,
    pub start_page: StartPage,
    pub filters: FilterSettings,
    #[serde(default = "yes")]
    pub block_trackers: bool,
    #[serde(default = "yes")]
    pub pause_on_switch: bool,
    pub pause_on_blur: bool,
    pub mute_on_blur: bool,
    #[serde(default = "yes")]
    pub sleep_hidden: bool,
    pub unload_hidden: bool,
    #[serde(default = "yes")]
    pub low_memory: bool,
    pub ram_saver: bool,
    #[serde(default = "yes")]
    pub battery_saver: bool,
    pub disable_gpu: bool,
    pub minimize_to_tray: bool,
    pub global_hotkeys: bool,
    pub clipboard_watcher: bool,
    pub proxy_server: String,
    pub quiet_start: String,
    pub quiet_end: String,
    #[serde(default = "yes")]
    pub check_updates: bool,
    #[serde(default = "default_close_hidden")]
    pub close_hidden_after: u64,
    pub daily_limit_minutes: u64,
    pub tiktok_limit_minutes: u64,
    pub instagram_limit_minutes: u64,
    pub download_dir: String,
    pub download_quality: DownloadQuality,
    pub ytdlp_path: String,
    pub window: Option<WindowState>,
    pub pip_prefs: Option<PipPrefs>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            start_platform: default_start_platform(),
            start_page: StartPage::default(),
            filters: FilterSettings::default(),
            block_trackers: true,
            pause_on_switch: true,
            pause_on_blur: false,
            mute_on_blur: false,
            sleep_hidden: true,
            unload_hidden: false,
            low_memory: true,
            ram_saver: false,
            battery_saver: true,
            disable_gpu: false,
            minimize_to_tray: false,
            global_hotkeys: false,
            clipboard_watcher: false,
            proxy_server: String::new(),
            quiet_start: String::new(),
            quiet_end: String::new(),
            check_updates: true,
            close_hidden_after: 10,
            daily_limit_minutes: 0,
            tiktok_limit_minutes: 0,
            instagram_limit_minutes: 0,
            download_dir: String::new(),
            download_quality: DownloadQuality::Best,
            ytdlp_path: String::new(),
            window: None,
            pip_prefs: None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DayUsage {
    pub tiktok: u64,
    pub instagram: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct UsageData {
    pub days: BTreeMap<String, DayUsage>,
    pub history: Vec<(String, String)>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct DownloadsFileData {
    pub items: Vec<crate::downloads::Item>,
}

// ---- Resilient per-field / per-entry JSON merging ---------------------------

fn as_lossy_u64(v: &Value) -> Option<u64> {
    if let Some(n) = v.as_u64() {
        return Some(n);
    }
    if let Some(f) = v.as_f64()
        && f.is_finite()
        && f >= 0.0
    {
        return Some(f.round() as u64);
    }
    None
}

fn as_finite_f64(v: &Value) -> Option<f64> {
    v.as_f64().filter(|f| f.is_finite())
}

fn as_lossy_i32(v: &Value) -> Option<i32> {
    if let Some(n) = v.as_i64() {
        return i32::try_from(n).ok();
    }
    if let Some(f) = v.as_f64()
        && f.is_finite()
    {
        return Some(f.round() as i32);
    }
    None
}

pub trait ResilientMerge: Default + Serialize {
    /// Merge valid fields from `raw` into `self`, ignoring invalid/wrong-typed
    /// fields instead of rejecting the entire document. Returns `true` if at
    /// least one valid field or entry was applied.
    fn merge_json(&mut self, raw: &Value) -> bool;
}

fn merge_bool(obj: &Map<String, Value>, key: &str, dst: &mut bool, any: &mut bool) {
    if let Some(b) = obj.get(key).and_then(Value::as_bool) {
        *dst = b;
        *any = true;
    }
}

fn merge_str(obj: &Map<String, Value>, key: &str, dst: &mut String, any: &mut bool) {
    if let Some(s) = obj.get(key).and_then(Value::as_str) {
        *dst = s.to_string();
        *any = true;
    }
}

fn merge_u64(obj: &Map<String, Value>, key: &str, dst: &mut u64, any: &mut bool) {
    if let Some(n) = obj.get(key).and_then(as_lossy_u64) {
        *dst = n;
        *any = true;
    }
}

impl ResilientMerge for Settings {
    fn merge_json(&mut self, raw: &Value) -> bool {
        let Some(obj) = raw.as_object() else { return false };
        let mut any = false;

        merge_str(obj, "startPlatform", &mut self.start_platform, &mut any);
        if let Some(sp) = obj.get("startPage").and_then(Value::as_object) {
            merge_str(sp, "tiktok", &mut self.start_page.tiktok, &mut any);
            merge_str(sp, "instagram", &mut self.start_page.instagram, &mut any);
        }
        if let Some(f) = obj.get("filters").and_then(Value::as_object) {
            merge_bool(f, "hideSponsored", &mut self.filters.hide_sponsored, &mut any);
            merge_bool(f, "hideSuggested", &mut self.filters.hide_suggested, &mut any);
            merge_bool(f, "hideReelsTab", &mut self.filters.hide_reels_tab, &mut any);
            merge_bool(f, "hideExplore", &mut self.filters.hide_explore, &mut any);
            merge_bool(f, "hideLive", &mut self.filters.hide_live, &mut any);
            merge_bool(f, "hideShop", &mut self.filters.hide_shop, &mut any);
            merge_bool(f, "hideCounts", &mut self.filters.hide_counts, &mut any);
            merge_bool(f, "grayscale", &mut self.filters.grayscale, &mut any);
            merge_bool(f, "autoAdvance", &mut self.filters.auto_advance, &mut any);
            merge_str(f, "mutedKeywords", &mut self.filters.muted_keywords, &mut any);
            if let Some(cap) = f.get("volumeCap").and_then(as_lossy_u64) {
                self.filters.volume_cap = cap.min(100);
                any = true;
            }
            merge_bool(f, "lockPipSize", &mut self.filters.lock_pip_size, &mut any);
            merge_bool(f, "dmsOnlyInstagram", &mut self.filters.dms_only_instagram, &mut any);
        }

        merge_bool(obj, "blockTrackers", &mut self.block_trackers, &mut any);
        merge_bool(obj, "pauseOnSwitch", &mut self.pause_on_switch, &mut any);
        merge_bool(obj, "pauseOnBlur", &mut self.pause_on_blur, &mut any);
        merge_bool(obj, "muteOnBlur", &mut self.mute_on_blur, &mut any);
        merge_bool(obj, "sleepHidden", &mut self.sleep_hidden, &mut any);
        merge_bool(obj, "unloadHidden", &mut self.unload_hidden, &mut any);
        merge_bool(obj, "lowMemory", &mut self.low_memory, &mut any);
        merge_bool(obj, "ramSaver", &mut self.ram_saver, &mut any);
        merge_bool(obj, "batterySaver", &mut self.battery_saver, &mut any);
        merge_bool(obj, "disableGpu", &mut self.disable_gpu, &mut any);
        merge_bool(obj, "minimizeToTray", &mut self.minimize_to_tray, &mut any);
        merge_bool(obj, "globalHotkeys", &mut self.global_hotkeys, &mut any);
        merge_bool(obj, "clipboardWatcher", &mut self.clipboard_watcher, &mut any);
        merge_str(obj, "proxyServer", &mut self.proxy_server, &mut any);
        merge_str(obj, "quietStart", &mut self.quiet_start, &mut any);
        merge_str(obj, "quietEnd", &mut self.quiet_end, &mut any);
        merge_bool(obj, "checkUpdates", &mut self.check_updates, &mut any);
        merge_u64(obj, "closeHiddenAfter", &mut self.close_hidden_after, &mut any);
        merge_u64(obj, "dailyLimitMinutes", &mut self.daily_limit_minutes, &mut any);
        merge_u64(obj, "tiktokLimitMinutes", &mut self.tiktok_limit_minutes, &mut any);
        merge_u64(obj, "instagramLimitMinutes", &mut self.instagram_limit_minutes, &mut any);
        merge_str(obj, "downloadDir", &mut self.download_dir, &mut any);
        if let Some(q) = obj.get("downloadQuality").and_then(Value::as_str) {
            self.download_quality = DownloadQuality::from_str(q);
            any = true;
        }
        merge_str(obj, "ytdlpPath", &mut self.ytdlp_path, &mut any);

        if let Some(w_val) = obj.get("window") {
            if w_val.is_null() {
                self.window = None;
                any = true;
            } else if let Some(w) = w_val.as_object() {
                let mut ws = self.window.clone().unwrap_or_default();
                if let Some(x) = w.get("x").and_then(as_finite_f64) {
                    ws.x = Some(x);
                    any = true;
                }
                if let Some(y) = w.get("y").and_then(as_finite_f64) {
                    ws.y = Some(y);
                    any = true;
                }
                if let Some(wd) = w.get("width").and_then(as_finite_f64) {
                    ws.width = Some(wd);
                    any = true;
                }
                if let Some(ht) = w.get("height").and_then(as_finite_f64) {
                    ws.height = Some(ht);
                    any = true;
                }
                merge_bool(w, "maximized", &mut ws.maximized, &mut any);
                self.window = Some(ws);
            }
        }

        if let Some(p_val) = obj.get("pipPrefs") {
            if p_val.is_null() {
                self.pip_prefs = None;
                any = true;
            } else if let Some(p) = p_val.as_object() {
                let mut pp = self.pip_prefs.unwrap_or(PipPrefs { dpi: 96, ..Default::default() });
                let mut touched = false;
                if let Some(a) = p.get("area").and_then(as_finite_f64) {
                    pp.area = a;
                    touched = true;
                }
                merge_bool(p, "right", &mut pp.right, &mut touched);
                merge_bool(p, "bottom", &mut pp.bottom, &mut touched);
                if let Some(cx) = p.get("cornerX").and_then(as_lossy_i32) {
                    pp.corner_x = cx;
                    touched = true;
                }
                if let Some(cy) = p.get("cornerY").and_then(as_lossy_i32) {
                    pp.corner_y = cy;
                    touched = true;
                }
                if let Some(d) = p.get("dpi").and_then(as_lossy_u64) {
                    pp.dpi = (d as u32).clamp(96, 480);
                    touched = true;
                }
                if touched {
                    self.pip_prefs = Some(pp);
                    any = true;
                }
            }
        }

        any
    }
}

impl ResilientMerge for UsageData {
    fn merge_json(&mut self, raw: &Value) -> bool {
        let Some(obj) = raw.as_object() else { return false };
        let mut any = false;
        if let Some(days) = obj.get("days").and_then(Value::as_object) {
            for (date, val) in days {
                if let Some(d) = val.as_object() {
                    let mut du = self.days.get(date).copied().unwrap_or_default();
                    let mut day_ok = false;
                    merge_u64(d, "tiktok", &mut du.tiktok, &mut day_ok);
                    merge_u64(d, "instagram", &mut du.instagram, &mut day_ok);
                    if day_ok {
                        self.days.insert(date.clone(), du);
                        any = true;
                    }
                }
            }
        }
        if let Some(hist) = obj.get("history").and_then(Value::as_array) {
            let parsed: Vec<(String, String)> = hist
                .iter()
                .filter_map(|entry| {
                    let arr = entry.as_array()?;
                    Some((arr.first()?.as_str()?.to_string(), arr.get(1)?.as_str()?.to_string()))
                })
                .take(50)
                .collect();
            self.history = parsed;
            any = true;
        }
        any
    }
}

impl ResilientMerge for DownloadsFileData {
    fn merge_json(&mut self, raw: &Value) -> bool {
        let Some(items) = raw.get("items").and_then(Value::as_array) else { return false };
        self.items = items
            .iter()
            .filter_map(|v| serde_json::from_value::<crate::downloads::Item>(v.clone()).ok())
            .take(200)
            .collect();
        true
    }
}

pub struct TypedJsonFile<T> {
    pub path: PathBuf,
    pub data: T,
    dirty: bool,
}

impl<T: ResilientMerge> TypedJsonFile<T> {
    pub fn load(path: PathBuf) -> Self {
        let mut data = T::default();
        if let Ok(text) = std::fs::read_to_string(&path)
            && let Ok(raw) = serde_json::from_str::<Value>(text.trim_start_matches('\u{feff}'))
        {
            data.merge_json(&raw);
        }
        Self { path, data, dirty: false }
    }

    /// Deep-merge an untrusted/partial JSON value into `data`, keeping valid
    /// fields and ignoring wrong-typed/corrupt fields.
    pub fn merge_partial(&mut self, partial: &Value) -> bool {
        let changed = self.data.merge_json(partial);
        if changed {
            self.dirty = true;
        }
        changed
    }

    pub fn touch(&mut self) {
        self.dirty = true;
    }

    pub fn save_if_dirty(&mut self) {
        if !self.dirty {
            return;
        }
        let Ok(bytes) = serde_json::to_vec_pretty(&self.data) else {
            return;
        };
        if let Some(dir) = self.path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let tmp = self.path.with_extension("tmp");
        if std::fs::write(&tmp, bytes).is_ok() && std::fs::rename(&tmp, &self.path).is_ok() {
            self.dirty = false;
        }
    }
}

pub fn config_dir() -> PathBuf {
    let base = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    base.join("RotMaxxing")
}

pub fn profile_config_dir(profile: &str) -> PathBuf {
    if profile.is_empty() || profile == "default" {
        config_dir()
    } else {
        config_dir().join("profiles").join(profile)
    }
}

const RESERVED_WIN_NAMES: &[&str] = &[
    "con", "prn", "aux", "nul",
    "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8", "com9",
    "lpt1", "lpt2", "lpt3", "lpt4", "lpt5", "lpt6", "lpt7", "lpt8", "lpt9",
];

/// Sanitize a user-entered profile name to lowercase `[a-z0-9_-]` (matching
/// Windows NTFS case-insensitivity) and reject reserved Windows device names.
pub fn sanitize_profile_name(raw: &str) -> String {
    let clean: String = raw
        .trim()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .map(|c| c.to_ascii_lowercase())
        .take(32)
        .collect();
    if RESERVED_WIN_NAMES.contains(&clean.as_str()) {
        String::new()
    } else {
        clean
    }
}

/// Lists all known profiles (always starting with `"default"`, followed by sorted
/// named profiles from `%APPDATA%\RotMaxxing\profiles` and `%LOCALAPPDATA%\RotMaxxing\WebView2-*`).
pub fn list_profiles(active: &str) -> Vec<String> {
    let mut names = std::collections::BTreeSet::new();
    names.insert("default".to_string());
    let active_clean = sanitize_profile_name(active);
    if !active_clean.is_empty() {
        names.insert(active_clean);
    }
    if let Ok(entries) = std::fs::read_dir(config_dir().join("profiles")) {
        for e in entries.flatten() {
            if e.path().is_dir() {
                let s = sanitize_profile_name(&e.file_name().to_string_lossy());
                if !s.is_empty() {
                    names.insert(s);
                }
            }
        }
    }
    if let Ok(entries) = std::fs::read_dir(data_dir()) {
        for e in entries.flatten() {
            if e.path().is_dir() {
                let name = e.file_name().to_string_lossy().to_string();
                if let Some(rest) = name.strip_prefix("WebView2-") {
                    let s = sanitize_profile_name(rest);
                    if !s.is_empty() {
                        names.insert(s);
                    }
                }
            }
        }
    }
    let mut out: Vec<String> = names.into_iter().filter(|n| n != "default").collect();
    out.insert(0, "default".to_string());
    out
}

pub fn data_dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(config_dir);
    base.join("RotMaxxing")
}

/// The app was called ReelDesk before. Move its folders to the new name once,
/// so sign-ins, settings and yt-dlp carry over.
pub fn migrate_old_name() {
    for var in ["APPDATA", "LOCALAPPDATA"] {
        let Some(base) = std::env::var_os(var).map(PathBuf::from) else { continue };
        let (old, new) = (base.join("ReelDesk"), base.join("RotMaxxing"));
        if old.is_dir() && !new.exists() {
            let _ = std::fs::rename(&old, &new);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn settings_resilient_merge_preserves_valid_fields_when_one_is_corrupt() {
        let mut s = TypedJsonFile::<Settings>::load(std::env::temp_dir().join("rotmaxxing-nonexistent-settings.json"));
        assert!(s.merge_partial(&json!({
            "filters": { "hideShop": false, "dmsOnlyInstagram": true, "volumeCap": 80.0 },
            "downloadQuality": "1080p",
            "tiktokLimitMinutes": 25,
            "dailyLimitMinutes": null, // malformed: must be ignored, not wipe the rest!
            "window": { "width": 1400, "maximized": null }
        })));
        assert!(!s.data.filters.hide_shop);
        assert!(s.data.filters.hide_sponsored);
        assert!(s.data.filters.dms_only_instagram);
        assert_eq!(s.data.filters.volume_cap, 80);
        assert_eq!(s.data.download_quality, DownloadQuality::P1080);
        assert_eq!(s.data.tiktok_limit_minutes, 25);
        assert_eq!(s.data.daily_limit_minutes, 0);
        assert_eq!(s.data.window.as_ref().and_then(|w| w.width), Some(1400.0));
        // Empty object reports false (nothing merged)
        assert!(!s.merge_partial(&json!({})));
    }

    #[test]
    fn usage_merges_valid_days_and_ignores_corrupt_entries() {
        let mut u = TypedJsonFile::<UsageData>::load(std::env::temp_dir().join("rotmaxxing-nonexistent-usage.json"));
        assert!(!u.merge_partial(&json!({ "days": null })));
        assert!(u.merge_partial(&json!({
            "days": {
                "2026-12-24": { "tiktok": 120, "instagram": 60 },
                "2026-12-23": "corrupt"
            },
            "history": [["tiktok", "https://www.tiktok.com/@a/video/1"], 12345]
        })));
        assert_eq!(u.data.days.get("2026-12-24"), Some(&DayUsage { tiktok: 120, instagram: 60 }));
        assert!(!u.data.days.contains_key("2026-12-23"));
        assert_eq!(u.data.history.len(), 1);
    }

    #[test]
    fn profile_names_are_lowercase_and_reject_reserved_windows_names() {
        assert_eq!(sanitize_profile_name("Work"), "work");
        assert_eq!(sanitize_profile_name("Default"), "default");
        assert_eq!(sanitize_profile_name("CON"), "");
        assert_eq!(sanitize_profile_name("nul"), "");
        assert_eq!(sanitize_profile_name("com1"), "");
        assert_eq!(sanitize_profile_name("  My_Profile-2! "), "my_profile-2");
    }
}
