//! Getting over what goes wrong: a damaged settings file, a crashed page or engine, and a
//! PC without WebView2.

use std::fs::File;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde::de::DeserializeOwned;

use crate::lang;

/// Where Microsoft offers the WebView2 runtime.
pub const RUNTIME_PAGE: &str = "https://developer.microsoft.com/microsoft-edge/webview2/";

fn beside(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    name.into()
}

/// Puts `text` in place in one step: the file holds the old text or the new, never a part.
fn replace(path: &Path, text: &str) -> io::Result<()> {
    if std::fs::read(path).is_ok_and(|old| old == text.as_bytes()) {
        return Ok(());
    }
    let new = beside(path, ".new");
    let mut file = File::create(&new)?;
    file.write_all(text.as_bytes())?;
    file.sync_all()?;
    drop(file);
    std::fs::rename(new, path)
}

/// Writes the file and then its backup. The backup holds the same text, so it never keeps
/// what has since been removed.
pub fn save(path: &Path, text: &str) -> io::Result<()> {
    replace(path, text)?;
    replace(&beside(path, ".bak"), text)
}

/// Reads what `save` wrote, from the backup if the file is gone or damaged.
pub fn load<T: DeserializeOwned>(path: &Path) -> Option<T> {
    [path.to_path_buf(), beside(path, ".bak")]
        .iter()
        .find_map(|p| serde_json::from_str(&std::fs::read_to_string(p).ok()?).ok())
}

/// Whether `save` ever wrote there, whatever state the file is in now.
pub fn saved(path: &Path) -> bool {
    path.exists() || beside(path, ".bak").exists()
}

/// What ended or stopped answering, as far as the browser cares.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failed {
    /// The whole engine: every view is dead.
    Engine,
    /// The process that draws one view.
    Page,
}

/// How often the engine has been started again.
#[derive(Default)]
pub struct Restarts {
    at: Vec<Instant>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Restart {
    Yes,
    /// Another view telling of the same end.
    Already,
    /// It keeps ending.
    GiveUp,
}

impl Restarts {
    pub fn ask(&mut self, now: Instant) -> Restart {
        let since = |at: &Instant| now.saturating_duration_since(*at);
        if self.at.last().is_some_and(|at| since(at).as_secs() < 3) {
            return Restart::Already;
        }
        self.at.retain(|at| since(at) < Duration::from_secs(60));
        if self.at.len() >= 3 {
            return Restart::GiveUp;
        }
        self.at.push(now);
        Restart::Yes
    }
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Shown in place of a page whose process ended. Its own button, and the browser's reload,
/// both go back to the page.
pub fn crash_page(language: &str, url: &str) -> String {
    let shown = escape(url);
    let quoted = serde_json::Value::from(url)
        .to_string()
        .replace('<', "\\u003c");
    format!(
        "<!doctype html><html lang=\"{language}\"><meta charset=\"utf-8\"><title>{title}</title>\
<style>body{{background:#0d1130;color:#e8ebff;font:16px system-ui;text-align:center;padding:18vh 24px}}\
a{{display:inline-block;margin-top:16px;padding:10px 28px;border-radius:20px;background:#5b6cff;color:#fff;text-decoration:none}}\
p{{overflow-wrap:anywhere;opacity:.7}}</style>\
<h1>{heading}</h1><p>{shown}</p><a href=\"{shown}\">{reload}</a>\
<script>if(performance.getEntriesByType('navigation')[0]?.type==='reload')location.replace({quoted})</script>",
        title = escape(&lang::tr(language, "Page stopped")),
        heading = escape(&lang::tr(language, "This page stopped working")),
        reload = escape(&lang::tr(language, "Reload")),
    )
}

/// What to tell someone when the browser cannot start.
pub fn start_message(language: &str, runtime_missing: bool, error: &str) -> String {
    if runtime_missing {
        lang::tr(
            language,
            "Featherfall needs the Microsoft Edge WebView2 Runtime, which is not on this PC.\n\n\
             Open Microsoft's download page now? Install the \"Evergreen\" runtime, then start \
             Featherfall again.",
        )
    } else {
        lang::tr(language, "Featherfall could not start.\n\n{error}").replace("{error}", error)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_damaged_file_comes_back_from_the_backup() {
        let folder = std::env::temp_dir().join(format!("ff-recover-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("saved.json");
        assert_eq!(load::<Vec<u8>>(&path), None);
        assert!(!saved(&path));
        save(&path, "[1]").unwrap();
        save(&path, "[1,2]").unwrap();
        assert_eq!(load::<Vec<u8>>(&path), Some(vec![1, 2]));
        std::fs::write(&path, "[1,").unwrap();
        assert_eq!(load::<Vec<u8>>(&path), Some(vec![1, 2]));
        std::fs::remove_file(&path).unwrap();
        assert!(saved(&path), "the backup tells of it");
        assert_eq!(load::<Vec<u8>>(&path), Some(vec![1, 2]));
        // Saving repairs the file, and leaves nothing half-written behind.
        save(&path, "[3]").unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "[3]");
        assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 2);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn the_engine_is_not_restarted_for_ever() {
        let mut restarts = Restarts::default();
        let start = Instant::now();
        let at = |s| start + Duration::from_secs(s);
        assert_eq!(restarts.ask(at(0)), Restart::Yes);
        assert_eq!(restarts.ask(at(1)), Restart::Already);
        assert_eq!(restarts.ask(at(10)), Restart::Yes);
        assert_eq!(restarts.ask(at(20)), Restart::Yes);
        assert_eq!(restarts.ask(at(30)), Restart::GiveUp);
        assert_eq!(restarts.ask(at(90)), Restart::Yes);
    }

    #[test]
    fn the_crash_page_cannot_be_broken_out_of() {
        let page = crash_page("en", "https://a.example/\"></a><script>alert(1)</script>");
        assert_eq!(page.matches("<script>").count(), 1);
        assert!(!page.contains("\"></a><script>"));
    }
}
