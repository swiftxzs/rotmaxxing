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
    hosts: &["instagram.com", "instagr.am"],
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

/// Ad networks, trackers and the sites' own analytics hosts: every request to
/// them (and their subdomains) is cancelled.
const BLOCKED_HOSTS: &[&str] = &[
    // Google ads and analytics
    "doubleclick.net",
    "googlesyndication.com",
    "googleadservices.com",
    "google-analytics.com",
    "googletagmanager.com",
    "googletagservices.com",
    "adservice.google.com",
    // TikTok ads, pixel and analytics
    "analytics.tiktok.com",
    "analytics-sg.tiktok.com",
    "ads.tiktok.com",
    "business-api.tiktok.com",
    "log.byteoversea.com",
    "log.tiktokv.com",
    "log.tiktokv.us",
    // Meta pixel, audience network and ads
    "connect.facebook.net",
    "pixel.facebook.com",
    "an.facebook.com",
    "an.instagram.com",
    // Common third-party ad and tracking networks
    "scorecardresearch.com",
    "adnxs.com",
    "amazon-adsystem.com",
    "criteo.com",
    "criteo.net",
    "taboola.com",
    "outbrain.com",
    "branch.io",
    "app-measurement.com",
    "hotjar.com",
    "segment.io",
    "mixpanel.com",
    "sentry.io",
];

/// TikTok's telemetry servers come in numbered and regional variants
/// (mcs-sg.tiktokv.com, mon16-normal-useast5.tiktokv.us, ...): the first
/// part of the host name, followed by nothing, a digit or a dash.
const BLOCKED_HOST_PATTERNS: &[(&str, &[&str])] = &[
    // Event logging (every view, scroll and tap), and performance monitoring.
    ("mcs", &["tiktokv.com", "tiktokv.us", "tiktokv.eu", "tiktokw.us", "tiktokw.eu"]),
    ("mon", &["tiktokv.com", "tiktokv.us", "tiktokv.eu", "tiktokw.us", "tiktokw.eu"]),
    ("log", &["tiktokv.com", "tiktokv.us", "tiktokv.eu", "tiktokw.us", "byteoversea.com"]),
];

const BLOCKED_PREFIXES: &[&str] = &[
    // Instagram's own event logging and metrics beacons
    "https://www.instagram.com/logging_client_events",
    "https://www.instagram.com/ajax/bz",
    "https://www.instagram.com/ajax/qm/",
    "https://www.instagram.com/api/v1/web/logging",
    "https://graph.instagram.com/logging_client_events",
    // Instagram telling Facebook who is signed in
    "https://www.facebook.com/ig_xsite_user_info",
    // Meta pixel
    "https://www.facebook.com/tr/",
    "https://www.facebook.com/tr?",
];

/// WebView2 request filters: only these requests reach the blocker at all, so
/// ordinary page traffic never pays for the check.
pub fn block_filters() -> Vec<String> {
    let mut v: Vec<String> = BLOCKED_HOSTS.iter().map(|h| format!("*://*{h}/*")).collect();
    for (first, domains) in BLOCKED_HOST_PATTERNS {
        v.extend(domains.iter().map(|d| format!("*://{first}*.{d}/*")));
    }
    v.extend(BLOCKED_PREFIXES.iter().map(|p| format!("{p}*")));
    v
}

fn matches_pattern(host: &str) -> bool {
    BLOCKED_HOST_PATTERNS.iter().any(|(first, domains)| {
        let label = host.split('.').next().unwrap_or("");
        let rest = &host[label.len()..];
        label.strip_prefix(first).is_some_and(|tail| tail.is_empty() || tail.starts_with(|c: char| c == '-' || c.is_ascii_digit()))
            && domains.iter().any(|d| rest.strip_prefix('.') == Some(*d))
    })
}

pub fn should_block(url: &str) -> bool {
    if BLOCKED_PREFIXES.iter().any(|p| url.starts_with(p)) {
        return true;
    }
    host_of(url).is_some_and(|h| matches_any(&h, BLOCKED_HOSTS) || matches_pattern(&h))
}

pub fn platform_for(url: &str) -> Option<&'static Platform> {
    ALL.iter().copied().find(|p| p.owns(url))
}

pub fn is_auth(url: &str) -> bool {
    host_of(url).is_some_and(|h| matches_any(&h, AUTH_HOSTS))
}

pub fn is_web(url: &str) -> bool {
    (url.starts_with("https://") || url.starts_with("http://"))
        && !url.chars().any(|c| c.is_control() || c.is_whitespace())
}

