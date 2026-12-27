//! The other browsers on this computer, and what can be brought over from each. Those built
//! like Firefox give cookies, history and bookmarks. Those built like Chrome give history and
//! bookmarks: they lock their cookies so that no other program gets them, and the lock is left
//! alone. Saved passwords come over as a file from any of them, on the Passwords page.

use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::firefox::{self, Found};
use crate::model::is_web;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Family {
    Firefox,
    Chrome,
}

/// One browser found here.
#[derive(Debug)]
pub struct Browser {
    /// As the page names it back to us.
    pub id: &'static str,
    pub name: &'static str,
    pub family: Family,
    pub profile: PathBuf,
}

/// Where one browser keeps its data: the variable to start from and the folder under it.
type Places = &'static [(&'static str, &'static str)];

/// Id, name, kind, and the places on Windows, macOS and Linux.
type Known = (&'static str, &'static str, Family, Places, Places, Places);

const SUPPORT: &str = "Library/Application Support";

#[rustfmt::skip]
const KNOWN: [Known; 12] = [
    ("chrome", "Chrome", Family::Chrome,
        &[("LOCALAPPDATA", "Google/Chrome/User Data")],
        &[("HOME", "Google/Chrome")],
        &[("HOME", ".config/google-chrome"), ("HOME", ".var/app/com.google.Chrome/config/google-chrome")]),
    ("edge", "Edge", Family::Chrome,
        &[("LOCALAPPDATA", "Microsoft/Edge/User Data")],
        &[("HOME", "Microsoft Edge")],
        &[("HOME", ".config/microsoft-edge")]),
    ("brave", "Brave", Family::Chrome,
        &[("LOCALAPPDATA", "BraveSoftware/Brave-Browser/User Data")],
        &[("HOME", "BraveSoftware/Brave-Browser")],
        &[("HOME", ".config/BraveSoftware/Brave-Browser"), ("HOME", "snap/brave/current/.config/BraveSoftware/Brave-Browser")]),
    ("opera", "Opera", Family::Chrome,
        &[("APPDATA", "Opera Software/Opera Stable")],
        &[("HOME", "com.operasoftware.Opera")],
        &[("HOME", ".config/opera")]),
    ("operagx", "Opera GX", Family::Chrome,
        &[("APPDATA", "Opera Software/Opera GX Stable")],
        &[("HOME", "com.operasoftware.OperaGX")],
        &[]),
    ("vivaldi", "Vivaldi", Family::Chrome,
        &[("LOCALAPPDATA", "Vivaldi/User Data")],
        &[("HOME", "Vivaldi")],
        &[("HOME", ".config/vivaldi")]),
    ("chromium", "Chromium", Family::Chrome,
        &[("LOCALAPPDATA", "Chromium/User Data")],
        &[("HOME", "Chromium")],
        &[("HOME", ".config/chromium"), ("HOME", "snap/chromium/common/chromium")]),
    ("firefox", "Firefox", Family::Firefox,
        &[("APPDATA", "Mozilla/Firefox")],
        &[("HOME", "Firefox")],
        &[("HOME", ".mozilla/firefox"), ("HOME", "snap/firefox/common/.mozilla/firefox"),
          ("HOME", ".var/app/org.mozilla.firefox/.mozilla/firefox")]),
    ("librewolf", "LibreWolf", Family::Firefox,
        &[("APPDATA", "librewolf")],
        &[("HOME", "librewolf")],
        &[("HOME", ".librewolf"), ("HOME", ".var/app/io.gitlab.librewolf-community/.librewolf")]),
    ("waterfox", "Waterfox", Family::Firefox,
        &[("APPDATA", "Waterfox")],
        &[("HOME", "Waterfox")],
        &[("HOME", ".waterfox")]),
    ("floorp", "Floorp", Family::Firefox,
        &[("APPDATA", "Floorp")],
        &[("HOME", "Floorp")],
        &[("HOME", ".floorp")]),
    ("zen", "Zen", Family::Firefox,
        &[("APPDATA", "zen")],
        &[("HOME", "zen")],
        &[("HOME", ".zen")]),
];

/// The profile a Chrome at `root` was last used with. Opera keeps its one profile in the
/// folder itself.
fn chrome_profile(root: &Path) -> Option<PathBuf> {
    let last = std::fs::read(root.join("Local State"))
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
        .and_then(|state| state["profile"]["last_used"].as_str().map(String::from))
        // Only the name of a folder right in there.
        .filter(|name| Path::new(name).file_name() == Some(name.as_ref()));
    last.map(|name| root.join(name))
        .into_iter()
        .chain([root.join("Default"), root.to_path_buf()])
        .find(|profile| profile.join("History").is_file() || profile.join("Bookmarks").is_file())
}

/// The browsers that have something to give, where `var` gives the system's folders.
pub fn found(system: &str, var: impl Fn(&str) -> Option<PathBuf>) -> Vec<Browser> {
    KNOWN
        .iter()
        .filter_map(|&(id, name, family, windows, mac, linux)| {
            let places = match system {
                "windows" => windows,
                "macos" => mac,
                _ => linux,
            };
            let profile = places.iter().find_map(|&(from, under)| {
                let mut root = var(from)?;
                if system == "macos" {
                    root.push(SUPPORT);
                }
                root.push(under);
                match family {
                    Family::Firefox => firefox::profile_in(&root),
                    Family::Chrome => chrome_profile(&root),
                }
            })?;
            Some(Browser {
                id,
                name,
                family,
                profile,
            })
        })
        .collect()
}

