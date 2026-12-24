//! Settings, screen-time and download history as JSON files.
use serde_json::{json, Value};
use std::path::PathBuf;

pub fn defaults() -> Value {
    json!({
        "startPlatform": "tiktok",
        "startPage": { "tiktok": "home", "instagram": "home" },
        "filters": {
            "hideSponsored": true,
            "hideSuggested": true,
            "hideReelsTab": false,
            "hideExplore": false,
            "hideLive": false,
            "hideShop": true,
            "hideCounts": false,
            "grayscale": false,
            "autoAdvance": false,
            "mutedKeywords": "",
            "volumeCap": 100,
            "lockPipSize": false
        },
        "blockTrackers": true,
        "pauseOnSwitch": true,
        "pauseOnBlur": false,
        "muteOnBlur": false,
        "sleepHidden": true,
        "unloadHidden": false,
        "lowMemory": true,
        "batterySaver": true,
        "disableGpu": false,
        "minimizeToTray": false,
        "globalHotkeys": false,
        "clipboardWatcher": false,
        "proxyServer": "",
        "quietStart": "",
        "quietEnd": "",
        "checkUpdates": true,
        "closeHiddenAfter": 10,
        "dailyLimitMinutes": 0,
        "downloadDir": "",
        "ytdlpPath": "",
        "window": null
    })
}

/// Deep-merge `over` into `base` (objects merge, everything else replaces).
pub fn merge(base: &mut Value, over: &Value) {
    match (base, over) {
        (Value::Object(b), Value::Object(o)) => {
            for (k, v) in o {
                match b.get_mut(k) {
                    Some(slot) if slot.is_object() && v.is_object() => merge(slot, v),
                    _ => {
                        b.insert(k.clone(), v.clone());
                    }
                }
            }
        }
        (b, o) => *b = o.clone(),
    }
}

pub struct JsonFile {
    pub path: PathBuf,
    pub data: Value,
    dirty: bool,
}

impl JsonFile {
    pub fn load(path: PathBuf, defaults: Value) -> Self {
        let mut data = defaults;
        if let Ok(text) = std::fs::read_to_string(&path)
            && let Ok(v) = serde_json::from_str::<Value>(text.trim_start_matches('\u{feff}'))
        {
            merge(&mut data, &v);
        }
        Self { path, data, dirty: false }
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
    pub fn get(&self, path: &str) -> &Value {
        let mut v = &self.data;
        for k in path.split('.') {
            v = v.get(k).unwrap_or(&Value::Null);
        }
        v
    }
    pub fn bool(&self, path: &str) -> bool {
        self.get(path).as_bool().unwrap_or(false)
    }
    pub fn str(&self, path: &str) -> String {
        self.get(path).as_str().unwrap_or("").to_string()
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
