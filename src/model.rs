//! What the browser remembers, and the rules that need no window.

use serde::{Deserialize, Serialize};

/// Places for shortcuts on the home sky. The last one is the Add button's until it is needed.
pub const SHORTCUTS: usize = 9;
/// Most tabs at once.
pub const TABS: usize = 12;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub theme: String,
    pub search: String,
    pub blocker: bool,
    pub cookie_popups: bool,
    pub block_permissions: bool,
    pub do_not_track: bool,
    pub clean_links: bool,
    /// Seconds out of sight before a tab sleeps; 0 is never.
    pub sleep_after: u64,
    pub round: bool,
    pub motion: bool,
    pub save_memory: bool,
    pub restore_tabs: bool,
    pub clear_on_close: bool,
    pub extensions: bool,
    pub proxy_on: bool,
    pub proxy: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: "night".into(),
            search: "duckduckgo".into(),
            blocker: true,
            cookie_popups: true,
            block_permissions: true,
            do_not_track: true,
            clean_links: true,
            sleep_after: 30,
            round: true,
            motion: true,
            save_memory: true,
            restore_tabs: false,
            clear_on_close: false,
            extensions: false,
            proxy_on: false,
            proxy: String::new(),
        }
    }
}

pub const THEMES: [&str; 6] = ["night", "aurora", "sea", "sunset", "fireflies", "blossom"];
pub const ENGINES: [(&str, &str); 5] = [
    ("duckduckgo", "https://duckduckgo.com/?q="),
    ("brave", "https://search.brave.com/search?q="),
    ("startpage", "https://www.startpage.com/do/search?q="),
    ("google", "https://www.google.com/search?q="),
    ("bing", "https://www.bing.com/search?q="),
];

impl Settings {
    /// Changes one setting by name. Unknown names and values are ignored.
    pub fn set(&mut self, name: &str, value: &str) {
        let flag = match name {
            "blocker" => &mut self.blocker,
            "cookie_popups" => &mut self.cookie_popups,
            "block_permissions" => &mut self.block_permissions,
            "do_not_track" => &mut self.do_not_track,
            "clean_links" => &mut self.clean_links,
            "round" => &mut self.round,
            "motion" => &mut self.motion,
            "save_memory" => &mut self.save_memory,
            "restore_tabs" => &mut self.restore_tabs,
            "clear_on_close" => &mut self.clear_on_close,
            "extensions" => &mut self.extensions,
            "proxy_on" => {
                // Never "on" with nowhere to go: that would connect directly.
                self.proxy_on = value == "true" && proxy_argument(&self.proxy).is_some();
                return;
            }
            "theme" => {
                if THEMES.contains(&value) {
                    self.theme = value.into();
                }
                return;
            }
            "search" => {
                if ENGINES.iter().any(|e| e.0 == value) {
                    self.search = value.into();
                }
                return;
            }
            "sleep_after" => {
                if let Ok(seconds) = value.parse() {
                    self.sleep_after = seconds;
                }
                return;
            }
            "proxy" => {
                if value.is_empty() || proxy_argument(value).is_some() {
                    self.proxy = value.trim().into();
                    self.proxy_on &= !self.proxy.is_empty();
                }
                return;
            }
            _ => return,
        };
        *flag = value == "true";
    }
}

/// The proxy as Chromium takes it, or `None` for text that is not `host:port`. Anything else
/// could smuggle further switches into the browser's command line.
pub fn proxy_argument(text: &str) -> Option<String> {
    let text = text.trim();
    let (scheme, rest) = text.split_once("://").unwrap_or(("http", text));
    if !["http", "https", "socks5"].contains(&scheme) {
        return None;
    }
    let (host, port) = rest.rsplit_once(':')?;
    let host_ok = !host.is_empty()
        && host
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b".-[]:".contains(&b));
    let port: u16 = port.parse().ok()?;
    (host_ok && port > 0).then(|| format!("{scheme}://{host}:{port}"))
}

pub fn is_web(url: &str) -> bool {
    url.starts_with("http://") || url.starts_with("https://")
}

