//! What the program is started with. Windows hands a double-clicked file over as a plain
//! path, which must not be taken for an address, or worse, a search.

use std::path::Path;

/// Leaves addresses for the browser that is already running.
pub fn hand_over(folder: &Path, urls: &[String]) -> std::io::Result<()> {
    if urls.is_empty() {
        return Ok(());
    }
    let inbox = folder.join("inbox");
    std::fs::create_dir_all(&inbox)?;
    let name = std::process::id().to_string();
    let part = inbox.join(format!("{name}.part"));
    std::fs::write(&part, urls.join("\n"))?;
    // Only a finished file is read.
    std::fs::rename(part, inbox.join(format!("{name}.open")))
}

/// Takes what was left, each once. Only web addresses and files.
pub fn handed_over(folder: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(folder.join("inbox")) else {
        return Vec::new();
    };
    let mut urls = Vec::new();
    for path in entries.filter_map(Result::ok).map(|e| e.path()) {
        if path.extension().is_none_or(|e| e != "open") {
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        if std::fs::remove_file(&path).is_ok() {
            urls.extend(
                text.lines()
                    // Windows passes an address as it was written, capitals and all.
                    .filter(|l| {
                        let lower = l.to_ascii_lowercase();
                        crate::model::is_web(&lower) || lower.starts_with("file://")
                    })
                    .map(String::from),
            );
        }
    }
    urls
}

/// A file's path as a `file:` address; anything that is not a file stays as it is.
pub fn argument(arg: &str) -> String {
    let path = Path::new(arg);
    match std::path::absolute(path) {
        Ok(full) if path.is_file() => file_url(&full.to_string_lossy()),
        _ => arg.to_string(),
    }
}

fn file_url(path: &str) -> String {
    let path = path.replace('\\', "/");
    // A share (`//server/name`) names its host; anything else has none.
    let (start, rest) = match path.strip_prefix("//") {
        Some(share) => ("file://", share),
        None => ("file:///", path.trim_start_matches('/')),
    };
    let mut out = String::from(start);
    for byte in rest.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~/:!$&'()+,;=@".contains(&byte) {
            out.push(char::from(byte));
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::to_url;

    #[test]
    fn paths_become_file_addresses_and_stay_them() {
        let url = file_url(r"C:\My pages\a#1%.html");
        assert_eq!(url, "file:///C:/My%20pages/a%231%25.html");
        assert_eq!(to_url(&url, "duckduckgo"), url);
        assert_eq!(file_url(r"\\pc\share\a.htm"), "file://pc/share/a.htm");
    }

    #[test]
    fn a_second_start_hands_its_address_over_once() {
        let folder = std::env::temp_dir().join(format!("ff-inbox-{}", std::process::id()));
        let urls = ["HTTPS://a.example/".to_string(), "javascript:x".to_string()];
        hand_over(&folder, &urls).unwrap();
        assert_eq!(handed_over(&folder), ["HTTPS://a.example/"]);
        assert!(handed_over(&folder).is_empty());
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn addresses_are_left_alone() {
        for arg in ["https://example.com/a", "example.com", "some words"] {
            assert_eq!(argument(arg), arg);
        }
        assert!(argument("Cargo.toml").starts_with("file:///"));
    }
}
