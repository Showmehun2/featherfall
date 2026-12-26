//! Keys, zoom, closed tabs and what is chosen for single sites. Nothing here needs a window.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// Most closed tabs that can be brought back.
const CLOSED: usize = 20;
/// The zoom steps, as other browsers have them.
const ZOOMS: [f64; 15] = [
    0.25, 0.33, 0.5, 0.67, 0.75, 0.9, 1.0, 1.1, 1.25, 1.5, 1.75, 2.0, 2.5, 3.0, 4.0,
];

/// What a key press means to the browser, from its Windows virtual key code. `None` leaves
/// the key to the page, which keeps its own find, print and so on.
pub fn key(code: u32, ctrl: bool, shift: bool, alt: bool) -> Option<&'static str> {
    // Ctrl with Alt is AltGr, which types characters on many keyboards.
    if alt {
        return None;
    }
    const F5: u32 = 0x74;
    const F11: u32 = 0x7A;
    const TAB: u32 = 0x09;
    match code {
        F5 => return Some("reload"),
        F11 => return Some("fullscreen"),
        _ => {}
    }
    if !ctrl {
        return None;
    }
    Some(match (code, shift) {
        (TAB, false) => "next",
        (TAB, true) => "prev",
        // The keys with > and < on them.
        (0xBE, true) => "faster",
        (0xBC, true) => "slower",
        (0xBC, false) => "settings",
        // '+' and '-' on the main row and on the number pad.
        (0xBB | 0x6B, _) => "zoom_in",
        (0xBD | 0x6D, _) => "zoom_out",
        (0x30 | 0x60, false) => "zoom_reset",
        (0x31..=0x39, false) => [
            "tab1", "tab2", "tab3", "tab4", "tab5", "tab6", "tab7", "tab8", "tab9",
        ][(code - 0x31) as usize],
        _ => match (u8::try_from(code).ok()?, shift) {
            (b'T', false) => "new",
            (b'T', true) => "reopen",
            (b'W', false) => "close",
            (b'L', false) => "address",
            (b'L', true) => "pwkey",
            (b'P', true) => "private",
            (b'R', false) => "reload",
            (b'M', false) => "mute",
            (b'R', true) => "reader",
            (b'U', true) => "pip",
            (b'S', true) => "screenshot",
            (b'D', false) => "bookmark",
            (b'H', false) => "history",
            _ => return None,
        },
    })
}

/// Which tab, counted from 0, a tab command leads to. `tab9` is always the last one.
pub fn tab_target(command: &str, current: usize, count: usize) -> Option<usize> {
    if count == 0 {
        return None;
    }
    match command {
        "next" => Some((current + 1) % count),
        "prev" => Some((current + count - 1) % count),
        "tab9" => Some(count - 1),
        _ => {
            let n: usize = command.strip_prefix("tab")?.parse().ok()?;
            (1..=count).contains(&n).then(|| n - 1)
        }
    }
}

/// Where a tab lands among the `count` others, of which the first `pinned` are pinned:
/// pinned tabs stay together at the front.
pub fn tab_place(wanted: usize, pinned: usize, count: usize, is_pinned: bool) -> usize {
    if is_pinned {
        wanted.min(pinned)
    } else {
        wanted.clamp(pinned, count)
    }
}

/// A name for a new screenshot that overwrites nothing.
pub fn screenshot_path(folder: &Path, stamp: u64) -> PathBuf {
    let mut n = 1;
    loop {
        let extra = if n == 1 {
            String::new()
        } else {
            format!("-{n}")
        };
        let path = folder.join(format!("featherfall-{stamp}{extra}.png"));
        if !path.exists() {
            return path;
        }
        n += 1;
    }
}

/// The next zoom step up or down; any other command goes back to the normal size.
pub fn zoom_step(now: f64, command: &str) -> f64 {
    let found = match command {
        "zoom_in" => ZOOMS.iter().find(|z| **z > now + 0.001),
        "zoom_out" => ZOOMS.iter().rev().find(|z| **z < now - 0.001),
        _ => return 1.0,
    };
    found.copied().unwrap_or(now)
}