/// What was typed, as an address or as a search with the chosen engine.
pub fn to_url(typed: &str, engine: &str) -> String {
    let typed = typed.trim();
    let lower = typed.to_ascii_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") {
        return typed.to_string();
    }
    if lower.starts_with("chrome-extension://") || lower.starts_with("file://") {
        return typed.to_string();
    }
    let host = typed.split(['/', '?', '#']).next().unwrap_or_default();
    let name = host.split(':').next().unwrap_or_default();
    if !typed.contains(char::is_whitespace) && (name.contains('.') || name == "localhost") {
        return format!("https://{typed}");
    }
    let base = ENGINES
        .iter()
        .find(|e| e.0 == engine)
        .unwrap_or(&ENGINES[0])
        .1;
    let mut out = base.to_string();
    for byte in typed.bytes() {
        match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' => out.push(byte.into()),
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

/// The address without the parts that only say who clicked it. `None` if there were none.
pub fn clean_link(url: &str) -> Option<String> {
    const TRACKERS: [&str; 14] = [
        "fbclid", "gclid", "dclid", "msclkid", "yclid", "twclid", "ttclid", "igshid", "mc_eid",
        "mc_cid", "_hsenc", "_hsmi", "wbraid", "gbraid",
    ];
    if !is_web(url) {
        return None;
    }
    let (url, fragment) = match url.split_once('#') {
        Some((u, f)) => (u, Some(f)),
        None => (url, None),
    };
    let (base, query) = url.split_once('?')?;
    let kept: Vec<&str> = query
        .split('&')
        .filter(|part| {
            let key = part.split('=').next().unwrap_or_default();
            !(key.starts_with("utm_") || TRACKERS.contains(&key))
        })
        .collect();
    if kept.len() == query.split('&').count() {
        return None;
    }
    let mut out = base.to_string();
    if !kept.is_empty() {
        out.push('?');
        out.push_str(&kept.join("&"));
    }
    if let Some(f) = fragment {
        out.push('#');
        out.push_str(f);
    }
    Some(out)
}

/// The clean address to load in place of a navigation to `url`, if it should be replaced.
/// Left alone: redirects (the site would add the parts again, for ever), navigations that
/// send a form (loading anew would lose it), and an address that was just cleaned to the
/// same result.
pub fn to_clean(url: &str, redirected: bool, has_body: bool, last: &str) -> Option<String> {
    if redirected || has_body {
        return None;
    }
    clean_link(url).filter(|clean| clean != last)
}

/// What to do with a window a page asks for.
#[derive(Debug, PartialEq)]
pub enum NewWindow {
    /// Open it as a tab.
    Tab,
    /// Hand it to Windows, which asks the person first (roblox-player:, mailto:).
    Program,
    Refuse,
}

/// Only a person's click opens anything.
pub fn new_window(url: &str, clicked: bool) -> NewWindow {
    let scheme = url.split_once(':').map_or("", |s| s.0).to_ascii_lowercase();
    match scheme.as_str() {
        _ if !clicked => NewWindow::Refuse,
        "" if url.is_empty() => NewWindow::Tab,
        "http" | "https" | "about" | "blob" => NewWindow::Tab,
        "" | "data" | "file" | "javascript" | "edge" | "chrome" | "view-source" => {
            NewWindow::Refuse
        }
        _ => NewWindow::Program,
    }
}

/// What is kept between starts.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Saved {
    pub settings: Settings,
    /// Addresses of the shortcuts, in the order of their places.
    pub shortcuts: Vec<String>,
    /// Open pages, kept only when the person asked for that.
    pub tabs: Vec<String>,
}

impl Default for Saved {
    fn default() -> Self {
        Self {
            settings: Settings::default(),
            shortcuts: [
                "youtube.com",
                "tiktok.com",
                "instagram.com",
                "roblox.com",
                "wikipedia.org",
            ]
            .map(String::from)
            .to_vec(),
            tabs: Vec::new(),
        }
    }
}

impl Saved {
    pub fn add_shortcut(&mut self, typed: &str) {
        let mut rest = typed.trim();
        for prefix in ["https://", "http://", "www."] {
            if rest
                .get(..prefix.len())
                .is_some_and(|start| start.eq_ignore_ascii_case(prefix))
            {
                rest = &rest[prefix.len()..];
            }
        }
        let rest = rest.trim_end_matches('/');
        if rest.contains(char::is_whitespace) || rest.len() > 80 {
            return;
        }
        // Only the host ignores case; a path such as a video's does not.
        let (host, path) = rest.split_at(rest.find(['/', '?', '#']).unwrap_or(rest.len()));
        let host = host.to_ascii_lowercase();
        let (name, port) = host
            .split_once(':')
            .map_or((host.as_str(), None), |(n, p)| (n, Some(p)));
        // Not an address: another scheme, a name before an `@`, or nothing at all.
        if name.is_empty()
            || name.contains(['@', '\\'])
            || port.is_some_and(|p| p.parse::<u16>().is_err())
        {
            return;
        }
        let ending = if name.contains('.') || name == "localhost" {
            ""
        } else {
            ".com"
        };
        let port = port.map(|p| format!(":{p}")).unwrap_or_default();
        let site = format!("{name}{ending}{port}{path}");
        if self.shortcuts.len() < SHORTCUTS && !self.shortcuts.contains(&site) {
            self.shortcuts.push(site);
        }
    }

