//! Brings in cookies, history and bookmarks from the Firefox of this computer. It reads copies
//! of Firefox's own databases and changes nothing of Firefox's. Saved passwords are not read
//! here: Firefox writes them to a file that the password manager imports.

use std::path::{Path, PathBuf};

use rusqlite::{Connection, OpenFlags};
use wry::cookie::SameSite;
use wry::cookie::time::OffsetDateTime;

use crate::model::is_web;

const MOST_COOKIES: usize = 5_000;
const MOST_HISTORY: usize = 2_000;
const MOST_BOOKMARKS: usize = 1_000;

#[derive(Debug, PartialEq)]
pub struct Cookie {
    pub name: String,
    pub value: String,
    /// With its leading dot if the sites under it get it too.
    pub host: String,
    pub path: String,
    /// Seconds since 1970.
    pub expiry: i64,
    pub secure: bool,
    pub http_only: bool,
    /// 0 is none, 1 lax, 2 strict; `None` if the site did not say.
    pub same_site: Option<i64>,
}

#[derive(Default, Debug)]
pub struct Found {
    pub cookies: Vec<Cookie>,
    /// Address and title, the last visited first.
    pub history: Vec<(String, String)>,
    pub bookmarks: Vec<(String, String)>,
}

impl Cookie {
    /// The cookie as the engine takes it.
    pub fn for_engine(&self) -> wry::cookie::Cookie<'static> {
        // The library takes one leading dot off when asked for the domain, and the engine
        // asks it: without a second one, a cookie for a site and all under it would reach
        // the site's own name only.
        let host = if self.host.starts_with('.') {
            format!(".{}", self.host)
        } else {
            self.host.clone()
        };
        let mut made = wry::cookie::Cookie::build((self.name.clone(), self.value.clone()))
            .domain(host)
            .path(self.path.clone())
            .secure(self.secure)
            .http_only(self.http_only)
            .build();
        match self.same_site {
            Some(0) if self.secure => made.set_same_site(SameSite::None),
            Some(1) => made.set_same_site(SameSite::Lax),
            Some(2) => made.set_same_site(SameSite::Strict),
            _ => {}
        }
        // Past the year 9999 there is no date to give.
        let until = self.expiry.min(253_402_300_799);
        if let Ok(until) = OffsetDateTime::from_unix_timestamp(until) {
            made.set_expires(until);
        }
        made
    }
}

/// The profile of this computer's Firefox, if there is one.
pub fn profile() -> Option<PathBuf> {
    let home = crate::platform::home();
    let places = if cfg!(windows) {
        vec![std::env::var_os("APPDATA").map(|d| PathBuf::from(d).join("Mozilla/Firefox"))]
    } else if cfg!(target_os = "macos") {
        vec![home.map(|h| h.join("Library/Application Support/Firefox"))]
    } else {
        // Its own place, then those of the Snap and the Flatpak packages.
        [
            ".mozilla/firefox",
            "snap/firefox/common/.mozilla/firefox",
            ".var/app/org.mozilla.firefox/.mozilla/firefox",
        ]
        .map(|place| home.as_ref().map(|h| h.join(place)))
        .to_vec()
    };
    places
        .into_iter()
        .flatten()
        .find_map(|root| profile_in(&root))
}

/// The profile Firefox starts with, of the Firefox whose folder `root` is.
pub fn profile_in(root: &Path) -> Option<PathBuf> {
    let ini = std::fs::read_to_string(root.join("profiles.ini")).ok()?;
    let (mut installed, mut marked, mut all) = (Vec::new(), Vec::new(), Vec::new());
    let (mut section, mut path, mut relative, mut default) = ("", "", true, false);
    // A last heading closes the last section.
    for line in ini.lines().map(str::trim).chain(["[]"]) {
        if let Some(heading) = line.strip_prefix('[') {
            if section.starts_with("Profile") && !path.is_empty() {
                let full = if relative {
                    root.join(path)
                } else {
                    path.into()
                };
                if default {
                    marked.push(full.clone());
                }
                all.push(full);
            }
            (section, path, relative, default) = (heading, "", true, false);
        } else if let Some((key, value)) = line.split_once('=') {
            match key {
                "Path" => path = value,
                "IsRelative" => relative = value != "0",
                "Default" if section.starts_with("Install") => installed.push(root.join(value)),
                "Default" => default = value == "1",
                _ => {}
            }
        }
    }
    installed
        .into_iter()
        .chain(marked)
        .chain(all)
        .find(|profile| profile.join("places.sqlite").is_file())
}

