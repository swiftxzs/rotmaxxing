//! Optional Discord Rich Presence over Discord's local Windows named pipe
//! (`\\.\pipe\discord-ipc-0..9`). Pure Rust, zero extra dependencies, off by default.
//!
//! Uses a single background worker thread with automatic reconnect backoff,
//! handshake validation, response draining, and clean shutdown.

use std::fs::OpenOptions;
use std::io::{Read, Write};
use std::sync::{Condvar, Mutex, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::{json, Value};

const MAX_FRAME_BYTES: usize = 1 << 20;
const RETRY_BASE: Duration = Duration::from_secs(3);
const RETRY_CAP: Duration = Duration::from_secs(30);
const LOGO_URL: &str = "https://raw.githubusercontent.com/swiftxzs/rotmaxxing/main/assets/logo.png";
const REPO_URL: &str = "https://github.com/swiftxzs/rotmaxxing";

struct Shared {
    enabled: bool,
    client_id: String,
    page: String,
    status: String,
    dirty: bool,
    shutdown: bool,
    session_start: u64,
}

static STATE: OnceLock<(Mutex<Shared>, Condvar)> = OnceLock::new();
static WORKER_STARTED: OnceLock<()> = OnceLock::new();

fn state() -> &'static (Mutex<Shared>, Condvar) {
    STATE.get_or_init(|| {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        (
            Mutex::new(Shared {
                enabled: false,
                client_id: String::new(),
                page: "tiktok".into(),
                status: "Off".into(),
                dirty: false,
                shutdown: false,
                session_start: now,
            }),
            Condvar::new(),
        )
    })
}

fn ensure_worker() {
    WORKER_STARTED.get_or_init(|| {
        std::thread::spawn(worker_loop);
    });
}

fn set_status(msg: impl Into<String>) {
    let (lock, _) = state();
    if let Ok(mut s) = lock.lock() {
        s.status = msg.into();
    }
}

pub fn status() -> String {
    let (lock, _) = state();
    lock.lock().map(|s| s.status.clone()).unwrap_or_default()
}

pub fn configure(enabled: bool, client_id: &str) {
    let cid: String = client_id.trim().chars().filter(|c| c.is_ascii_digit()).take(24).collect();
    let (lock, cv) = state();
    if let Ok(mut s) = lock.lock() {
        let changed = s.enabled != enabled || s.client_id != cid;
        s.enabled = enabled;
        s.client_id = cid;
        if !enabled {
            s.status = "Off".into();
        } else if s.client_id.len() < 15 {
            s.status = "Enter a Discord Application ID below (discord.com/developers)".into();
        } else if changed {
            s.status = "Connecting…".into();
        }
        if changed {
            s.dirty = true;
            cv.notify_all();
        }
    }
    if enabled {
        ensure_worker();
    }
}

pub fn update_activity(page: &str) {
    let (lock, cv) = state();
    if let Ok(mut s) = lock.lock() {
        if s.page != page {
            s.page = page.to_string();
            if s.enabled {
                s.dirty = true;
                cv.notify_all();
            }
        }
    }
}

pub fn shutdown() {
    let (lock, cv) = state();
    if let Ok(mut s) = lock.lock() {
        s.enabled = false;
        s.shutdown = true;
        s.dirty = true;
        cv.notify_all();
    }
}

fn encode_frame(opcode: u32, payload: &str) -> Vec<u8> {
    let bytes = payload.as_bytes();
    let mut out = Vec::with_capacity(8 + bytes.len());
    out.extend_from_slice(&opcode.to_le_bytes());
    out.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
    out.extend_from_slice(bytes);
    out
}

fn write_frame(f: &mut std::fs::File, opcode: u32, payload: &str) -> std::io::Result<()> {
    f.write_all(&encode_frame(opcode, payload))?;
    f.flush()
}

fn read_frame(f: &mut std::fs::File) -> std::io::Result<(u32, Value)> {
    let mut hdr = [0u8; 8];
    f.read_exact(&mut hdr)?;
    let op = u32::from_le_bytes([hdr[0], hdr[1], hdr[2], hdr[3]]);
    let len = u32::from_le_bytes([hdr[4], hdr[5], hdr[6], hdr[7]]) as usize;
    if len > MAX_FRAME_BYTES {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, "frame too large"));
    }
    let mut buf = vec![0u8; len];
    f.read_exact(&mut buf)?;
    let val = serde_json::from_slice(&buf).unwrap_or(Value::Null);
    Ok((op, val))
}

