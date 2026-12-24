//! Validated, bounded IPC message parser for messages arriving from injected
//! website scripts (`ui/src/common.ts`, `ui/src/tiktok.ts`, `ui/src/instagram.ts`,
//! bundled to `ui/dist/`).
//!
//! Website pages are untrusted: every payload is size-capped and validated
//! before reaching native host services.

use serde_json::Value;

use crate::platforms;

/// Maximum raw IPC JSON payload accepted (16 MiB, enough for a 4K PNG frame grab).
const MAX_IPC_BYTES: usize = 16 * 1024 * 1024;
/// Maximum base64 frame-grab payload (~12 MiB decoded).
const MAX_FRAME_B64: usize = 16 * 1024 * 1024;

#[derive(Debug, PartialEq)]
pub enum SiteMsg {
    Theme(String),
    Toast(String),
    Frame(String),
    PipBusy,
    PipSettled,
    PipState {
        open: bool,
        liked: bool,
        saved: bool,
        can_like: bool,
        can_save: bool,
        volume: u8,
        muted: bool,
    },
    Hidden(u64),
    Url(String),
    Download {
        url: String,
        video: bool,
        images: Vec<String>,
        name: String,
        had_images_field: bool,
    },
    Key(String),
}

const ALLOWED_KEYS: &[&str] = &[
    "tiktok", "instagram", "downloads", "settings", "address", "download", "download_clipboard",
    "pip", "fullscreen", "topmost", "cleanlink", "framegrab", "cleanview", "splitview", "reload",
    "back", "forward",
];

pub fn parse_site_ipc(body: &str) -> Option<SiteMsg> {
    if body.len() > MAX_IPC_BYTES {
        return None;
    }
    let msg: Value = serde_json::from_str(body).ok()?;
    match msg["t"].as_str()? {
        "theme" => {
            let c = msg["bg"].as_str()?;
            let ok = c.len() < 40
                && c.starts_with("rgb")
                && c.chars().all(|ch| ch.is_ascii_digit() || " ,.()/rgba".contains(ch));
            ok.then(|| SiteMsg::Theme(c.to_string()))
        }
        "toast" => {
            let s = msg["msg"].as_str()?.trim();
            if s.is_empty() {
                return None;
            }
            Some(SiteMsg::Toast(s.chars().take(180).collect()))
        }
        "frame" => {
            let b64 = msg["data"].as_str()?;
            if b64.len() < 32 || b64.len() > MAX_FRAME_B64 {
                return None;
            }
            Some(SiteMsg::Frame(b64.to_string()))
        }
        "pipbusy" => Some(SiteMsg::PipBusy),
        "pipsettled" => Some(SiteMsg::PipSettled),
        "pipstate" => Some(SiteMsg::PipState {
            open: msg["open"].as_bool().unwrap_or(false),
            liked: msg["liked"].as_bool().unwrap_or(false),
            saved: msg["saved"].as_bool().unwrap_or(false),
            can_like: msg["canLike"].as_bool().unwrap_or(false),
            can_save: msg["canSave"].as_bool().unwrap_or(false),
            volume: msg["volume"].as_u64().unwrap_or(100).min(100) as u8,
            muted: msg["muted"].as_bool().unwrap_or(false),
        }),
        "hidden" => {
            let n = msg["n"].as_u64().unwrap_or(0).min(100);
            (n > 0).then_some(SiteMsg::Hidden(n))
        }
        "url" => {
            let u = msg["u"].as_str()?;
            (u.len() <= 2048 && platforms::is_web(u)).then(|| SiteMsg::Url(u.to_string()))
        }
        "dl" => {
            let raw_url = msg["url"].as_str().unwrap_or("");
            let url = if raw_url.len() <= 2048 && platforms::is_web(raw_url) {
                raw_url.to_string()
            } else {
                String::new()
            };
            let images: Vec<String> = msg["images"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(|v| v.as_str())
                        .filter(|u| platforms::is_media_url(u))
                        .take(60)
                        .map(String::from)
                        .collect()
                })
                .unwrap_or_default();
            let video = msg["video"].as_bool().unwrap_or(false) && platforms::is_post_url(&url);
            let name = msg["name"].as_str().unwrap_or("").chars().take(120).collect();
            let had_images_field = msg["images"].as_array().is_some_and(|a| !a.is_empty());
            Some(SiteMsg::Download { url, video, images, name, had_images_field })
        }
        "key" => {
            let k = msg["k"].as_str()?;
            ALLOWED_KEYS.contains(&k).then(|| SiteMsg::Key(k.to_string()))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_invalid_and_untrusted_ipc() {
        assert_eq!(parse_site_ipc("not json"), None);
        assert_eq!(parse_site_ipc(r#"{"t":"unknown"}"#), None);
        assert_eq!(parse_site_ipc(r#"{"t":"theme","bg":"red; background:url(x)"}"#), None);
        assert_eq!(parse_site_ipc(r#"{"t":"url","u":"javascript:alert(1)"}"#), None);
        assert_eq!(parse_site_ipc(r#"{"t":"url","u":"file:///C:/Windows/win.ini"}"#), None);
        assert_eq!(parse_site_ipc(r#"{"t":"key","k":"exec-shell"}"#), None);
        assert_eq!(parse_site_ipc(r#"{"t":"frame","data":"tiny"}"#), None);
    }

    #[test]
    fn accepts_valid_ipc_and_filters_download_urls() {
        assert_eq!(
            parse_site_ipc(r#"{"t":"theme","bg":"rgb(12, 16, 20)"}"#),
            Some(SiteMsg::Theme("rgb(12, 16, 20)".into()))
        );
        assert_eq!(
            parse_site_ipc(r#"{"t":"hidden","n":9999}"#),
            Some(SiteMsg::Hidden(100))
        );
        assert_eq!(
            parse_site_ipc(r#"{"t":"key","k":"pip"}"#),
            Some(SiteMsg::Key("pip".into()))
        );
        let dl = parse_site_ipc(
            r#"{"t":"dl","url":"https://www.tiktok.com/@a/video/123","video":true,"images":["https://evil.com/a.jpg","https://p16.tiktokcdn.com/ok.jpeg"],"name":"a - 123"}"#,
        );
        match dl {
            Some(SiteMsg::Download { video, images, .. }) => {
                assert!(video);
                assert_eq!(images, vec!["https://p16.tiktokcdn.com/ok.jpeg"]);
            }
            other => panic!("unexpected: {other:?}"),
        }
    }
}
