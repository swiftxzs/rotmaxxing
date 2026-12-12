//! Optional Discord Rich Presence over Discord's local Windows named pipe
//! (`\\.\pipe\discord-ipc-0`). Pure Rust, zero extra dependencies, off by default.

use std::fs::OpenOptions;
use std::io::{Read, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::json;

const CLIENT_ID: &str = "1316370000000000000";

static ENABLED: AtomicBool = AtomicBool::new(false);
static CURRENT: Mutex<String> = Mutex::new(String::new());
static PIPE: Mutex<Option<std::fs::File>> = Mutex::new(None);

fn write_frame(f: &mut std::fs::File, opcode: u32, payload: &str) -> std::io::Result<()> {
    let bytes = payload.as_bytes();
    let mut hdr = [0u8; 8];
    hdr[..4].copy_from_slice(&opcode.to_le_bytes());
    hdr[4..].copy_from_slice(&(bytes.len() as u32).to_le_bytes());
    f.write_all(&hdr)?;
    f.write_all(bytes)?;
    f.flush()
}

fn read_frame(f: &mut std::fs::File) -> std::io::Result<()> {
    let mut hdr = [0u8; 8];
    f.read_exact(&mut hdr)?;
    let len = u32::from_le_bytes([hdr[4], hdr[5], hdr[6], hdr[7]]).min(65_536) as usize;
    let mut buf = vec![0u8; len];
    f.read_exact(&mut buf)
}

fn connect() -> Option<std::fs::File> {
    for i in 0..10 {
        let path = format!(r"\\.\pipe\discord-ipc-{i}");
        if let Ok(mut f) = OpenOptions::new().read(true).write(true).open(&path) {
            let hs = json!({ "v": 1, "client_id": CLIENT_ID }).to_string();
            if write_frame(&mut f, 0, &hs).is_ok() && read_frame(&mut f).is_ok() {
                return Some(f);
            }
        }
    }
    None
}

pub fn set_enabled(on: bool) {
    let was = ENABLED.swap(on, Ordering::SeqCst);
    if was && !on {
        if let Ok(mut g) = PIPE.lock() {
            *g = None;
        }
    }
}

/// Update Rich Presence in a background thread so Discord IPC never blocks UI.
pub fn update_activity(page: &str) {
    if !ENABLED.load(Ordering::Relaxed) {
        return;
    }
    let detail = match page {
        "tiktok" => "Watching TikTok",
        "instagram" => "Browsing Instagram",
        "split" => "TikTok & Instagram",
        _ => "Idle",
    };
    if let Ok(mut cur) = CURRENT.lock() {
        if *cur == detail {
            return;
        }
        *cur = detail.to_string();
    }
    let detail = detail.to_string();
    std::thread::spawn(move || {
        let Ok(mut g) = PIPE.lock() else { return };
        if g.is_none() {
            *g = connect();
        }
        let Some(f) = g.as_mut() else { return };
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let msg = json!({
            "cmd": "SET_ACTIVITY",
            "args": {
                "pid": std::process::id(),
                "activity": {
                    "details": detail,
                    "state": "RotMaxxing",
                    "timestamps": { "start": now }
                }
            },
            "nonce": format!("rm-{now}")
        })
        .to_string();
        if write_frame(f, 1, &msg).is_err() {
            *g = None;
        }
    });
}
