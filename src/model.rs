//! What the browser remembers, and the rules that need no window.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::lang;
use crate::translate;

/// Places for shortcuts on the home sky. The last one is the Add button's until it is needed.
pub const SHORTCUTS: usize = 9;
/// The planet looks a shortcut can be given; ui/index.html draws them.
pub const PLANETS: [&str; 9] = [
    "mercury", "venus", "earth", "mars", "jupiter", "saturn", "uranus", "neptune", "pluto",
];
/// Most tabs at once.
pub const TABS: usize = 12;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub theme: String,
    pub search: String,
    /// Ask the search engine what it thinks is being typed.
    pub suggestions: bool,
    /// The language pages are translated into; empty for the browser's own.
    pub translate_to: String,
    /// The ad blocker. `trackers` is the tracker blocker.
    pub blocker: bool,
    /// `None` in a file of before there were two switches, until [`Settings::upgrade`].
    pub trackers: Option<bool>,
    pub cookie_popups: bool,
    pub block_permissions: bool,
    /// The engine's own blocking of trackers at its strictest. It works even with our
    /// blocker off.
    pub strict_tracking: bool,
    pub do_not_track: bool,
    pub clean_links: bool,
    /// Which browser's arrangement the tabs, bars and buttons have: one of [`LAYOUTS`].
    pub layout: String,
    /// Tabs down the left side instead of along the top.
    pub vertical_tabs: bool,
    /// The engine darkens bright websites; takes a restart.
    pub dark_pages: bool,
    /// Websites are asked for their dark look, which many have.
    pub dark_sites: bool,
    /// Ask GitHub at start whether a newer version is out.
    pub update_check: bool,
    /// Language of the browser's own screens: a code of [`lang::LANGUAGES`].
    pub language: String,
    /// Seconds out of sight before a tab sleeps; 0 is never.
    pub sleep_after: u64,
    /// Seconds out of sight before a sleeping tab is closed, to load again when picked; 0 is
    /// never.
    pub close_after: u64,
    /// Roundness of the corners, in pixels.
    pub corners: u32,
    /// Size of the planets, in percent.
    pub planet_size: u32,
    /// Sizes of the address bar and of the tabs, in percent: two settings of their own.
    pub bar_size: u32,
    pub tab_size: u32,
    /// The colours of the theme "custom" that were chosen, by their names in [`COLOURS`].
    pub custom: BTreeMap<String, String>,
    /// The highlight colour as `#rrggbb`; empty for the theme's own.
    pub accent: String,
    /// Sky and bar colour of the theme "own".
    pub own_sky: String,
    pub own_bar: String,
    pub stars: bool,
    pub shooting_star: bool,
    /// Blue and orange instead of red and green, with marks besides the colour.
    pub colorblind: bool,
    /// The skies as they were before they were redrawn.
    pub og_themes: bool,
    /// Which of [`APP_ICONS`] the window, the taskbar and the shortcuts show.
    pub app_icon: String,
    /// The planets as they were drawn before.
    pub og_planets: bool,
    pub clock: bool,
    pub motion: bool,
    /// Tabs of one site share a few processes: less memory while many tabs are awake, more
    /// once they sleep (docs/ram.md). Takes a restart.
    pub share_processes: bool,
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
            search: "google".into(),
            suggestions: true,
            translate_to: String::new(),
            blocker: true,
            trackers: None,
            cookie_popups: true,
            block_permissions: true,
            strict_tracking: true,
            do_not_track: true,
            clean_links: true,
            layout: "featherfall".into(),
            vertical_tabs: false,
            dark_pages: false,
            dark_sites: true,
            update_check: true,
            language: "en".into(),
            sleep_after: 30,
            close_after: 300,
            corners: 32,
            planet_size: 100,
            bar_size: 100,
            tab_size: 100,
            custom: BTreeMap::new(),
            accent: String::new(),
            own_sky: "#0d1130".into(),
            own_bar: "#20265a".into(),
            stars: true,
            shooting_star: true,
            colorblind: false,
            og_themes: false,
            app_icon: "now".into(),
            og_planets: false,
            clock: false,
            motion: true,
            share_processes: false,
            restore_tabs: false,
            clear_on_close: false,
            extensions: false,
            proxy_on: false,
            proxy: String::new(),
        }
    }
}

