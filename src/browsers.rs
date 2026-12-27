//! The other browsers on this computer, and what can be brought over from each. Those built
//! like Firefox give cookies, history and bookmarks straight from their files. Those built
//! like Chrome keep their cookies sealed with a key the system holds, not Chrome itself:
//! `chromekeys` gets that key where it can, and what it cannot read (a cookie a newer
//! Chrome sealed a way not read here, or no key at all) is left out, not guessed at. History
//! and bookmarks need no key and always come over. Saved passwords come over as a file from
//! any of them, on the Passwords page.

use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::chromekeys::{self, Key};
use crate::firefox::{self, Cookie, Found};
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
    /// Where a Chrome keeps its cookies' key: the macOS keychain item, and the Linux secret
    /// service's "application" attribute. Unused for a Firefox.
    vault: &'static str,
}

/// Where one browser keeps its data: the variable to start from and the folder under it.
type Places = &'static [(&'static str, &'static str)];

/// Id, name, kind, vault name, and the places on Windows, macOS and Linux.
type Known = (
    &'static str,
    &'static str,
    Family,
    &'static str,
    Places,
    Places,
    Places,
);

const SUPPORT: &str = "Library/Application Support";

#[rustfmt::skip]
const KNOWN: [Known; 12] = [
    ("chrome", "Chrome", Family::Chrome, "Chrome Safe Storage",
        &[("LOCALAPPDATA", "Google/Chrome/User Data")],
        &[("HOME", "Google/Chrome")],
        &[("HOME", ".config/google-chrome"), ("HOME", ".var/app/com.google.Chrome/config/google-chrome")]),
    ("edge", "Edge", Family::Chrome, "Microsoft Edge Safe Storage",
        &[("LOCALAPPDATA", "Microsoft/Edge/User Data")],
        &[("HOME", "Microsoft Edge")],
        &[("HOME", ".config/microsoft-edge")]),
    ("brave", "Brave", Family::Chrome, "Brave Safe Storage",
        &[("LOCALAPPDATA", "BraveSoftware/Brave-Browser/User Data")],
        &[("HOME", "BraveSoftware/Brave-Browser")],
        &[("HOME", ".config/BraveSoftware/Brave-Browser"), ("HOME", "snap/brave/current/.config/BraveSoftware/Brave-Browser")]),
    ("opera", "Opera", Family::Chrome, "Opera Safe Storage",
        &[("APPDATA", "Opera Software/Opera Stable")],
        &[("HOME", "com.operasoftware.Opera")],
        &[("HOME", ".config/opera")]),
    ("operagx", "Opera GX", Family::Chrome, "Opera Safe Storage",
        &[("APPDATA", "Opera Software/Opera GX Stable")],
        &[("HOME", "com.operasoftware.OperaGX")],
        &[]),
    ("vivaldi", "Vivaldi", Family::Chrome, "Vivaldi Safe Storage",
        &[("LOCALAPPDATA", "Vivaldi/User Data")],
        &[("HOME", "Vivaldi")],
        &[("HOME", ".config/vivaldi")]),
    ("chromium", "Chromium", Family::Chrome, "Chromium Safe Storage",
        &[("LOCALAPPDATA", "Chromium/User Data")],
        &[("HOME", "Chromium")],
        &[("HOME", ".config/chromium"), ("HOME", "snap/chromium/common/chromium")]),
    ("firefox", "Firefox", Family::Firefox, "",
        &[("APPDATA", "Mozilla/Firefox")],
        &[("HOME", "Firefox")],
        &[("HOME", ".mozilla/firefox"), ("HOME", "snap/firefox/common/.mozilla/firefox"),
          ("HOME", ".var/app/org.mozilla.firefox/.mozilla/firefox")]),
    ("librewolf", "LibreWolf", Family::Firefox, "",
        &[("APPDATA", "librewolf")],
        &[("HOME", "librewolf")],
        &[("HOME", ".librewolf"), ("HOME", ".var/app/io.gitlab.librewolf-community/.librewolf")]),
    ("waterfox", "Waterfox", Family::Firefox, "",
        &[("APPDATA", "Waterfox")],
        &[("HOME", "Waterfox")],
        &[("HOME", ".waterfox")]),
    ("floorp", "Floorp", Family::Firefox, "",
        &[("APPDATA", "Floorp")],
        &[("HOME", "Floorp")],
        &[("HOME", ".floorp")]),
    ("zen", "Zen", Family::Firefox, "",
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
        .filter_map(|&(id, name, family, vault, windows, mac, linux)| {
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
                vault,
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

/// The folder that holds `Local State`, which names every profile: the profile's own folder
/// where there is only the one (Opera), otherwise its parent.
fn user_data(profile: &Path) -> &Path {
    let named = profile
        .file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n == "Default" || n.starts_with("Profile "));
    if named {
        profile.parent().unwrap_or(profile)
    } else {
        profile
    }
}

/// One cookie as Chrome's own database has it, before its value is told apart.
struct Raw {
    host: String,
    name: String,
    path: String,
    /// Microseconds since 1601-01-01, as Chrome counts them. 0 is no end.
    expiry: i64,
    secure: bool,
    http_only: bool,
    same_site: i64,
    value: Vec<u8>,
}

/// The cookies of a Chrome, where its key can be had. Left out, not guessed at, where it
/// cannot: a run-out-of-time one, one sealed a way this does not read, or none at all.
fn chrome_cookies(browser: &Browser, scratch: &Path, now: i64) -> Vec<Cookie> {
    let Some(key) = chromekeys::key(user_data(&browser.profile), browser.vault) else {
        return Vec::new();
    };
    cookies_with_key(&browser.profile, scratch, now, &key)
}

fn cookies_with_key(profile: &Path, scratch: &Path, now: i64, key: &Key) -> Vec<Cookie> {
    // Newer Chrome keeps cookies under a folder of their own; older keeps them loose.
    let db = firefox::copy(profile, scratch, "Network/Cookies")
        .or_else(|| firefox::copy(profile, scratch, "Cookies"));
    let Some(db) = db else {
        return Vec::new();
    };
    let question = "SELECT host_key, name, path, expires_utc, is_secure, is_httponly, samesite,
         encrypted_value FROM cookies ORDER BY last_access_utc DESC";
    let mut found = firefox::rows(&db, question, |row| {
        Ok(Raw {
            host: row.get(0)?,
            name: row.get(1)?,
            path: row.get(2)?,
            expiry: row.get(3)?,
            secure: row.get(4)?,
            http_only: row.get(5)?,
            same_site: row.get(6)?,
            value: row.get(7)?,
        })
    });
    found.truncate(firefox::MOST_COOKIES);
    found
        .into_iter()
        .filter_map(|raw| {
            let value = chromekeys::decrypt(key, &raw.value)?;
            // Chrome's own epoch is 1601-01-01; ours is 1970-01-01, 11644473600 seconds on.
            let expiry = if raw.expiry == 0 {
                i64::MAX
            } else {
                raw.expiry / 1_000_000 - 11_644_473_600
            };
            (expiry > now).then_some(Cookie {
                name: raw.name,
                value: String::from_utf8(value).ok()?,
                host: raw.host,
                path: raw.path,
                expiry,
                secure: raw.secure,
                http_only: raw.http_only,
                // Chrome: -1 unset, 0 none, 1 lax, 2 strict; the same as Firefox from 0 on.
                same_site: (raw.same_site >= 0).then_some(raw.same_site),
            })
        })
        .collect()
}

/// What `browser` holds. `scratch` and `now` are as for [`firefox::read`].
pub fn read(browser: &Browser, scratch: &Path, now: i64) -> Found {
    if browser.family == Family::Firefox {
        return firefox::read(&browser.profile, scratch, now);
    }
    let mut found = Found {
        cookies: chrome_cookies(browser, scratch, now),
        ..Found::default()
    };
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
            vault: "",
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

    #[test]
    fn a_chrome_s_cookies_are_unsealed_and_a_run_out_one_is_left_out() {
        let (profile, scratch) = (folder("profile-cookies"), folder("scratch-cookies"));
        let key = {
            let mut bytes = [0u8; 16];
            pbkdf2::pbkdf2_hmac::<sha1::Sha1>(b"peanuts", b"saltysalt", 1, &mut bytes);
            Key::Cbc(bytes.to_vec())
        };
        let seal = |text: &[u8]| -> Vec<u8> {
            use aes::Aes128;
            use aes::cipher::{BlockModeEncrypt, KeyIvInit, block_padding::Pkcs7};
            let Key::Cbc(raw) = &key else { unreachable!() };
            let mut buf = text.to_vec();
            buf.resize(text.len() + 16, 0);
            let sealed = cbc::Encryptor::<Aes128>::new_from_slices(raw, &[b' '; 16])
                .unwrap()
                .encrypt_padded::<Pkcs7>(&mut buf, text.len())
                .unwrap()
                .to_vec();
            let mut blob = b"v10".to_vec();
            blob.extend(sealed);
            blob
        };
        let db = Connection::open(profile.join("Cookies")).unwrap();
        db.execute(
            "CREATE TABLE cookies (host_key, name, path, expires_utc, is_secure, is_httponly,
               samesite, encrypted_value, last_access_utc)",
            [],
        )
        .unwrap();
        db.execute(
            "INSERT INTO cookies VALUES (?1, 'sid', '/', ?2, 1, 1, 1, ?3, 2)",
            rusqlite::params![
                ".chrome.test",
                (2_000_000_000i64 + 11_644_473_600) * 1_000_000,
                seal(b"abc")
            ],
        )
        .unwrap();
        db.execute(
            "INSERT INTO cookies VALUES ('old.test', 'gone', '/', ?1, 0, 0, 0, ?2, 1)",
            rusqlite::params![11_644_473_600i64 * 1_000_000 / 2, seal(b"x")],
        )
        .unwrap();
        drop(db);
        let found = cookies_with_key(&profile, &scratch, 0, &key);
        assert_eq!(found.len(), 1, "the run-out-of-time one is left out");
        let cookie = &found[0];
        assert_eq!(
            (cookie.name.as_str(), cookie.value.as_str()),
            ("sid", "abc")
        );
        assert_eq!(cookie.host, ".chrome.test");
        assert_eq!((cookie.secure, cookie.http_only), (true, true));
        assert_eq!(cookie.same_site, Some(1));
    }
}