/// Opens a copy of one of Firefox's databases: a running Firefox holds the real one locked.
fn copy(profile: &Path, scratch: &Path, name: &str) -> Option<Connection> {
    let to = scratch.join(name);
    std::fs::copy(profile.join(name), &to).ok()?;
    // What was written last may still lie beside the database.
    let log = format!("{name}-wal");
    let _ = std::fs::copy(profile.join(&log), scratch.join(&log));
    Connection::open_with_flags(to, OpenFlags::SQLITE_OPEN_READ_WRITE).ok()
}

/// The rows of a question, without those that cannot be read.
fn rows<T>(
    db: &Connection,
    question: &str,
    take: impl FnMut(&rusqlite::Row<'_>) -> rusqlite::Result<T>,
) -> Vec<T> {
    let Ok(mut asked) = db.prepare(question) else {
        return Vec::new();
    };
    asked
        .query_map([], take)
        .map(|found| found.filter_map(Result::ok).collect())
        .unwrap_or_default()
}

fn pairs(db: &Connection, question: &str) -> Vec<(String, String)> {
    let found = rows(db, question, |row| {
        let title: Option<String> = row.get(1)?;
        Ok((row.get::<_, String>(0)?, title.unwrap_or_default()))
    });
    found.into_iter().filter(|(url, _)| is_web(url)).collect()
}

/// What `profile` holds. `scratch` is an empty folder for the copies, the caller's to remove.
/// `now` is in seconds since 1970: cookies that have run out are left behind.
pub fn read(profile: &Path, scratch: &Path, now: i64) -> Found {
    let mut found = Found::default();
    if let Some(db) = copy(profile, scratch, "cookies.sqlite") {
        // Cookies of containers and of pages inside other pages have no place here.
        let question = "SELECT name, value, host, path, expiry, isSecure, isHttpOnly, sameSite
             FROM moz_cookies WHERE originAttributes = '' ORDER BY lastAccessed DESC";
        found.cookies = rows(&db, question, |row| {
            let expiry: i64 = row.get(4)?;
            Ok(Cookie {
                name: row.get(0)?,
                value: row.get(1)?,
                host: row.get(2)?,
                path: row.get(3)?,
                // Newer Firefox counts in thousandths.
                expiry: if expiry > 100_000_000_000 {
                    expiry / 1000
                } else {
                    expiry
                },
                secure: row.get(5)?,
                http_only: row.get(6)?,
                same_site: row.get::<_, i64>(7).ok().filter(|s| (0..=2).contains(s)),
            })
        });
        found.cookies.retain(|c| c.expiry > now);
        found.cookies.truncate(MOST_COOKIES);
    }
    if let Some(db) = copy(profile, scratch, "places.sqlite") {
        found.history = pairs(
            &db,
            "SELECT url, title FROM moz_places WHERE hidden = 0 AND last_visit_date IS NOT NULL
             ORDER BY last_visit_date DESC",
        );
        found.history.truncate(MOST_HISTORY);
        found.bookmarks = pairs(
            &db,
            "SELECT p.url, b.title FROM moz_bookmarks b JOIN moz_places p ON p.id = b.fk
             WHERE b.type = 1 ORDER BY b.dateAdded",
        );
        found.bookmarks.truncate(MOST_BOOKMARKS);
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("ff-firefox-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn the_profile_firefox_starts_with_is_found() {
        let root = folder("profiles");
        for profile in ["Profiles/old", "Profiles/used"] {
            std::fs::create_dir_all(root.join(profile)).unwrap();
            std::fs::write(root.join(profile).join("places.sqlite"), "").unwrap();
        }
        let ini = "[Profile1]\nName=old\nIsRelative=1\nPath=Profiles/old\nDefault=1\n\n\
                   [Profile0]\nName=used\nIsRelative=1\nPath=Profiles/used\n";
        std::fs::write(root.join("profiles.ini"), ini).unwrap();
        assert_eq!(profile_in(&root), Some(root.join("Profiles/old")));
        // What an installation names goes before the old mark.
        let ini = format!("[InstallABC]\r\nDefault=Profiles/used\r\n\r\n{ini}");
        std::fs::write(root.join("profiles.ini"), ini).unwrap();
        assert_eq!(profile_in(&root), Some(root.join("Profiles/used")));
        assert_eq!(profile_in(&root.join("nowhere")), None);
    }

    #[test]
    fn cookies_history_and_bookmarks_are_read() {
        let (profile, scratch) = (folder("profile"), folder("scratch"));
        let cookies = Connection::open(profile.join("cookies.sqlite")).unwrap();
        // Left open with its writes beside it, as under a running Firefox.
        cookies
            .execute_batch(
                "PRAGMA journal_mode=WAL; PRAGMA wal_autocheckpoint=0;
                 CREATE TABLE moz_cookies (originAttributes TEXT, name TEXT, value TEXT, host TEXT,
                   path TEXT, expiry INTEGER, lastAccessed INTEGER, isSecure INTEGER,
                   isHttpOnly INTEGER, sameSite INTEGER);
                 INSERT INTO moz_cookies VALUES
                   ('', 'sid', 'abc', '.a.test', '/', 5000, 2, 1, 1, 1),
                   ('', 'new', 'ms', 'b.test', '/x', 900000000000000, 1, 0, 0, 256),
                   ('', 'old', 'gone', 'a.test', '/', 10, 3, 0, 0, 0),
                   ('^userContextId=2', 'other', 'container', 'a.test', '/', 5000, 4, 0, 0, 0);",
            )
            .unwrap();
        let places = Connection::open(profile.join("places.sqlite")).unwrap();
        places
            .execute_batch(
                "CREATE TABLE moz_places (id INTEGER PRIMARY KEY, url TEXT, title TEXT,
                   hidden INTEGER, last_visit_date INTEGER);
                 CREATE TABLE moz_bookmarks (id INTEGER PRIMARY KEY, type INTEGER, fk INTEGER,
                   title TEXT, dateAdded INTEGER);
                 INSERT INTO moz_places VALUES
                   (1, 'https://first.test/', 'First', 0, 100),
                   (2, 'https://second.test/', NULL, 0, 200),
                   (3, 'https://frame.test/', 'Frame', 1, 300),
                   (4, 'place:sort=8', 'Query', 0, 400),
                   (5, 'https://never.test/', 'Never visited', 0, NULL);
                 INSERT INTO moz_bookmarks VALUES
                   (1, 2, NULL, 'folder', 1), (2, 1, 5, 'Kept', 2), (3, 1, 4, 'Query', 3);",
            )
            .unwrap();

        let found = read(&profile, &scratch, 1000);
        assert_eq!(
            found.cookies,
            [
                Cookie {
                    name: "sid".into(),
                    value: "abc".into(),
                    host: ".a.test".into(),
                    path: "/".into(),
                    expiry: 5000,
                    secure: true,
                    http_only: true,
                    same_site: Some(1),
                },
                Cookie {
                    name: "new".into(),
                    value: "ms".into(),
                    host: "b.test".into(),
                    path: "/x".into(),
                    expiry: 900_000_000_000,
                    secure: false,
                    http_only: false,
                    same_site: None,
                },
            ]
        );
        let pair = |url: &str, title: &str| (url.to_string(), title.to_string());
        assert_eq!(
            found.history,
            [
                pair("https://second.test/", ""),
                pair("https://first.test/", "First")
            ]
        );
        assert_eq!(found.bookmarks, [pair("https://never.test/", "Kept")]);
    }

    #[test]
    fn a_cookie_reaches_the_engine_as_the_site_gave_it() {
        let mut held = Cookie {
            name: "sid".into(),
            value: "abc".into(),
            host: ".a.test".into(),
            path: "/x".into(),
            expiry: 5000,
            secure: true,
            http_only: true,
            same_site: Some(0),
        };
        let made = held.for_engine();
        assert_eq!((made.name(), made.value()), ("sid", "abc"));
        // The dot says that the sites under this one get it too: it must not be lost.
        assert_eq!(made.domain(), Some(".a.test"));
        assert_eq!(made.path(), Some("/x"));
        assert_eq!(
            made.expires_datetime().map(|at| at.unix_timestamp()),
            Some(5000)
        );
        assert_eq!((made.secure(), made.http_only()), (Some(true), Some(true)));
        assert_eq!(made.same_site(), Some(SameSite::None));
        held.host = "b.test".into();
        held.secure = false;
        assert_eq!(held.for_engine().domain(), Some("b.test"));
        // The engine takes "none" only from a secure cookie.
        assert_eq!(held.for_engine().same_site(), None);
        held.expiry = i64::MAX;
        assert!(held.for_engine().expires_datetime().is_some());
    }

    #[test]
    fn a_profile_with_nothing_readable_gives_nothing() {
        let (profile, scratch) = (folder("broken"), folder("broken-scratch"));
        std::fs::write(profile.join("places.sqlite"), "not a database").unwrap();
        let found = read(&profile, &scratch, 0);
        assert!(found.cookies.is_empty() && found.history.is_empty() && found.bookmarks.is_empty());
    }
}