/// The icons the program carries, in the order build.rs packs them.
pub const APP_ICONS: [&str; 7] = ["now", "moon", "ring", "comet", "cloud", "aurora", "sunset"];

/// The resource number of a chosen icon.
pub fn icon_resource(name: &str) -> u16 {
    (1..)
        .zip(APP_ICONS)
        .find(|(_, icon)| *icon == name)
        .map_or(1, |(number, _)| number)
}

pub const THEMES: [&str; 8] = [
    "night",
    "aurora",
    "sea",
    "sunset",
    "fireflies",
    "blossom",
    "own",
    "custom",
];
/// What the theme "custom" gives a colour of its own; ui/index.html says what each is.
pub const COLOURS: [&str; 32] = [
    "sky",
    "home_text",
    "cloud",
    "cloud_text",
    "bar",
    "bar_text",
    "icon",
    "field",
    "field_text",
    "hover",
    "bar_edge",
    "tab",
    "tab_text",
    "tab_on",
    "tab_on_text",
    "accent",
    "accent_text",
    "button",
    "button_text",
    "menu",
    "menu_text",
    "menu_soft_text",
    "menu_hover",
    "menu_line",
    "page",
    "card",
    "page_text",
    "page_soft_text",
    "page_line",
    "control_edge",
    "nav",
    "nav_text",
];
pub const LAYOUTS: [&str; 7] = [
    "featherfall",
    "chrome",
    "edge",
    "firefox",
    "brave",
    "opera",
    "operagx",
];
pub const CORNERS: std::ops::RangeInclusive<u32> = 0..=32;
pub const PLANET_SIZE: std::ops::RangeInclusive<u32> = 70..=130;
/// Of the address bar and of the tabs, in steps of five.
pub const BAR_SIZE: std::ops::RangeInclusive<u32> = 80..=150;
/// Longest name a shortcut can be given, in characters.
const NAME: usize = 24;

fn is_colour(text: &str) -> bool {
    text.len() == 7 && text.starts_with('#') && text[1..].bytes().all(|b| b.is_ascii_hexdigit())
}
/// The first is the one a fresh install has, and the one an unknown name gets.
pub const ENGINES: [(&str, &str); 5] = [
    ("google", "https://www.google.com/search?q="),
    ("duckduckgo", "https://duckduckgo.com/?q="),
    ("brave", "https://search.brave.com/search?q="),
    ("startpage", "https://www.startpage.com/do/search?q="),
    ("bing", "https://www.bing.com/search?q="),
];

