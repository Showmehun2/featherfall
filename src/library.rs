//! Bookmarks and history, kept only in the data folder. Nothing here leaves the computer.

use std::collections::HashSet;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

const MOST_HISTORY: usize = 2000;
const MOST_BOOKMARKS: usize = 1000;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Entry {
    pub url: String,
    pub title: String,
    visits: u32,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Library {
    bookmarks: Vec<Entry>,
    /// One entry for each address, the last visited first.
    history: Vec<Entry>,
    #[serde(skip)]
    file: PathBuf,
    #[serde(skip)]
    changed: bool,
}

/// A web address worth keeping: not a huge one, and none with a name and password in it.
fn keepable(url: &str) -> bool {
    let Some((scheme, rest)) = url.split_once("://") else {
        return false;
    };
    matches!(scheme, "http" | "https")
        && url.len() <= 2000
        && !rest
            .split(['/', '?', '#'])
            .next()
            .unwrap_or("")
            .contains('@')
}

/// Whether every word typed is somewhere in the address or the title.
fn matches(entry: &Entry, words: &[String]) -> bool {
    let text = format!("{} {}", entry.url, entry.title).to_lowercase();
    words.iter().all(|w| text.contains(w))
}

fn words(typed: &str) -> Vec<String> {
    typed.split_whitespace().map(str::to_lowercase).collect()
}

/// The address without its scheme and `www.`, as people type it.
fn bare(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    rest.strip_prefix("www.").unwrap_or(rest)
}

impl Library {
    pub fn load(file: PathBuf) -> Self {
        let mut out = match std::fs::read(&file) {
            Ok(bytes) => serde_json::from_slice::<Self>(&bytes).unwrap_or_else(|e| {
                // Kept aside: the next write would otherwise lose every bookmark for good.
                eprintln!("featherfall: {e}");
                let _ = std::fs::rename(&file, file.with_extension("bad"));
                Self::default()
            }),
            Err(_) => Self::default(),
        };
        out.file = file;
        out
    }

    /// Writes the file if something changed since the last time.
    pub fn flush(&mut self) {
        if !self.changed {
            return;
        }
        self.changed = false;
        if let Some(folder) = self.file.parent() {
            let _ = std::fs::create_dir_all(folder);
        }
        // Written aside first, so that a crash cannot leave half a file.
        let aside = self.file.with_extension("new");
        let written = serde_json::to_string(self)
            .map_err(std::io::Error::from)
            .and_then(|text| std::fs::write(&aside, text))
            .and_then(|()| std::fs::rename(&aside, &self.file));
        if let Err(e) = written {
            eprintln!("featherfall: {e}");
        }
    }

    pub fn visit(&mut self, url: &str) {
        if !keepable(url) {
            return;
        }
        let mut entry = match self.history.iter().position(|e| e.url == url) {
            Some(i) => self.history.remove(i),
            None => Entry {
                url: url.into(),
                ..Entry::default()
            },
        };
        entry.visits = entry.visits.saturating_add(1);
        self.history.insert(0, entry);
        self.history.truncate(MOST_HISTORY);
        self.changed = true;
    }

    /// Adds history of another browser, the last visited first, behind what is here.
    /// How many addresses were new.
    pub fn take_history(&mut self, older: impl IntoIterator<Item = (String, String)>) -> usize {
        let mut here: HashSet<String> = self.history.iter().map(|e| e.url.clone()).collect();
        let before = self.history.len();
        for (url, title) in older {
            if self.history.len() >= MOST_HISTORY {
                break;
            }
            if keepable(&url) && here.insert(url.clone()) {
                let title = title.chars().take(200).collect();
                self.history.push(Entry {
                    url,
                    title,
                    visits: 1,
                });
            }
        }
        let added = self.history.len() - before;
        self.changed |= added > 0;
        added
    }

    /// The page told its title after it was visited.
    pub fn retitle(&mut self, url: &str, title: &str) {
        let title: String = title.chars().take(200).collect();
        if let Some(e) = self.history.iter_mut().find(|e| e.url == url)
            && e.title != title
        {
            e.title = title;
            self.changed = true;
        }
    }

    pub fn is_bookmarked(&self, url: &str) -> bool {
        self.bookmarks.iter().any(|e| e.url == url)
    }

    /// Adds the bookmark, or takes it away if it is there.
    pub fn toggle_bookmark(&mut self, url: &str, title: &str) {
        if self.is_bookmarked(url) {
            self.remove_bookmark(url);
        } else if keepable(url) && self.bookmarks.len() < MOST_BOOKMARKS {
            self.bookmarks.insert(
                0,
                Entry {
                    url: url.into(),
                    title: title.chars().take(200).collect(),
                    visits: 0,
                },
            );
            self.changed = true;
        }
    }

    pub fn remove_bookmark(&mut self, url: &str) {
        self.bookmarks.retain(|e| e.url != url);
        self.changed = true;
    }

    pub fn forget(&mut self, url: &str) {
        self.history.retain(|e| e.url != url);
        self.changed = true;
    }

    /// Bookmarks stay: the person made those on purpose.
    pub fn clear_history(&mut self) {
        self.history.clear();
        self.changed = true;
    }

    pub fn bookmarks(&self, typed: &str, most: usize) -> Vec<&Entry> {
        let words = words(typed);
        let found = self.bookmarks.iter().filter(|e| matches(e, &words));
        found.take(most).collect()
    }

    pub fn history(&self, typed: &str, most: usize) -> Vec<&Entry> {
        let words = words(typed);
        let found = self.history.iter().filter(|e| matches(e, &words));
        found.take(most).collect()
    }

    /// What to offer while an address is typed: addresses that start so, then bookmarks,
    /// then the pages visited most.
    pub fn suggest(&self, typed: &str, most: usize) -> Vec<&Entry> {
        let words = words(typed);
        if words.is_empty() {
            return Vec::new();
        }
        let start = bare(&words[0]).to_string();
        let marked = self.bookmarks.iter().map(|e| (true, e));
        let seen = self.history.iter().map(|e| (false, e));
        let mut found: Vec<(bool, &Entry)> = marked
            .chain(seen.filter(|(_, e)| !self.is_bookmarked(&e.url)))
            .filter(|(_, e)| matches(e, &words))
            .collect();
        // A stable sort: among equals the latest stays first.
        found.sort_by_key(|(marked, e)| {
            (
                !bare(&e.url).to_lowercase().starts_with(&start),
                !marked,
                u32::MAX - e.visits,
            )
        });
        found.into_iter().take(most).map(|(_, e)| e).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn history_has_each_page_once_and_no_secrets() {
        let mut lib = Library::default();
        lib.visit("https://a.example/");
        lib.visit("https://b.example/");
        lib.visit("https://a.example/");
        lib.visit("https://me:secret@c.example/");
        lib.visit("about:blank");
        lib.retitle("https://a.example/", "Apples");
        let all: Vec<_> = lib.history("", 9).iter().map(|e| e.url.clone()).collect();
        assert_eq!(all, ["https://a.example/", "https://b.example/"]);
        assert_eq!(lib.history("apple", 9).len(), 1);
        lib.forget("https://a.example/");
        assert_eq!(lib.history("", 9).len(), 1);
        for i in 0..MOST_HISTORY + 5 {
            lib.visit(&format!("https://x.example/{i}"));
        }
        assert_eq!(lib.history("", usize::MAX).len(), MOST_HISTORY);
    }

    #[test]
    fn bookmarks_toggle_and_outlive_the_history() {
        let mut lib = Library::default();
        lib.toggle_bookmark("https://a.example/", "A");
        assert!(lib.is_bookmarked("https://a.example/"));
        lib.visit("https://b.example/");
        lib.clear_history();
        assert_eq!(lib.bookmarks("", 9).len(), 1);
        assert!(lib.history("", 9).is_empty());
        lib.toggle_bookmark("https://a.example/", "A");
        assert!(lib.bookmarks("", 9).is_empty());
    }

    #[test]
    fn suggestions_prefer_what_is_typed_from_the_start() {
        let mut lib = Library::default();
        lib.visit("https://news.example/about-rust");
        lib.visit("https://www.rust-lang.org/");
        lib.visit("https://news.example/about-rust");
        lib.toggle_bookmark("https://docs.example/rust", "Docs");
        let found: Vec<_> = lib.suggest("rust", 9).iter().map(|e| &e.url).collect();
        assert_eq!(
            found,
            [
                "https://www.rust-lang.org/",
                "https://docs.example/rust",
                "https://news.example/about-rust"
            ]
        );
        assert!(lib.suggest("  ", 9).is_empty());
    }

    #[test]
    fn the_file_comes_back() {
        let folder = std::env::temp_dir().join(format!("ff-library-{}", std::process::id()));
        let file = folder.join("library.json");
        let mut lib = Library::load(file.clone());
        lib.visit("https://a.example/");
        lib.toggle_bookmark("https://a.example/", "A");
        lib.flush();
        let again = Library::load(file);
        assert_eq!(again.history("", 9).len(), 1);
        assert!(again.is_bookmarked("https://a.example/"));
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn a_damaged_file_is_kept_aside() {
        let folder = std::env::temp_dir().join(format!("ff-damaged-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join("library.json");
        for damaged in [&b"{\"bookmarks\":[{"[..], &[0xff, 0xfe, 0], &b"[1]x"[..]] {
            std::fs::write(&file, damaged).unwrap();
            let mut lib = Library::load(file.clone());
            lib.visit("https://a.example/");
            lib.flush();
            assert_eq!(std::fs::read(folder.join("library.bad")).unwrap(), damaged);
        }
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn odd_addresses_and_words() {
        let mut lib = Library::default();
        let long = format!("https://a.example/{}", "é".repeat(2000));
        for bad in [
            "",
            "://",
            "javascript://x",
            "file:///C:/x",
            "https://u:p@h/",
            &long,
        ] {
            lib.visit(bad);
            lib.toggle_bookmark(bad, "t");
        }
        assert!(lib.history("", 9).is_empty() && lib.bookmarks("", 9).is_empty());
        lib.visit("https://İ.example/ß");
        lib.retitle("https://İ.example/ß", &"𝔘".repeat(10_000));
        assert_eq!(lib.history("", 9)[0].title.chars().count(), 200);
        for typed in ["İ", "https://", "www.", "𝔘", "%", &"a ".repeat(10_000)] {
            let _ = lib.suggest(typed, 6);
        }
    }

    #[test]
    fn history_from_elsewhere_goes_behind_what_is_here() {
        let mut library = Library::default();
        library.visit("https://here.test/");
        let older = [
            ("https://here.test/", "Again"),
            ("https://one.test/", "One"),
            ("file:///etc/passwd", "No"),
            ("https://two.test/", "Two"),
        ];
        let added = library.take_history(older.map(|(u, t)| (u.to_string(), t.to_string())));
        assert_eq!(added, 2);
        let now: Vec<&str> = library
            .history("", 9)
            .iter()
            .map(|e| e.url.as_str())
            .collect();
        assert_eq!(
            now,
            [
                "https://here.test/",
                "https://one.test/",
                "https://two.test/"
            ]
        );
        assert_eq!(library.history("one", 9)[0].title, "One");
    }
}
