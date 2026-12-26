//! Brings in bookmarks from a file another browser exported, and writes and reads Featherfall's
//! own settings. It only ever sees the text of a file the person picked: it opens nothing.
//!
//! Both kinds of file may come from anyone, so everything in them is checked.

// Nothing in the window calls this yet.

use std::collections::HashSet;

use serde_json::{Map, Value, json};

use crate::model::{Saved, Settings, is_web};

/// The biggest file read. Exports with icons run to a few megabytes.
pub const LARGEST: usize = 16 * 1024 * 1024;
/// Most bookmarks taken from one file.
const MOST: usize = 10_000;
const LONGEST_URL: usize = 4096;
const LONGEST_NAME: usize = 300;
/// Folder names are repeated for every bookmark in them: they are kept short, and few deep,
/// so that a small file cannot take hundreds of megabytes.
const LONGEST_FOLDER: usize = 80;
const DEEPEST: usize = 16;
/// Settings a file may neither carry nor change: they decide where traffic goes and what code
/// runs, and only the person at the keyboard sets those.
const OWN: [&str; 3] = ["proxy_on", "proxy", "extensions"];

#[derive(Debug, PartialEq)]
pub struct Bookmark {
    pub title: String,
    pub url: String,
    /// The folders it lay in, outermost first.
    pub folders: Vec<String>,
}

#[derive(Debug, PartialEq)]
pub enum Refused {
    TooBig,
    /// Not a settings file of Featherfall.
    NotOurs,
}

/// The bookmarks in an exported bookmarks file (the "Netscape" HTML every browser writes).
/// Only web addresses are kept, each once.
pub fn bookmarks(html: &str) -> Result<Vec<Bookmark>, Refused> {
    if html.len() > LARGEST {
        return Err(Refused::TooBig);
    }
    let mut found = Vec::new();
    let mut seen = HashSet::new();
    // One entry for each open list: its folder's name, if it has one.
    let mut lists: Vec<Option<String>> = Vec::new();
    // Lists nested deeper than is kept track of.
    let mut beyond = 0usize;
    let mut folder = None;
    let mut rest = html;
    while found.len() < MOST
        && let Some(start) = rest.find('<')
    {
        rest = &rest[start + 1..];
        if let Some(comment) = rest.strip_prefix("!--") {
            rest = comment.find("-->").map_or("", |end| &comment[end + 3..]);
            continue;
        }
        let Some(end) = tag_end(rest) else { break };
        let tag = &rest[..end];
        rest = &rest[end + 1..];
        let (name, attributes) = tag.split_at(
            tag.find(|c: char| c.is_ascii_whitespace())
                .unwrap_or(tag.len()),
        );
        let text = || clean(&rest[..rest.find('<').unwrap_or(rest.len())]);
        match name.to_ascii_lowercase().as_str() {
            "h3" => folder = Some(text().chars().take(LONGEST_FOLDER).collect()),
            "dl" if lists.len() < DEEPEST => lists.push(folder.take()),
            "dl" => beyond += 1,
            "/dl" if beyond > 0 => beyond -= 1,
            "/dl" => {
                lists.pop();
            }
            "a" => {
                let Some(url) = attribute(attributes, "href").map(|u| decode(u).trim().to_string())
                else {
                    continue;
                };
                let lower = url.to_ascii_lowercase();
                if !is_web(&lower)
                    || url.len() > LONGEST_URL
                    || url.contains(|c: char| c.is_control() || c.is_whitespace())
                    || !seen.insert(url.clone())
                {
                    continue;
                }
                let scheme = url.find("://").unwrap_or(0);
                let url = format!("{}{}", &lower[..scheme], &url[scheme..]);
                let title = text();
                found.push(Bookmark {
                    title: if title.is_empty() { url.clone() } else { title },
                    url,
                    folders: lists.iter().flatten().cloned().collect(),
                });
            }
            _ => {}
        }
    }
    Ok(found)
}

/// Where the tag that starts `text` ends. A `>` inside quotes is part of a value.
fn tag_end(text: &str) -> Option<usize> {
    let mut quote = None;
    let mut before = b' ';
    for (i, byte) in text.bytes().enumerate() {
        match quote {
            Some(q) if byte == q => quote = None,
            Some(_) => {}
            None if byte == b'>' => return Some(i),
            None if (byte == b'"' || byte == b'\'') && before == b'=' => quote = Some(byte),
            None => {}
        }
        if !byte.is_ascii_whitespace() {
            before = byte;
        }
    }
    None
}

