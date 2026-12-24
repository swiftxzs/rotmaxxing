//! Pure-Rust HTTPS client backed by Windows' built-in WinHTTP API.
//! Replaces external `curl.exe` calls for GitHub API checks, MSI updates,
//! yt-dlp setup, and picture downloads. Enforces HTTPS-only connections
//! and HTTPS-only redirects.

use std::ffi::c_void;
use std::fs::File;
use std::io::Write;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Networking::WinHttp::{
    WinHttpAddRequestHeaders, WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest,
    WinHttpQueryDataAvailable, WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse,
    WinHttpSendRequest, WinHttpSetOption, WinHttpSetTimeouts, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
    WINHTTP_ADDREQ_FLAG_ADD, WINHTTP_ADDREQ_FLAG_REPLACE, WINHTTP_FLAG_SECURE,
    WINHTTP_OPTION_REDIRECT_POLICY, WINHTTP_OPTION_REDIRECT_POLICY_DISALLOW_HTTPS_TO_HTTP,
    WINHTTP_QUERY_CONTENT_LENGTH, WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE,
};

struct Handle(*mut c_void);
impl Drop for Handle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                let _ = WinHttpCloseHandle(self.0);
            }
        }
    }
}

struct ParsedUrl {
    host: String,
    port: u16,
    path: String,
}

fn parse_https_url(url: &str) -> Result<ParsedUrl, String> {
    if url.chars().any(|c| c.is_control()) {
        return Err("URL contains invalid control characters".into());
    }
    let no_frag = url.split('#').next().unwrap_or(url);
    let rest = no_frag
        .strip_prefix("https://")
        .ok_or_else(|| "Only HTTPS URLs are allowed".to_string())?;
    let (auth, path) = match rest.find(['/', '\\', '?']) {
        Some(i) if rest.as_bytes()[i] == b'\\' => {
            return Err("Invalid backslash in URL authority".into());
        }
        Some(i) if rest.as_bytes()[i] == b'?' => (&rest[..i], format!("/{}", &rest[i..])),
        Some(i) => (&rest[..i], rest[i..].to_string()),
        None => (rest, "/".to_string()),
    };
    if auth.contains('@') {
        return Err("URLs with embedded credentials are not allowed".into());
    }
    let (host, port) = if let Some(after_open) = auth.strip_prefix('[') {
        let (ipv6, tail) = after_open
            .split_once(']')
            .ok_or_else(|| "Invalid IPv6 URL host".to_string())?;
        let port = if tail.is_empty() {
            443
        } else if let Some(p) = tail.strip_prefix(':') {
            p.parse::<u16>().map_err(|_| "Invalid URL port".to_string())?
        } else {
            return Err("Invalid IPv6 URL authority".into());
        };
        (ipv6.to_string(), port)
    } else {
        match auth.rsplit_once(':') {
            Some((h, p)) => (
                h.to_string(),
                p.parse::<u16>().map_err(|_| "Invalid URL port".to_string())?,
            ),
            None => (auth.to_string(), 443),
        }
    };
    if host.is_empty() {
        return Err("Missing URL host".into());
    }
    Ok(ParsedUrl { host, port, path })
}

fn is_safe_header(k: &str, v: &str) -> bool {
    !k.is_empty()
        && !k.chars().any(|c| c.is_control() || c == ':')
        && !v.chars().any(|c| c.is_control())
}