impl Settings {
    /// Which of the open addresses are written down for the next start. None when everything
    /// is to be forgotten on close, whatever "reopen tabs" says. `updating` keeps them for the
    /// start that follows an update.
    pub fn tabs_to_keep<'a>(
        &self,
        open: impl Iterator<Item = &'a str>,
        updating: bool,
    ) -> Vec<String> {
        if !(self.restore_tabs || updating) || self.clear_on_close {
            return Vec::new();
        }
        open.filter(|url| is_web(url)).map(String::from).collect()
    }

    /// The language a page is to be translated into.
    pub fn translation(&self) -> &str {
        if self.translate_to.is_empty() {
            // Google knows Portuguese by its short name.
            if self.language == "pt-BR" {
                "pt"
            } else {
                &self.language
            }
        } else {
            &self.translate_to
        }
    }

    /// Fills what an older settings file does not say.
    pub fn upgrade(&mut self) {
        self.trackers.get_or_insert(self.blocker);
    }

    /// The settings as a first start has them.
    pub fn defaults() -> Self {
        let mut settings = Self {
            language: lang::system().into(),
            ..Self::default()
        };
        settings.upgrade();
        settings
    }

    /// The sky colour the person chose, for the theme that has one.
    pub fn chosen_sky(&self) -> &str {
        if self.theme == "custom" {
            self.custom.get("sky").map_or("", String::as_str)
        } else {
            &self.own_sky
        }
    }

    /// Puts one setting back as a first start has it. Unknown names are ignored.
    pub fn reset(&mut self, name: &str) {
        if let Some(colour) = name.strip_prefix("custom.") {
            self.custom.remove(colour);
            return;
        }
        use serde_json::{Value, from_value, to_value};
        let (Ok(Value::Object(mut now)), Ok(Value::Object(mut first))) =
            (to_value(&*self), to_value(Self::defaults()))
        else {
            return;
        };
        let Some(value) = first.remove(name) else {
            return;
        };
        now.insert(name.into(), value);
        if let Ok(changed) = from_value::<Self>(now.into()) {
            *self = changed;
            // Never "on" with nowhere to go.
            self.proxy_on &= !self.proxy.is_empty();
        }
    }

    /// Changes one setting by name. Unknown names and values are ignored.
    pub fn set(&mut self, name: &str, value: &str) {
        if let Some(colour) = name.strip_prefix("custom.") {
            if COLOURS.contains(&colour) && is_colour(value) {
                self.custom.insert(colour.into(), value.into());
            } else if value.is_empty() {
                self.custom.remove(colour);
            }
            return;
        }
        let flag = match name {
            "blocker" => &mut self.blocker,
            "trackers" => self.trackers.get_or_insert(false),
            "cookie_popups" => &mut self.cookie_popups,
            "block_permissions" => &mut self.block_permissions,
            "strict_tracking" => &mut self.strict_tracking,
            "do_not_track" => &mut self.do_not_track,
            "clean_links" => &mut self.clean_links,
            "vertical_tabs" => &mut self.vertical_tabs,
            "dark_pages" => &mut self.dark_pages,
            "dark_sites" => &mut self.dark_sites,
            "update_check" => &mut self.update_check,
            "suggestions" => &mut self.suggestions,
            "translate_to" => {
                if value.is_empty() || translate::LANGUAGES.iter().any(|l| l.0 == value) {
                    self.translate_to = value.into();
                }
                return;
            }
            "language" => {
                if lang::is(value) {
                    self.language = value.into();
                }
                return;
            }
            "stars" => &mut self.stars,
            "colorblind" => &mut self.colorblind,
            "shooting_star" => &mut self.shooting_star,
            "og_themes" => &mut self.og_themes,
            "og_planets" => &mut self.og_planets,
            "clock" => &mut self.clock,
            "corners" | "planet_size" => {
                let (field, range) = if name == "corners" {
                    (&mut self.corners, CORNERS)
                } else {
                    (&mut self.planet_size, PLANET_SIZE)
                };
                if let Ok(number) = value.parse::<u32>() {
                    *field = number.clamp(*range.start(), *range.end());
                }
                return;
            }
            "bar_size" | "tab_size" => {
                let field = if name == "bar_size" {
                    &mut self.bar_size
                } else {
                    &mut self.tab_size
                };
                if let Ok(number) = value.parse::<u32>() {
                    let number = number.clamp(*BAR_SIZE.start(), *BAR_SIZE.end());
                    *field = (number + 2) / 5 * 5;
                }
                return;
            }
            // All the colours at once: a ready-made set, or a settings file's.
            "custom" => {
                if let Ok(chosen) = serde_json::from_str::<BTreeMap<String, String>>(value) {
                    self.custom.clear();
                    for (name, value) in chosen {
                        self.set(&format!("custom.{name}"), &value);
                    }
                }
                return;
            }
            "accent" => {
                if value.is_empty() || is_colour(value) {
                    self.accent = value.into();
                }
                return;
            }
            "own_sky" | "own_bar" => {
                if is_colour(value) {
                    let field = if name == "own_sky" {
                        &mut self.own_sky
                    } else {
                        &mut self.own_bar
                    };
                    *field = value.into();
                }
                return;
            }
            "motion" => &mut self.motion,
            "share_processes" => &mut self.share_processes,
            "restore_tabs" => &mut self.restore_tabs,
            "clear_on_close" => &mut self.clear_on_close,
            "extensions" => &mut self.extensions,
            "proxy_on" => {
                // Never "on" with nowhere to go: that would connect directly.
                self.proxy_on = value == "true" && proxy_argument(&self.proxy).is_some();
                return;
            }
            "app_icon" => {
                if APP_ICONS.contains(&value) {
                    self.app_icon = value.into();
                }
                return;
            }
            "layout" => {
                if LAYOUTS.contains(&value) {
                    self.layout = value.into();
                }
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
            "close_after" => {
                if let Ok(seconds) = value.parse() {
                    self.close_after = seconds;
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
    search_url(typed, engine)
}

/// A search for `text` with the chosen engine, whatever the text looks like.
pub fn search_url(text: &str, engine: &str) -> String {
    format!("{}{}", search_base(engine), encode(text.trim()))
}

pub fn search_base(engine: &str) -> &'static str {
    ENGINES
        .iter()
        .find(|e| e.0 == engine)
        .unwrap_or(&ENGINES[0])
        .1
}

/// Text as a part of an address.
pub fn encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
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
/// The default is a fresh install: no shortcuts yet.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Saved {
    pub settings: Settings,
    /// Addresses of the shortcuts, in the order of their places.
    pub shortcuts: Vec<String>,
    /// Names the person gave to shortcuts, by address.
    pub names: BTreeMap<String, String>,
    /// Planet looks the person chose for shortcuts, by address; the others are automatic.
    pub planets: BTreeMap<String, String>,
    /// Open pages, kept only when the person asked for that.
    pub tabs: Vec<String>,
    /// Pages of pinned tabs: they are there again at the next start.
    pub pinned: Vec<String>,
}

/// What a fresh install had before it started with an empty home screen and Google. A profile
/// from then whose file does not say keeps these.
const SHORTCUTS_BEFORE: [&str; 5] = [
    "youtube.com",
    "tiktok.com",
    "instagram.com",
    "roblox.com",
    "wikipedia.org",
];
const SEARCH_BEFORE: &str = "duckduckgo";

/// The saved file of an earlier run: what it does not say is as it was then, not as a fresh
/// install has it.
pub struct Kept(pub Saved);

impl<'de> Deserialize<'de> for Kept {
    fn deserialize<D: serde::Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        use serde_json::{Map, Value, json};
        let mut file = Map::<String, Value>::deserialize(from)?;
        file.entry("shortcuts")
            .or_insert_with(|| json!(SHORTCUTS_BEFORE));
        if let Some(settings) = file
            .entry("settings")
            .or_insert_with(|| json!({}))
            .as_object_mut()
        {
            settings.entry("search").or_insert(SEARCH_BEFORE.into());
        }
        Saved::deserialize(Value::Object(file))
            .map(Kept)
            .map_err(serde::de::Error::custom)
    }
}

impl Saved {
    /// What a start begins with: the file as it was `read`, or, without one that can be read,
    /// the defaults of then or of now, by whether the browser was `used` before.
    pub fn at_start(read: Option<Kept>, used: bool) -> Self {
        match read {
            Some(kept) => kept.0,
            None if used => {
                serde_json::from_str::<Kept>("{}").map_or_else(|_| Self::default(), |k| k.0)
            }
            None => Self::default(),
        }
    }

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
        self.names.remove(site);
        self.planets.remove(site);
    }

    /// Puts a shortcut at another place, the others closing up.
    pub fn move_shortcut(&mut self, site: &str, to: usize) {
        if let Some(from) = self.shortcuts.iter().position(|s| s == site) {
            let site = self.shortcuts.remove(from);
            self.shortcuts.insert(to.min(self.shortcuts.len()), site);
        }
    }

    /// Gives a shortcut a name; an empty one brings back the usual name.
    pub fn rename_shortcut(&mut self, site: &str, name: &str) {
        if !self.shortcuts.iter().any(|s| s == site) {
            return;
        }
        let name: String = name.trim().chars().take(NAME).collect();
        if name.is_empty() {
            self.names.remove(site);
        } else {
            self.names.insert(site.into(), name);
        }
    }

    /// Gives a shortcut a planet look; anything that is not one makes it automatic again.
    pub fn set_planet(&mut self, site: &str, look: &str) {
        if !self.shortcuts.iter().any(|s| s == site) {
            return;
        }
        if PLANETS.contains(&look) {
            self.planets.insert(site.into(), look.into());
        } else {
            self.planets.remove(site);
        }
    }

    /// The window's "move" (`site place`), "rename" (`site name`) and "planet"
    /// (`site look`) messages.
    pub fn arrange(&mut self, command: &str, arg: &str) {
        let (site, rest) = arg.split_once(' ').unwrap_or((arg, ""));
        match command {
            "move" => {
                if let Ok(place) = rest.parse() {
                    self.move_shortcut(site, place);
                }
            }
            "rename" => self.rename_shortcut(site, rest),
            "planet" => self.set_planet(site, rest),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_an_icon_the_program_carries_is_taken() {
        let mut settings = Settings::default();
        assert_eq!(icon_resource(&settings.app_icon), 1);
        settings.set("app_icon", "comet");
        assert_eq!(icon_resource(&settings.app_icon), 4);
        settings.set("app_icon", "f");
        assert_eq!(settings.app_icon, "comet");
        settings.reset("app_icon");
        assert_eq!(settings.app_icon, "now");
    }

    /// A profile with the five shortcuts there once were for everyone.
    fn five() -> Saved {
        Saved::at_start(None, true)
    }

    #[test]
    fn one_setting_goes_back_to_its_default() {
        let mut settings = Settings::defaults();
        for (name, value) in [
            ("theme", "sea"),
            ("corners", "4"),
            ("accent", "#112233"),
            ("trackers", "false"),
            ("colorblind", "true"),
            ("sleep_after", "0"),
            ("proxy", "a:1"),
            ("proxy_on", "true"),
        ] {
            settings.set(name, value);
        }
        settings.reset("corners");
        assert_eq!(settings.corners, 32);
        assert_eq!(settings.theme, "sea", "only the one asked for");
        settings.reset("proxy");
        assert!(!settings.proxy_on, "no proxy, so not on");
        settings.reset("nothing");
        for name in ["theme", "accent", "trackers", "colorblind", "sleep_after"] {
            settings.reset(name);
        }
        assert_eq!(settings, Settings::defaults());
    }

    #[test]
    fn the_sizes_keep_to_their_steps_and_each_is_its_own() {
        let mut s = Settings::default();
        for (given, kept) in [
            ("150", 150),
            ("999", 150),
            ("0", 80),
            ("113", 115),
            ("x", 115),
        ] {
            s.set("bar_size", given);
            assert_eq!((s.bar_size, s.tab_size), (kept, 100), "{given}");
        }
        s.set("tab_size", "85");
        s.reset("bar_size");
        assert_eq!((s.bar_size, s.tab_size), (100, 85));
    }

    #[test]
    fn only_colours_of_the_list_are_taken() {
        let mut s = Settings::default();
        s.set("custom.sky", "#12abEF");
        s.set("custom.sky", "red");
        s.set("custom.bar", "#fff;}");
        s.set("custom.nothing", "#000000");
        assert_eq!(s.custom.len(), 1);
        assert_eq!(s.chosen_sky(), "#0d1130", "another theme's sky");
        s.set("theme", "custom");
        assert_eq!(s.chosen_sky(), "#12abEF");
        s.set(
            "custom",
            r##"{"bar":"#000000","nav":"url(x)","odd":"#000000"}"##,
        );
        assert_eq!(s.custom.keys().collect::<Vec<_>>(), ["bar"]);
        s.set("custom", "not a list");
        assert_eq!(s.custom.len(), 1);
        s.set("custom.tab", "#010101");
        s.reset("custom.bar");
        assert_eq!(s.custom.keys().collect::<Vec<_>>(), ["tab"]);
        s.reset("custom");
        assert!(s.custom.is_empty());
    }

    #[test]
    fn the_page_has_the_same_colours_in_the_same_order() {
        let page = include_str!("../ui/index.html");
        let list = &page[page.find("const CUSTOM=[").unwrap()..];
        let list = &list[..list.find("const CUSTOM_KEYS").unwrap()];
        let named: Vec<&str> = list
            .split("['")
            .skip(1)
            .filter_map(|part| part.split_once("','"))
            .map(|(key, _)| key)
            .filter(|key| key.bytes().all(|b| b.is_ascii_lowercase() || b == b'_'))
            .collect();
        assert_eq!(named, COLOURS);
    }

    #[test]
    fn only_a_known_layout_is_taken() {
        let mut settings = Settings::default();
        assert_eq!(settings.layout, "featherfall");
        for layout in LAYOUTS {
            settings.set("layout", layout);
            assert_eq!(settings.layout, layout);
        }
        settings.set("layout", "netscape");
        assert_eq!(settings.layout, "operagx");
    }

    #[test]
    fn websites_are_asked_for_their_dark_look_unless_told_not_to() {
        assert!(Settings::default().dark_sites);
        // A settings file from before there was such a choice.
        let old: Settings = serde_json::from_str("{}").unwrap();
        assert!(old.dark_sites);
        let mut settings = Settings::default();
        settings.set("dark_sites", "false");
        assert!(!settings.dark_sites);
    }

    #[test]
    fn addresses_and_searches() {
        assert_eq!(
            to_url("roblox.com/home", "brave"),
            "https://roblox.com/home"
        );
        assert_eq!(
            to_url("a b&c", "nothing"),
            "https://www.google.com/search?q=a+b%26c"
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
        let mut saved = five();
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
    fn suggestions_and_the_translation_language_can_be_chosen() {
        let mut settings = Settings::default();
        assert!(settings.suggestions);
        assert_eq!(settings.translation(), "en");
        settings.set("language", "hu");
        assert_eq!(settings.translation(), "hu");
        settings.set("translate_to", "de");
        assert_eq!(settings.translation(), "de");
        settings.set("translate_to", "klingon");
        assert_eq!(settings.translation(), "de");
        settings.set("translate_to", "");
        assert_eq!(settings.translation(), "hu");
        settings.set("suggestions", "false");
        assert!(!settings.suggestions);
    }

    #[test]
    fn ads_and_trackers_start_from_the_one_switch_there_was() {
        let old = |json: &str| {
            let mut saved: Saved = serde_json::from_str(json).unwrap();
            saved.settings.upgrade();
            (saved.settings.blocker, saved.settings.trackers)
        };
        assert_eq!(
            old(r#"{"settings":{"blocker":false}}"#),
            (false, Some(false))
        );
        assert_eq!(old("{}"), (true, Some(true)));
        let both = r#"{"settings":{"blocker":false,"trackers":true}}"#;
        assert_eq!(old(both), (false, Some(true)));
        let mut settings = Settings::default();
        settings.upgrade();
        settings.set("trackers", "false");
        assert_eq!((settings.blocker, settings.trackers), (true, Some(false)));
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

    #[test]
    fn looks_stay_within_bounds() {
        let mut s = Settings::default();
        s.set("corners", "900");
        s.set("planet_size", "1");
        s.set("accent", "red;}");
        s.set("own_sky", "#12abEF");
        s.set("own_bar", "");
        assert_eq!((s.corners, s.planet_size), (32, 70));
        assert_eq!((s.accent.as_str(), s.own_sky.as_str()), ("", "#12abEF"));
        assert_eq!(s.own_bar, "#20265a");
        s.set("theme", "own");
        assert_eq!(s.theme, "own");
    }

    #[test]
    fn forgetting_on_close_keeps_no_tabs() {
        let mut s = Settings::default();
        let open = ["https://a.example/", "about:blank", ""];
        assert!(s.tabs_to_keep(open.into_iter(), false).is_empty());
        s.restore_tabs = true;
        assert_eq!(
            s.tabs_to_keep(open.into_iter(), false),
            ["https://a.example/"]
        );
        s.clear_on_close = true;
        assert!(s.tabs_to_keep(open.into_iter(), false).is_empty());
    }

    #[test]
    fn open_tabs_are_back_after_an_update() {
        let open = ["https://a.example/"];
        let mut s = Settings {
            restore_tabs: false,
            ..Settings::default()
        };
        assert_eq!(s.tabs_to_keep(open.into_iter(), true), open);
        // But not for someone who asked to be forgotten.
        s.clear_on_close = true;
        assert!(s.tabs_to_keep(open.into_iter(), true).is_empty());
    }

    #[test]
    fn shortcuts_move_and_take_names() {
        let mut saved = five();
        saved.arrange("move", "roblox.com 0");
        saved.arrange("move", "youtube.com 99");
        assert_eq!(saved.shortcuts[0], "roblox.com");
        assert_eq!(saved.shortcuts.last().unwrap(), "youtube.com");
        saved.arrange("rename", "roblox.com  My games ");
        assert_eq!(saved.names["roblox.com"], "My games");
        saved.arrange("rename", "nowhere.org x");
        saved.arrange("move", "roblox.com x");
        assert_eq!(saved.names.len(), 1);
        saved.remove_shortcut("roblox.com");
        assert!(saved.names.is_empty());
    }

    #[test]
    fn shortcuts_take_a_planet_look() {
        let mut saved = five();
        saved.arrange("planet", "roblox.com mars");
        saved.arrange("planet", "youtube.com saturn");
        saved.arrange("planet", "nowhere.org earth");
        assert_eq!(saved.planets.len(), 2);
        assert_eq!(saved.planets["roblox.com"], "mars");
        // It is kept between starts, and a file from before has none.
        let kept: Saved = serde_json::from_str(&serde_json::to_string(&saved).unwrap()).unwrap();
        assert_eq!(kept.planets, saved.planets);
        let old: Saved = serde_json::from_str("{}").unwrap();
        assert!(old.planets.is_empty());
        // "Automatic", an unknown look and a removed shortcut leave nothing behind.
        saved.arrange("planet", "roblox.com auto");
        saved.arrange("planet", "youtube.com <b>");
        assert!(saved.planets.is_empty());
        saved.arrange("planet", "roblox.com pluto");
        saved.remove_shortcut("roblox.com");
        assert!(saved.planets.is_empty());
    }

    #[test]
    fn a_fresh_install_has_no_shortcuts_and_searches_with_google() {
        let fresh = Saved::at_start(None, false);
        assert!(fresh.shortcuts.is_empty());
        assert_eq!(fresh.settings.search, "google");
        // What it writes down is read back as it is.
        let text = serde_json::to_string(&fresh).unwrap();
        let again = Saved::at_start(serde_json::from_str(&text).ok(), true);
        assert!(again.shortcuts.is_empty());
        assert_eq!(again.settings.search, "google");
        let mut settings = again.settings;
        settings.set("search", "bing");
        settings.reset("search");
        assert_eq!(settings.search, "google");
    }

    #[test]
    fn a_profile_from_before_keeps_what_it_had() {
        let read = |text: &str| Saved::at_start(serde_json::from_str(text).ok(), true);
        // Nothing about shortcuts or the engine: never changed.
        for text in [
            "{}",
            r#"{"settings":{}}"#,
            r#"{"settings":{"theme":"sea"}}"#,
        ] {
            let old = read(text);
            assert_eq!(old.shortcuts, SHORTCUTS_BEFORE, "{text}");
            assert_eq!(old.settings.search, "duckduckgo", "{text}");
        }
        assert_eq!(
            read(r#"{"settings":{"theme":"sea"}}"#).settings.theme,
            "sea"
        );
        // What the file says stands, an emptied home screen too.
        let own = read(r#"{"shortcuts":[],"settings":{"search":"brave"}}"#);
        assert!(own.shortcuts.is_empty());
        assert_eq!(own.settings.search, "brave");
        // A file beyond reading, or gone, in a profile that was used.
        for broken in ["", "[1]", "{\"shortcuts\":", r#"{"settings":5}"#] {
            assert_eq!(read(broken).shortcuts, SHORTCUTS_BEFORE, "{broken}");
            assert_eq!(read(broken).settings.search, "duckduckgo", "{broken}");
        }
    }

    #[test]
    fn the_original_planets_are_a_switch() {
        let mut settings = Settings::defaults();
        assert!(!settings.og_planets);
        settings.set("og_planets", "true");
        assert!(settings.og_planets);
        settings.reset("og_planets");
        assert!(!settings.og_planets);
    }
}