/// The value of one attribute, from what follows a tag's name.
fn attribute<'a>(mut text: &'a str, wanted: &str) -> Option<&'a str> {
    loop {
        text = text.trim_start_matches(|c: char| c.is_ascii_whitespace() || c == '/');
        if text.is_empty() {
            return None;
        }
        let end = text
            .find(|c: char| c.is_ascii_whitespace() || c == '=')
            .unwrap_or(text.len());
        let (name, after) = text.split_at(end);
        let after = after.trim_start();
        let Some(value) = after.strip_prefix('=') else {
            text = after;
            continue;
        };
        let value = value.trim_start();
        let (value, after) = match value.chars().next() {
            Some(q @ ('"' | '\'')) => value[1..].split_once(q)?,
            _ => value.split_at(
                value
                    .find(|c: char| c.is_ascii_whitespace())
                    .unwrap_or(value.len()),
            ),
        };
        if name.eq_ignore_ascii_case(wanted) {
            return Some(value);
        }
        text = after;
    }
}

/// Turns `&amp;` and its like back into their characters.
fn decode(mut text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    while let Some(at) = text.find('&') {
        out.push_str(&text[..at]);
        text = &text[at + 1..];
        let known = text
            .bytes()
            .take(10)
            .position(|b| b == b';')
            .and_then(|end| {
                let c = match &text[..end] {
                    "amp" => '&',
                    "lt" => '<',
                    "gt" => '>',
                    "quot" => '"',
                    "apos" => '\'',
                    name => {
                        let number = name.strip_prefix('#')?;
                        let code = match number.strip_prefix(['x', 'X']) {
                            Some(hex) => u32::from_str_radix(hex, 16).ok()?,
                            None => number.parse().ok()?,
                        };
                        char::from_u32(code)?
                    }
                };
                Some((c, end))
            });
        match known {
            Some((c, end)) => {
                out.push(c);
                text = &text[end + 1..];
            }
            None => out.push('&'),
        }
    }
    out.push_str(text);
    out
}

/// A name as shown: one line, not endless.
fn clean(text: &str) -> String {
    decode(text)
        .split(|c: char| c.is_whitespace() || c.is_control())
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(LONGEST_NAME)
        .collect()
}

/// The settings and shortcuts as the text of a file the person can keep.
pub fn export_settings(saved: &Saved) -> String {
    let mut settings = as_map(&saved.settings);
    for name in OWN {
        settings.remove(name);
    }
    let file = json!({
        "featherfall": 1,
        "settings": settings,
        "shortcuts": saved.shortcuts,
    });
    format!("{file:#}")
}

fn as_map(settings: &Settings) -> Map<String, Value> {
    match serde_json::to_value(settings) {
        Ok(Value::Object(map)) => map,
        _ => Map::new(),
    }
}