/// The addresses of closed tabs, newest last. Kept only in memory.
#[derive(Default)]
pub struct Closed(Vec<String>);

impl Closed {
    pub fn keep(&mut self, url: &str, private: bool) {
        // A blank window cannot come back: its address would be searched for.
        if private || url.is_empty() || url.starts_with("about:") {
            return;
        }
        if self.0.len() == CLOSED {
            self.0.remove(0);
        }
        self.0.push(url.into());
    }

    pub fn take(&mut self) -> Option<String> {
        self.0.pop()
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Chosen {
    zoom: BTreeMap<String, f64>,
    unblocked: BTreeSet<String>,
}

/// Each site's zoom and whether the blocker is off there. Choices made in private tabs hold
/// in private tabs only, until the last of them closes, and are never written down.
#[derive(Default)]
pub struct Sites {
    kept: Chosen,
    /// What private tabs chose: the site, and whether the blocker is off there.
    private: BTreeMap<String, bool>,
    file: PathBuf,
}

impl Sites {
    pub fn load(file: PathBuf) -> Self {
        let kept = std::fs::read_to_string(&file)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default();
        Self {
            kept,
            private: BTreeMap::new(),
            file,
        }
    }

    fn save(&self) {
        if let Ok(text) = serde_json::to_string(&self.kept)
            && let Err(e) = std::fs::write(&self.file, text)
        {
            eprintln!("featherfall: {e}");
        }
    }

    pub fn zoom(&self, site: &str) -> f64 {
        let kept = self.kept.zoom.get(site).copied().unwrap_or(1.0);
        // The file may have been edited: nothing a page could not be read at.
        kept.clamp(ZOOMS[0], 5.0)
    }

    pub fn set_zoom(&mut self, site: &str, zoom: f64) {
        // Not a number would be written as `null`, and the whole file then not read again.
        if site.is_empty() || !zoom.is_finite() || (self.zoom(site) - zoom).abs() < 0.001 {
            return;
        }
        if (zoom - 1.0).abs() < 0.001 {
            self.kept.zoom.remove(site);
        } else {
            self.kept.zoom.insert(site.into(), zoom);
        }
        self.save();
    }

    /// The zoom levels and the sites with the blocker off tell where someone has been: they go
    /// with the browsing data.
    pub fn forget(&mut self) {
        self.kept.zoom.clear();
        self.kept.unblocked.clear();
        self.private.clear();
        self.save();
    }

    pub fn is_off(&self, site: &str, private: bool) -> bool {
        match self.private.get(site) {
            Some(off) if private => *off,
            _ => self.kept.unblocked.contains(site),
        }
    }

    /// Turns the blocker off for a site, or back on.
    pub fn toggle(&mut self, site: &str, private: bool) {
        if site.is_empty() {
            return;
        }
        let off = !self.is_off(site, private);
        if private {
            self.private.insert(site.into(), off);
            return;
        }
        if off {
            self.kept.unblocked.insert(site.into());
        } else {
            self.kept.unblocked.remove(site);
        }
        self.save();
    }

    pub fn forget_private(&mut self) {
        self.private.clear();
    }

    /// The sites where the blocker is off, as normal or as private tabs see it.
    pub fn off(&self, private: bool) -> HashSet<String> {
        self.kept
            .unblocked
            .iter()
            .chain(self.private.keys().filter(|_| private))
            .filter(|site| self.is_off(site, private))
            .cloned()
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clearing_forgets_where_the_blocker_was_off() {
        let file = std::env::temp_dir().join(format!("ff-forget-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&file);
        let mut sites = Sites::load(file.clone());
        sites.toggle("a.example", false);
        assert!(sites.is_off("a.example", false));
        sites.forget();
        assert!(!Sites::load(file.clone()).is_off("a.example", false));
        let _ = std::fs::remove_file(&file);
    }

    #[test]
    fn settings_and_passwords_have_keys_of_their_own() {
        assert_eq!(key(0xBC, true, false, false), Some("settings"));
        assert_eq!(key(b'L'.into(), true, true, false), Some("pwkey"));
        assert_eq!(key(0xBC, true, true, false), Some("slower"));
    }

    #[test]
    fn keys_leave_altgr_and_the_pages_own_keys_alone() {
        assert_eq!(key(u32::from(b'T'), true, false, false), Some("new"));
        assert_eq!(key(u32::from(b'T'), true, true, false), Some("reopen"));
        assert_eq!(key(0x09, true, true, false), Some("prev"));
        assert_eq!(key(0x33, true, false, false), Some("tab3"));
        assert_eq!(key(0x7A, false, false, false), Some("fullscreen"));
        assert_eq!(key(u32::from(b'F'), true, false, false), None);
        assert_eq!(key(u32::from(b'W'), true, false, true), None);
        assert_eq!(key(u32::from(b'T'), false, false, false), None);
    }

    #[test]
    fn tab_keys_wrap_and_stay_in_range() {
        assert_eq!(tab_target("next", 2, 3), Some(0));
        assert_eq!(tab_target("prev", 0, 3), Some(2));
        assert_eq!(tab_target("tab2", 0, 3), Some(1));
        assert_eq!(tab_target("tab5", 0, 3), None);
        assert_eq!(tab_target("tab9", 0, 3), Some(2));
    }

    #[test]
    fn pinned_tabs_stay_in_front() {
        assert_eq!(tab_place(5, 2, 4, true), 2);
        assert_eq!(tab_place(0, 2, 4, false), 2);
        assert_eq!(tab_place(9, 2, 4, false), 4);
        assert_eq!(tab_place(3, 2, 4, false), 3);
    }

    #[test]
    fn zoom_moves_by_steps_and_stops_at_the_ends() {
        assert_eq!(zoom_step(1.0, "zoom_in"), 1.1);
        assert_eq!(zoom_step(1.0, "zoom_out"), 0.9);
        assert_eq!(zoom_step(4.0, "zoom_in"), 4.0);
        assert_eq!(zoom_step(2.0, "zoom_reset"), 1.0);
    }

    #[test]
    fn private_tabs_leave_nothing_behind() {
        let mut closed = Closed::default();
        closed.keep("https://secret.example", true);
        assert_eq!(closed.take(), None);

        let file = std::env::temp_dir().join(format!("ff-sites-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&file);
        let mut sites = Sites::load(file.clone());
        sites.toggle("open.example", false);
        sites.toggle("secret.example", true);
        sites.set_zoom("open.example", 1.5);
        assert!(sites.is_off("secret.example", true));
        assert!(!sites.is_off("secret.example", false));
        assert!(!sites.off(false).contains("secret.example"));
        sites.toggle("open.example", true);
        assert!(!sites.off(true).contains("open.example"));
        assert!(sites.off(false).contains("open.example"));
        let again = Sites::load(file.clone());
        assert!(again.is_off("open.example", true) && !again.is_off("secret.example", true));
        assert_eq!(again.zoom("open.example"), 1.5);
        let _ = std::fs::remove_file(file);
    }

    #[test]
    fn odd_keys_tabs_and_zoom() {
        for code in [0, 0xFF, 0x100 + u32::from(b'T'), u32::MAX] {
            assert_eq!(key(code, true, false, false), None);
        }
        for command in ["tab", "tab0", "tab-1", "tab99999999999999999999", "é"] {
            assert_eq!(tab_target(command, 0, 3), None);
        }
        assert_eq!(tab_target("next", 0, 0), None);
        let file = std::env::temp_dir().join(format!("ff-zoom-{}.json", std::process::id()));
        std::fs::write(&file, "{\"zoom\":{\"a\":-3,\"b\":1e300}}").unwrap();
        let mut sites = Sites::load(file.clone());
        assert_eq!((sites.zoom("a"), sites.zoom("b")), (0.25, 5.0));
        sites.set_zoom("c", f64::NAN);
        sites.set_zoom("c", f64::INFINITY);
        assert_eq!(sites.zoom("c"), 1.0);
        let _ = std::fs::remove_file(file);
    }

    #[test]
    fn blank_windows_are_not_reopened() {
        let mut closed = Closed::default();
        closed.keep("about:blank", false);
        assert_eq!(closed.take(), None);
    }
}
