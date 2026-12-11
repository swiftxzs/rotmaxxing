//! The two sites RotMaxxing shows, the sign-in hosts they may pop up, and the
//! ad/tracker requests it cancels.

pub struct Platform {
    pub id: &'static str,
    pub name: &'static str,
    pub home: &'static str,
    pub following: &'static str,
    pub cookie_url: &'static str,
    hosts: &'static [&'static str],
}

pub const TIKTOK: Platform = Platform {
    id: "tiktok",
    name: "TikTok",
    home: "https://www.tiktok.com/",
    following: "https://www.tiktok.com/following",
    cookie_url: "https://www.tiktok.com/",
    hosts: &["tiktok.com"],
};

pub const INSTAGRAM: Platform = Platform {
    id: "instagram",
    name: "Instagram",
    home: "https://www.instagram.com/",
    following: "https://www.instagram.com/?variant=following",
    cookie_url: "https://www.instagram.com/",
    hosts: &["instagram.com"],
};

pub const ALL: [&Platform; 2] = [&TIKTOK, &INSTAGRAM];

pub fn get(id: &str) -> Option<&'static Platform> {
    ALL.iter().copied().find(|p| p.id == id)
}

impl Platform {
    pub fn search(&self, q: &str) -> String {
        match self.id {
            "tiktok" => format!("https://www.tiktok.com/search?q={}", encode(q)),
            _ => format!("https://www.instagram.com/explore/search/keyword/?q={}", encode(q)),
        }
    }
    pub fn profile(&self, user: &str) -> String {
        match self.id {
            "tiktok" => format!("https://www.tiktok.com/@{}", encode(user)),
            _ => format!("https://www.instagram.com/{}/", encode(user)),
        }
    }
    pub fn owns(&self, url: &str) -> bool {
        host_of(url).is_some_and(|h| matches_any(&h, self.hosts))
    }
}

const AUTH_HOSTS: &[&str] = &[
    "accounts.google.com",
    "appleid.apple.com",
    "facebook.com",
    "x.com",
    "twitter.com",
];

const BLOCKED_HOSTS: &[&str] = &[
    "doubleclick.net",
    "googlesyndication.com",
    "googleadservices.com",
    "google-analytics.com",
    "googletagmanager.com",
    "analytics.tiktok.com",
    "analytics-sg.tiktok.com",
    "ads.tiktok.com",
    "business-api.tiktok.com",
    "connect.facebook.net",
    "pixel.facebook.com",
    "an.facebook.com",
];

const BLOCKED_PREFIXES: &[&str] = &[
    "https://www.instagram.com/logging_client_events",
    "https://www.instagram.com/ajax/bz",
    "https://www.facebook.com/tr/",
    "https://www.facebook.com/tr?",
];

/// WebView2 request filters: only these requests reach the blocker at all, so
/// ordinary page traffic never pays for the check.
pub fn block_filters() -> Vec<String> {
    let mut v: Vec<String> = BLOCKED_HOSTS.iter().map(|h| format!("*://*{h}/*")).collect();
    v.extend(BLOCKED_PREFIXES.iter().map(|p| format!("{p}*")));
    v
}

pub fn should_block(url: &str) -> bool {
    if BLOCKED_PREFIXES.iter().any(|p| url.starts_with(p)) {
        return true;
    }
    host_of(url).is_some_and(|h| matches_any(&h, BLOCKED_HOSTS))
}

pub fn platform_for(url: &str) -> Option<&'static Platform> {
    ALL.iter().copied().find(|p| p.owns(url))
}

pub fn is_auth(url: &str) -> bool {
    host_of(url).is_some_and(|h| matches_any(&h, AUTH_HOSTS))
}

pub fn is_web(url: &str) -> bool {
    url.starts_with("https://") || url.starts_with("http://")
}

pub fn host_of(url: &str) -> Option<String> {
    let rest = url.split_once("://")?.1;
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let auth = &rest[..end];
    let host = auth.rsplit('@').next()?.split(':').next()?;
    Some(host.to_ascii_lowercase())
}

/// The sites' own image servers: the only places in-page picture downloads may
/// come from, so a page script can't make RotMaxxing save arbitrary files.
const MEDIA_HOSTS: &[&str] = &["tiktokcdn.com", "tiktokcdn-us.com", "tiktokcdn-eu.com", "ibyteimg.com", "cdninstagram.com", "fbcdn.net"];

pub fn is_media_url(url: &str) -> bool {
    url.starts_with("https://") && host_of(url).is_some_and(|h| matches_any(&h, MEDIA_HOSTS))
}

/// A post or video page on TikTok or Instagram, which yt-dlp can download.
pub fn is_post_url(url: &str) -> bool {
    url.starts_with("https://")
        && host_of(url).is_some_and(|h| matches_any(&h, &["tiktok.com", "instagram.com"]))
        && ["/video/", "/photo/", "/p/", "/reel/", "/reels/", "/tv/"].iter().any(|p| url.contains(p))
}

fn matches_any(host: &str, list: &[&str]) -> bool {
    list.iter().any(|h| host == *h || host.ends_with(&format!(".{h}")))
}

pub fn encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn download_links() {
        assert!(is_media_url("https://p16-common-sign.tiktokcdn.com/x.jpeg?sig=1"));
        assert!(is_media_url("https://scontent-sin6-1.cdninstagram.com/v/a.jpg"));
        assert!(!is_media_url("https://evil.example/tiktokcdn.com/a.jpg"));
        assert!(!is_media_url("https://tiktokcdn.com.evil.example/a.jpg"));
        assert!(!is_media_url("http://p16.tiktokcdn.com/a.jpg"));
        assert!(is_post_url("https://www.tiktok.com/@a/video/123"));
        assert!(is_post_url("https://www.instagram.com/nasa/p/DgqSvVqn29N/"));
        assert!(!is_post_url("https://www.tiktok.com/foryou"));
        assert!(!is_post_url("https://example.com/p/x"));
    }

    #[test]
    fn hosts() {
        assert_eq!(host_of("https://www.TikTok.com/@a?x=1").as_deref(), Some("www.tiktok.com"));
        assert!(TIKTOK.owns("https://m.tiktok.com/x"));
        assert!(!TIKTOK.owns("https://tiktok.com.evil.io/"));
        assert!(should_block("https://analytics.tiktok.com/i18n/pixel"));
        assert!(should_block("https://stats.g.doubleclick.net/x"));
        assert!(!should_block("https://evil.io/?u=doubleclick.net/"));
        assert!(should_block("https://www.instagram.com/logging_client_events"));
        assert!(!should_block("https://www.instagram.com/"));
        assert!(is_auth("https://accounts.google.com/o/oauth2"));
        assert_eq!(encode("a b&c"), "a%20b%26c");
    }
}