/// Takes over what is good in a settings file. What it does not name, or names wrongly, stays
/// as it is; so do the open tabs. Nothing changes if the file is refused.
pub fn import_settings(text: &str, saved: &mut Saved) -> Result<(), Refused> {
    if text.len() > LARGEST {
        return Err(Refused::TooBig);
    }
    let file: Value = serde_json::from_str(text).map_err(|_| Refused::NotOurs)?;
    if file["featherfall"] != 1 {
        return Err(Refused::NotOurs);
    }
    if let Some(given) = file["settings"].as_object() {
        let now = as_map(&saved.settings);
        for (name, value) in given {
            // The same kind of value as ours, then the same rules as the settings page.
            let Some(ours) = now.get(name) else { continue };
            if OWN.contains(&name.as_str())
                || std::mem::discriminant(ours) != std::mem::discriminant(value)
            {
                continue;
            }
            match value {
                Value::String(text) => saved.settings.set(name, text),
                Value::Bool(_) | Value::Number(_) | Value::Object(_) => {
                    saved.settings.set(name, &value.to_string());
                }
                _ => {}
            }
        }
    }
    if let Some(given) = file["shortcuts"].as_array() {
        let mut fresh = Saved {
            shortcuts: Vec::new(),
            ..saved.clone()
        };
        for site in given.iter().filter_map(Value::as_str) {
            let strange = |c: char| c.is_control() || "<>\"'`\\@".contains(c);
            if !site.contains(strange) {
                fresh.add_shortcut(site);
            }
        }
        // A list with nothing usable is more likely broken than meant.
        if !fresh.shortcuts.is_empty() || given.is_empty() {
            saved.shortcuts = fresh.shortcuts;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str = r#"<!DOCTYPE NETSCAPE-Bookmark-file-1>
<!-- <A HREF="https://hidden.example/">no</A> -->
<TITLE>Bookmarks</TITLE>
<DL><p>
    <DT><H3 ADD_DATE="1">Birds &amp; sky</H3>
    <DL><p>
        <DT><a ADD_DATE="2" ICON="data:image/png;base64,AA==" href="HTTPS://a.example/?q=1&amp;r=2" >Swift
            &#x2764; &lt;b&gt;</a>
        <DT><A HREF='http://b.example/x>y'></A>
        <DT><A HREF="javascript:alert(1)">bad</A>
        <DT><A HREF="&#106;avascript:alert(1)">bad</A>
        <DT><A HREF="file:///C:/secret">bad</A>
    </DL><p>
    <DT><A data-href="https://wrong.example/" HREF="https://c.example/">C</A>
    <DT><A HREF="https://c.example/">again</A>
</DL><p>"#;

    #[test]
    fn takes_web_bookmarks_with_their_folders() {
        let found = bookmarks(FILE).unwrap();
        let urls: Vec<&str> = found.iter().map(|b| b.url.as_str()).collect();
        assert_eq!(
            urls,
            [
                "https://a.example/?q=1&r=2",
                "http://b.example/x>y",
                "https://c.example/"
            ]
        );
        assert_eq!(found[0].title, "Swift \u{2764} <b>");
        assert_eq!(found[0].folders, ["Birds & sky"]);
        assert_eq!(found[1].title, "http://b.example/x>y");
        assert!(found[2].folders.is_empty());
    }

    #[test]
    fn broken_and_huge_files_do_no_harm() {
        for broken in [
            "",
            "<",
            "<a href=\"https://x",
            "<a href=>",
            "</dl></dl>&",
            "<!--",
            "<a 'é=&#99999999;'>é",
        ] {
            assert!(bookmarks(broken).unwrap().is_empty(), "{broken}");
        }
        assert_eq!(bookmarks(&" ".repeat(LARGEST + 1)), Err(Refused::TooBig));
        let deep = format!(
            "{}<a href=https://d.example/>d</a>",
            "<h3>f</h3><dl>".repeat(100)
        );
        assert_eq!(bookmarks(&deep).unwrap()[0].folders.len(), DEEPEST);
    }

    #[test]
    fn settings_go_out_and_come_back() {
        let mut saved = Saved::at_start(None, true);
        saved.settings.set("theme", "sea");
        saved.settings.set("custom.sky", "#123456");
        saved.settings.set("bar_size", "125");
        saved.settings.set("sleep_after", "90");
        saved.settings.set("blocker", "false");
        saved.settings.set("proxy", "10.0.0.1:80");
        saved.tabs.push("https://private.example/".into());
        saved.shortcuts = vec!["b.org".into(), "a.org".into()];
        let text = export_settings(&saved);
        assert!(!text.contains("10.0.0.1") && !text.contains("private.example"));
        let mut other = Saved::at_start(None, true);
        import_settings(&text, &mut other).unwrap();
        assert_eq!(other.shortcuts, ["b.org", "a.org"]);
        let mut expected = saved.settings.clone();
        expected.proxy = String::new();
        assert_eq!(other.settings, expected);
    }

    #[test]
    fn a_file_cannot_set_what_it_should_not() {
        let mut saved = Saved::at_start(None, true);
        let before = saved.clone();
        for bad in ["", "[]", "{}", "{\"featherfall\":2}"] {
            assert_eq!(import_settings(bad, &mut saved), Err(Refused::NotOurs));
        }
        let file = r#"{"featherfall":1,
            "settings":{"proxy":"evil.example:80","proxy_on":true,"extensions":true,
                "blocker":"no","theme":"<script>","sleep_after":-5,"nothing":1},
            "shortcuts":["<img src=x>.com","a b","me@evil.example"],
            "tabs":["https://evil.example/"]}"#;
        import_settings(file, &mut saved).unwrap();
        assert_eq!(saved.settings, before.settings);
        assert_eq!(saved.shortcuts, before.shortcuts);
        assert!(saved.tabs.is_empty());
    }

    #[test]
    fn folder_names_stay_small() {
        let level = format!("<h3>{}</h3><dl>", "𝔘".repeat(5000));
        let file = format!("{}<a href=https://d.example/>d</a>", level.repeat(100));
        let folders = &bookmarks(&file).unwrap()[0].folders;
        let bytes: usize = folders.iter().map(String::len).sum();
        assert!(bytes <= DEEPEST * LONGEST_FOLDER * 4);
        for odd in [
            "<a ====>",
            "<a href='é",
            "<a/href=https://x>",
            "&#x;&#xD800;&é;&",
            "<é>",
        ] {
            let _ = bookmarks(odd);
        }
        let mut saved = Saved::at_start(None, true);
        let nested = "[".repeat(100_000);
        assert_eq!(import_settings(&nested, &mut saved), Err(Refused::NotOurs));
    }
}