fn connect(client_id: &str) -> Result<std::fs::File, String> {
    let mut last_err = "Discord not running".to_string();
    for i in 0..10 {
        let path = format!(r"\\.\pipe\discord-ipc-{i}");
        let Ok(mut f) = OpenOptions::new().read(true).write(true).open(&path) else {
            continue;
        };
        let hs = json!({ "v": 1, "client_id": client_id }).to_string();
        if write_frame(&mut f, 0, &hs).is_err() {
            continue;
        }
        match read_frame(&mut f) {
            Ok((1, val)) if val["evt"].as_str() == Some("READY") => return Ok(f),
            Ok((2, val)) => {
                let msg = val["message"].as_str().unwrap_or("Invalid Discord Application ID");
                last_err = msg.to_string();
            }
            Ok((_, val)) => {
                if let Some(msg) = val["data"]["message"].as_str().or_else(|| val["message"].as_str()) {
                    last_err = msg.to_string();
                }
            }
            Err(_) => {}
        }
    }
    Err(last_err)
}

fn activity_payload(page: &str, start_ts: u64, nonce: u64) -> String {
    let (details, state_txt) = match page {
        "tiktok" => ("Watching TikTok", "For You / Following"),
        "instagram" => ("Browsing Instagram", "Feed & Reels"),
        "split" => ("Split View", "TikTok + Instagram"),
        "downloads" => ("Managing Downloads", "RotMaxxing"),
        _ => ("Idle", "RotMaxxing"),
    };
    json!({
        "cmd": "SET_ACTIVITY",
        "args": {
            "pid": std::process::id(),
            "activity": {
                "type": 3,
                "details": details,
                "state": state_txt,
                "timestamps": { "start": start_ts },
                "assets": {
                    "large_image": LOGO_URL,
                    "large_text": "RotMaxxing"
                },
                "buttons": [
                    { "label": "Get RotMaxxing", "url": REPO_URL }
                ]
            }
        },
        "nonce": format!("rm-{nonce}")
    })
    .to_string()
}

fn clear_and_close(pipe: &mut Option<std::fs::File>, nonce: u64) {
    if let Some(mut f) = pipe.take() {
        let clear = json!({
            "cmd": "SET_ACTIVITY",
            "args": { "pid": std::process::id(), "activity": Value::Null },
            "nonce": format!("rm-clr-{nonce}")
        })
        .to_string();
        let _ = write_frame(&mut f, 1, &clear);
        let _ = read_frame(&mut f);
        let _ = write_frame(&mut f, 2, "{}");
    }
}

fn worker_loop() {
    let mut pipe: Option<std::fs::File> = None;
    let mut connected_cid = String::new();
    let mut retry = RETRY_BASE;
    let mut nonce: u64 = 1;

    loop {
        let (enabled, cid, page, start_ts, shutdown) = {
            let (lock, cv) = state();
            let mut s = match lock.lock() {
                Ok(g) => g,
                Err(_) => return,
            };
            while !s.dirty && !s.shutdown {
                let wait = if s.enabled && s.client_id.len() >= 15 && pipe.is_none() {
                    retry
                } else {
                    Duration::from_secs(60)
                };
                let (guard, timeout) = match cv.wait_timeout(s, wait) {
                    Ok(r) => r,
                    Err(_) => return,
                };
                s = guard;
                if timeout.timed_out() && s.enabled && s.client_id.len() >= 15 && pipe.is_none() {
                    break;
                }
            }
            s.dirty = false;
            (s.enabled, s.client_id.clone(), s.page.clone(), s.session_start, s.shutdown)
        };

        if shutdown {
            clear_and_close(&mut pipe, nonce);
            return;
        }

        if !enabled || cid.len() < 15 {
            clear_and_close(&mut pipe, nonce);
            connected_cid.clear();
            retry = RETRY_BASE;
            continue;
        }

        if connected_cid != cid {
            clear_and_close(&mut pipe, nonce);
            connected_cid.clear();
        }

        if pipe.is_none() {
            match connect(&cid) {
                Ok(f) => {
                    pipe = Some(f);
                    connected_cid = cid.clone();
                    retry = RETRY_BASE;
                    set_status("Connected to Discord");
                }
                Err(err) => {
                    set_status(err);
                    retry = (retry * 2).min(RETRY_CAP);
                    continue;
                }
            }
        }

        if let Some(f) = pipe.as_mut() {
            nonce += 1;
            let msg = activity_payload(&page, start_ts, nonce);
            if write_frame(f, 1, &msg).is_err() || read_frame(f).is_err() {
                pipe = None;
                connected_cid.clear();
                set_status("Disconnected — retrying…");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_ipc_frame_with_little_endian_header() {
        let frame = encode_frame(1, r#"{"ok":true}"#);
        assert_eq!(&frame[..4], &1u32.to_le_bytes());
        assert_eq!(&frame[4..8], &(11u32).to_le_bytes());
        assert_eq!(&frame[8..], br#"{"ok":true}"#);
    }

    #[test]
    fn activity_payload_uses_watching_type_and_valid_json() {
        let s = activity_payload("tiktok", 1_700_000_000, 42);
        let v: Value = serde_json::from_str(&s).unwrap();
        assert_eq!(v["cmd"], "SET_ACTIVITY");
        assert_eq!(v["args"]["activity"]["type"], 3);
        assert_eq!(v["args"]["activity"]["details"], "Watching TikTok");
        assert_eq!(v["nonce"], "rm-42");
    }
}