pub fn host_of(url: &str) -> Option<String> {
    if url.chars().any(|c| c.is_control()) {
        return None;
    }
    let rest = url.split_once("://")?.1;
    let end = rest.find(['/', '\\', '?', '#']).unwrap_or(rest.len());
    let auth = &rest[..end];
    if auth.is_empty() {
        return None;
    }
    let host_port = auth.rsplit('@').next()?;
    let host = if let Some(inner) = host_port.strip_prefix('[') {
        inner.split(']').next()?
    } else {
        host_port.split(':').next()?
    };
    (!host.is_empty()).then(|| host.to_ascii_lowercase())
}

fn has_userinfo_or_backslash_authority(url: &str) -> bool {
    let Some((_, rest)) = url.split_once("://") else { return true };
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let auth = &rest[..end];
    auth.contains('@') || auth.contains('\\')
}

/// The sites' own image servers: the only places in-page picture downloads may
/// come from, so a page script can't make RotMaxxing save arbitrary files.
const MEDIA_HOSTS: &[&str] = &[
    "tiktokcdn.com",
    "tiktokcdn-us.com",
    "tiktokcdn-eu.com",
    "tiktokcdn-in.com",
    "ibyteimg.com",
    "byteimg.com",
    "muscdn.com",
    "cdninstagram.com",
    "fbcdn.net",
];

pub fn is_media_url(url: &str) -> bool {
    url.starts_with("https://")
        && is_web(url)
        && !has_userinfo_or_backslash_authority(url)
        && host_of(url).is_some_and(|h| matches_any(&h, MEDIA_HOSTS))
}

/// A post or video page on TikTok or Instagram, which yt-dlp can download.
pub fn is_post_url(url: &str) -> bool {
    url.starts_with("https://")
        && is_web(url)
        && !has_userinfo_or_backslash_authority(url)
        && host_of(url).is_some_and(|h| matches_any(&h, &["tiktok.com", "instagram.com", "instagr.am"]))
        && ["/video/", "/photo/", "/story/", "/p/", "/reel/", "/reels/", "/tv/", "/stories/"]
            .iter()
            .any(|p| url.contains(p))
}

fn matches_any(host: &str, list: &[&str]) -> bool {
    list.iter().any(|h| host.strip_suffix(*h).is_some_and(|prefix| prefix.is_empty() || prefix.ends_with('.')))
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
    fn blocking() {
        for u in ["https://mcs-sg.tiktokv.com/v1/list", "https://mon.tiktokv.com/monitor_web/settings", "https://mon16-normal-useast5.tiktokv.us/x",
                  "https://www.instagram.com/ajax/qm/?x=1", "https://analytics.tiktok.com/i18n/pixel/events.js", "https://www.facebook.com/ig_xsite_user_info/"] {
            assert!(should_block(u), "{u}");
        }
        for u in ["https://www.tiktok.com/api/recommend/item_list/", "https://mssdk-sg.tiktok.com/web/resource", "https://v16-webapp.tiktok.com/x/video",
                  "https://money.tiktokv.com/x", "https://www.instagram.com/api/graphql", "https://monitor.example.com/"] {
            assert!(!should_block(u), "{u}");
        }
    }

    #[test]
    fn download_links() {
        assert!(is_media_url("https://p16-common-sign.tiktokcdn.com/x.jpeg?sig=1"));
        assert!(is_media_url("https://scontent-sin6-1.cdninstagram.com/v/a.jpg"));
        assert!(!is_media_url("https://evil.example/tiktokcdn.com/a.jpg"));
        assert!(!is_media_url("https://tiktokcdn.com.evil.example/a.jpg"));
        assert!(!is_media_url("http://p16.tiktokcdn.com/a.jpg"));
        assert!(!is_media_url("https://evil.com\\@p16.tiktokcdn.com/a.jpg"));
        assert!(!is_media_url("https://user@p16.tiktokcdn.com/a.jpg"));
        assert!(!is_media_url("https://p16.tiktokcdn.com/a.jpg\r\nX-Test: 1"));
        assert!(is_post_url("https://www.tiktok.com/@a/video/123"));
        assert!(is_post_url("https://www.instagram.com/nasa/p/DgqSvVqn29N/"));
        assert!(is_post_url("https://instagr.am/p/DgqSvVqn29N/"));
        assert!(!is_post_url("https://evil.com\\@www.tiktok.com/@a/video/123"));
        assert!(!is_post_url("https://www.tiktok.com/foryou"));
        assert!(!is_post_url("https://example.com/p/x"));
    }

    #[test]
    fn hosts() {
        assert_eq!(host_of("https://www.TikTok.com/@a?x=1").as_deref(), Some("www.tiktok.com"));
        assert_eq!(host_of("https://evil.com\\@p16.tiktokcdn.com/a.jpg").as_deref(), Some("evil.com"));
        assert!(INSTAGRAM.owns("https://instagr.am/p/abc/"));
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