fn open_request(
    url: &str,
    user_agent: &str,
    extra_headers: &[(&str, &str)],
) -> Result<(Handle, Handle, Handle, u32, Option<u64>), String> {
    let parsed = parse_https_url(url)?;
    unsafe {
        let ua = HSTRING::from(user_agent);
        let session = WinHttpOpen(
            PCWSTR(ua.as_ptr()),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        );
        if session.is_null() {
            return Err("WinHttpOpen failed".into());
        }
        let session = Handle(session);
        let _ = WinHttpSetTimeouts(session.0, 15_000, 15_000, 30_000, 60_000);

        let host_w = HSTRING::from(&parsed.host);
        let conn = WinHttpConnect(session.0, PCWSTR(host_w.as_ptr()), parsed.port, 0);
        if conn.is_null() {
            return Err(format!("Could not connect to {}", parsed.host));
        }
        let conn = Handle(conn);

        let verb = HSTRING::from("GET");
        let path_w = HSTRING::from(&parsed.path);
        let req = WinHttpOpenRequest(
            conn.0,
            PCWSTR(verb.as_ptr()),
            PCWSTR(path_w.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        );
        if req.is_null() {
            return Err("WinHttpOpenRequest failed".into());
        }
        let req = Handle(req);

        // Enforce HTTPS-only redirects (never downgrade to HTTP).
        let policy = WINHTTP_OPTION_REDIRECT_POLICY_DISALLOW_HTTPS_TO_HTTP.to_ne_bytes();
        let _ = WinHttpSetOption(Some(req.0), WINHTTP_OPTION_REDIRECT_POLICY, Some(&policy));

        for (k, v) in extra_headers {
            if !is_safe_header(k, v) {
                return Err("Invalid HTTP header".into());
            }
            let hdr: Vec<u16> = format!("{k}: {v}\r\n").encode_utf16().collect();
            let _ = WinHttpAddRequestHeaders(
                req.0,
                &hdr,
                WINHTTP_ADDREQ_FLAG_ADD | WINHTTP_ADDREQ_FLAG_REPLACE,
            );
        }

        WinHttpSendRequest(req.0, None, None, 0, 0, 0)
            .map_err(|e| format!("Network request failed: {e}"))?;
        WinHttpReceiveResponse(req.0, std::ptr::null_mut())
            .map_err(|e| format!("No response from server: {e}"))?;

        let mut status: u32 = 0;
        let mut status_len = std::mem::size_of::<u32>() as u32;
        WinHttpQueryHeaders(
            req.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some(&mut status as *mut u32 as *mut c_void),
            &mut status_len,
            std::ptr::null_mut(),
        )
        .map_err(|e| format!("Could not read HTTP status: {e}"))?;

        let mut content_len: u32 = 0;
        let mut cl_size = std::mem::size_of::<u32>() as u32;
        let total = if WinHttpQueryHeaders(
            req.0,
            WINHTTP_QUERY_CONTENT_LENGTH | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some(&mut content_len as *mut u32 as *mut c_void),
            &mut cl_size,
            std::ptr::null_mut(),
        )
        .is_ok()
            && content_len > 0
        {
            Some(content_len as u64)
        } else {
            None
        };

        Ok((session, conn, req, status, total))
    }
}

/// Perform an HTTPS GET and return the response body bytes (up to `max_bytes`).
pub fn get_bytes(url: &str, user_agent: &str, headers: &[(&str, &str)], max_bytes: usize) -> Result<Vec<u8>, String> {
    let (_s, _c, req, status, _) = open_request(url, user_agent, headers)?;
    if !(200..300).contains(&status) {
        return Err(format!("HTTP error {status}"));
    }
    let mut out = Vec::new();
    let mut buf = [0u8; 16_384];
    unsafe {
        loop {
            let mut avail: u32 = 0;
            WinHttpQueryDataAvailable(req.0, &mut avail)
                .map_err(|e| format!("Read failed: {e}"))?;
            if avail == 0 {
                break;
            }
            let to_read = (avail as usize).min(buf.len()) as u32;
            let mut read: u32 = 0;
            WinHttpReadData(req.0, buf.as_mut_ptr() as *mut c_void, to_read, &mut read)
                .map_err(|e| format!("Read failed: {e}"))?;
            if read == 0 {
                break;
            }
            if out.len() + read as usize > max_bytes {
                return Err("Response exceeded maximum size".into());
            }
            out.extend_from_slice(&buf[..read as usize]);
        }
    }
    Ok(out)
}

/// Stream an HTTPS GET directly into `dest`, reporting progress `(downloaded, total)`
/// and checking `cancel` between chunks.
pub fn download_file(
    url: &str,
    dest: &Path,
    user_agent: &str,
    headers: &[(&str, &str)],
    cancel: Option<&AtomicBool>,
    mut on_progress: impl FnMut(u64, Option<u64>),
) -> Result<u64, String> {
    let (_s, _c, req, status, total) = open_request(url, user_agent, headers)?;
    if !(200..300).contains(&status) {
        return Err(format!("HTTP error {status}"));
    }
    let mut file = File::create(dest).map_err(|e| e.to_string())?;
    let mut buf = [0u8; 32_768];
    let mut written: u64 = 0;
    unsafe {
        loop {
            if cancel.is_some_and(|c| c.load(Ordering::Relaxed)) {
                drop(file);
                let _ = std::fs::remove_file(dest);
                return Err("Cancelled".into());
            }
            let mut avail: u32 = 0;
            WinHttpQueryDataAvailable(req.0, &mut avail)
                .map_err(|e| format!("Download failed: {e}"))?;
            if avail == 0 {
                break;
            }
            let to_read = (avail as usize).min(buf.len()) as u32;
            let mut read: u32 = 0;
            WinHttpReadData(req.0, buf.as_mut_ptr() as *mut c_void, to_read, &mut read)
                .map_err(|e| format!("Download failed: {e}"))?;
            if read == 0 {
                break;
            }
            file.write_all(&buf[..read as usize]).map_err(|e| e.to_string())?;
            written += read as u64;
            on_progress(written, total);
        }
    }
    file.flush().map_err(|e| e.to_string())?;
    Ok(written)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn url_parsing() {
        let u = parse_https_url("https://api.github.com/repos/swiftxzs/rotmaxxing/releases/latest#top").unwrap();
        assert_eq!(u.host, "api.github.com");
        assert_eq!(u.port, 443);
        assert_eq!(u.path, "/repos/swiftxzs/rotmaxxing/releases/latest");
        let q = parse_https_url("https://example.com?a=1#frag").unwrap();
        assert_eq!(q.host, "example.com");
        assert_eq!(q.path, "/?a=1");
        let v6 = parse_https_url("https://[::1]:8443/path").unwrap();
        assert_eq!(v6.host, "::1");
        assert_eq!(v6.port, 8443);
        assert_eq!(v6.path, "/path");
        assert!(parse_https_url("http://example.com/a").is_err());
        assert!(parse_https_url("https://evil.com\\@ok.com/a").is_err());
        assert!(parse_https_url("https://user@example.com/a").is_err());
        assert!(!is_safe_header("Referer", "https://a.com\r\nX-Injected: 1"));
    }
}