/// Those on this computer.
pub fn here() -> Vec<Browser> {
    found(std::env::consts::OS, |name| {
        std::env::var_os(name)
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    })
}

/// The bookmarks of a Chrome: folders in folders, in one file.
fn chrome_bookmarks(node: &Value, into: &mut Vec<(String, String)>) {
    if into.len() >= firefox::MOST_BOOKMARKS {
        return;
    }
    if let Some(url) = node["url"].as_str()
        && is_web(url)
    {
        let title = node["name"].as_str().unwrap_or_default();
        into.push((url.into(), title.into()));
    }
    for child in node["children"].as_array().into_iter().flatten() {
        chrome_bookmarks(child, into);
    }
}

/// What `browser` holds. `scratch` and `now` are as for [`firefox::read`].
pub fn read(browser: &Browser, scratch: &Path, now: i64) -> Found {
    if browser.family == Family::Firefox {
        return firefox::read(&browser.profile, scratch, now);
    }
    let mut found = Found::default();
    if let Some(db) = firefox::copy(&browser.profile, scratch, "History") {
        found.history = firefox::pairs(
            &db,
            "SELECT url, title FROM urls WHERE hidden = 0 ORDER BY last_visit_time DESC",
        );
        found.history.truncate(firefox::MOST_HISTORY);
    }
    let marks = std::fs::read(browser.profile.join("Bookmarks"))
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok());
    if let Some(marks) = marks {
        for root in ["bookmark_bar", "other", "synced"] {
            chrome_bookmarks(&marks["roots"][root], &mut found.bookmarks);
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use rusqlite::Connection;

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("ff-browsers-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write(file: PathBuf, text: &str) {
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    }

    #[test]
    fn browsers_are_found_where_each_system_keeps_them() {
        let home = folder("home");
        let var = |_: &str| Some(home.clone());
        assert!(found("linux", var).is_empty());
        // Chrome, with the profile last used; LibreWolf, which is a Firefox.
        let chrome = home.join(".config/google-chrome");
        write(
            chrome.join("Local State"),
            r#"{"profile":{"last_used":"Profile 2"}}"#,
        );
        write(chrome.join("Default/Bookmarks"), "{}");
        write(chrome.join("Profile 2/Bookmarks"), "{}");
        let wolf = home.join(".librewolf");
        write(
            wolf.join("profiles.ini"),
            "[Profile0]\nPath=a\nIsRelative=1\n",
        );
        write(wolf.join("a/places.sqlite"), "");
        let here = found("linux", var);
        let names: Vec<_> = here.iter().map(|b| (b.id, b.family)).collect();
        assert_eq!(
            names,
            [("chrome", Family::Chrome), ("librewolf", Family::Firefox)]
        );
        assert_eq!(here[0].profile, chrome.join("Profile 2"));
        // A name the file makes up leads nowhere else.
        write(
            chrome.join("Local State"),
            r#"{"profile":{"last_used":"../.."}}"#,
        );
        assert_eq!(found("linux", var)[0].profile, chrome.join("Default"));
        // Opera keeps its one profile in its own folder, under another one on Windows.
        write(home.join("Opera Software/Opera Stable/Bookmarks"), "{}");
        let here = found("windows", var);
        assert_eq!(here.len(), 1);
        assert_eq!(here[0].name, "Opera");
    }

    #[test]
    fn history_and_bookmarks_of_a_chrome_are_read_and_no_cookies() {
        let (profile, scratch) = (folder("profile"), folder("scratch"));
        let history = Connection::open(profile.join("History")).unwrap();
        history
            .execute_batch(
                "CREATE TABLE urls (url TEXT, title TEXT, hidden INTEGER, last_visit_time INTEGER);
                 INSERT INTO urls VALUES ('https://old.test/', 'Old', 0, 1),
                   ('https://new.test/', 'New', 0, 2), ('https://frame.test/', 'F', 1, 3),
                   ('chrome://settings/', 'S', 0, 4);",
            )
            .unwrap();
        write(
            profile.join("Bookmarks"),
            r#"{"roots":{"bookmark_bar":{"type":"folder","children":[
                {"type":"url","name":"Bar","url":"https://bar.test/"},
                {"type":"folder","children":[{"type":"url","name":"Deep","url":"https://deep.test/"}]}]},
              "other":{"type":"folder","children":[{"type":"url","name":"Js","url":"javascript:1"}]},
              "synced":{"type":"folder"}}}"#,
        );
        let browser = Browser {
            id: "chrome",
            name: "Chrome",
            family: Family::Chrome,
            profile,
        };
        let found = read(&browser, &scratch, 0);
        let pair = |url: &str, title: &str| (url.to_string(), title.to_string());
        assert!(found.cookies.is_empty());
        assert_eq!(
            found.history,
            [
                pair("https://new.test/", "New"),
                pair("https://old.test/", "Old")
            ]
        );
        assert_eq!(
            found.bookmarks,
            [
                pair("https://bar.test/", "Bar"),
                pair("https://deep.test/", "Deep")
            ]
        );
    }
}