    pub fn remove_shortcut(&mut self, site: &str) {
        self.shortcuts.retain(|s| s != site);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_and_searches() {
        assert_eq!(
            to_url("roblox.com/home", "brave"),
            "https://roblox.com/home"
        );
        assert_eq!(
            to_url("a b&c", "nothing"),
            "https://duckduckgo.com/?q=a+b%26c"
        );
        assert!(to_url("javascript:alert(1)", "bing").starts_with("https://www.bing.com/"));
    }

    #[test]
    fn a_proxy_cannot_add_switches() {
        assert_eq!(proxy_argument("1.2.3.4:80").unwrap(), "http://1.2.3.4:80");
        assert_eq!(
            proxy_argument("socks5://localhost:1080").unwrap(),
            "socks5://localhost:1080"
        );
        for bad in [
            "a:1 --no-sandbox",
            "ftp://a:1",
            "a",
            "a:0",
            "a\":1",
            "--x:1",
        ] {
            assert!(
                proxy_argument(bad).is_none_or(|p| !p.contains(' ')),
                "{bad}"
            );
        }
        assert!(proxy_argument("a:1 --no-sandbox").is_none());
    }

    #[test]
    fn links_lose_only_their_trackers() {
        assert_eq!(
            clean_link("https://a.b/?q=1&utm_source=x&fbclid=2#top").unwrap(),
            "https://a.b/?q=1#top"
        );
        assert_eq!(clean_link("https://a.b/?gclid=2").unwrap(), "https://a.b/");
        assert_eq!(clean_link("https://a.b/?q=1"), None);
    }

    #[test]
    fn nine_shortcuts_at_most_and_none_twice() {
        let mut saved = Saved::default();
        saved.add_shortcut("https://www.Reddit.com/");
        saved.add_shortcut("reddit");
        assert_eq!(saved.shortcuts.len(), 6);
        for i in 0..9 {
            saved.add_shortcut(&format!("s{i}.org"));
        }
        assert_eq!(saved.shortcuts.len(), SHORTCUTS);
        saved.remove_shortcut("reddit.com");
        assert_eq!(saved.shortcuts.len(), SHORTCUTS - 1);
    }

    #[test]
    fn old_or_broken_files_fall_back() {
        let saved: Saved = serde_json::from_str("{\"settings\":{\"theme\":\"sea\"}}").unwrap();
        assert_eq!(saved.settings.theme, "sea");
        assert!(saved.settings.blocker);
        let mut s = saved.settings;
        s.set("theme", "<script>");
        s.set("blocker", "false");
        assert_eq!((s.theme.as_str(), s.blocker), ("sea", false));
    }

    #[test]
    fn links_are_cleaned_only_when_safe() {
        let url = "https://a.example/x?utm_source=q&id=1";
        let clean = "https://a.example/x?id=1";
        assert_eq!(to_clean(url, false, false, "").as_deref(), Some(clean));
        assert_eq!(to_clean(url, true, false, ""), None);
        assert_eq!(to_clean(url, false, true, ""), None);
        assert_eq!(to_clean(url, false, false, clean), None);
    }

    #[test]
    fn windows_need_a_click() {
        assert_eq!(new_window("https://a.example", false), NewWindow::Refuse);
        assert_eq!(new_window("https://a.example", true), NewWindow::Tab);
        assert_eq!(new_window("about:blank", true), NewWindow::Tab);
        assert_eq!(new_window("", true), NewWindow::Tab);
        assert_eq!(
            new_window("roblox-player:1+launch", true),
            NewWindow::Program
        );
        assert_eq!(new_window("mailto:a@b.example", true), NewWindow::Program);
        assert_eq!(new_window("file:///c:/x", true), NewWindow::Refuse);
        assert_eq!(new_window("javascript:alert(1)", true), NewWindow::Refuse);
    }

    #[test]
    fn a_proxy_without_an_address_stays_off() {
        let mut s = Settings::default();
        s.set("proxy_on", "true");
        assert!(!s.proxy_on);
        s.set("proxy", "localhost:8080");
        s.set("proxy_on", "true");
        assert!(s.proxy_on);
        s.set("proxy", "");
        assert!(!s.proxy_on);
    }

    #[test]
    fn a_shortcut_is_an_address() {
        let mut saved = Saved {
            shortcuts: Vec::new(),
            ..Saved::default()
        };
        for bad in [
            "",
            "   ",
            "https://",
            "www.",
            "/path",
            "?q",
            "javascript:alert(1)",
            "file:///C:/secret",
            "data:text/html,x",
            "me@evil.example",
            "a b",
            "\\\\server\\share",
        ] {
            saved.add_shortcut(bad);
            assert!(saved.shortcuts.is_empty(), "{bad:?}: {:?}", saved.shortcuts);
        }
        saved.add_shortcut("HTTPS://WWW.YouTube.com/watch?v=AbC");
        saved.add_shortcut("Reddit/r/Rust");
        saved.add_shortcut("localhost:3000");
        saved.add_shortcut("éàü.example/@Ñ");
        assert_eq!(
            saved.shortcuts,
            [
                "youtube.com/watch?v=AbC",
                "reddit.com/r/Rust",
                "localhost:3000",
                "éàü.example/@Ñ"
            ]
        );
    }

    #[test]
    fn hostile_text_does_not_panic() {
        for text in [
            "é",
            "://",
            "?",
            "#",
            "&=&=",
            "http://?#",
            "[",
            "::::",
            "\0",
            "𝔘𝔫𝔦.𝔠𝔬𝔡𝔢",
        ] {
            let _ = (to_url(text, text), clean_link(text), proxy_argument(text));
            let mut saved = Saved::default();
            saved.add_shortcut(text);
            saved.settings.set(text, text);
        }
        let huge = "a?utm_x=1&".repeat(100_000);
        let _ = clean_link(&format!("https://{huge}"));
        let _ = to_url(&huge, "bing");
    }
}
