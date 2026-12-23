//! What the program is started with. Windows hands a double-clicked file over as a plain
//! path, which must not be taken for an address, or worse, a search.

use std::path::Path;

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
    fn addresses_are_left_alone() {
        for arg in ["https://example.com/a", "example.com", "some words"] {
            assert_eq!(argument(arg), arg);
        }
        assert!(argument("Cargo.toml").starts_with("file:///"));
    }
}
