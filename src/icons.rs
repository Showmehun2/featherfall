//! Websites' own icons, as the sites themselves give them, kept in the data folder.

use std::collections::HashMap;
use std::path::PathBuf;

const MOST: usize = 200;
const LARGEST: usize = 90_000;

#[derive(Default)]
pub struct Icons {
    all: HashMap<String, String>,
    file: PathBuf,
}

impl Icons {
    pub fn load(file: PathBuf) -> Self {
        let all = std::fs::read_to_string(&file)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default();
        Self { all, file }
    }

    pub fn get(&self, key: &str) -> Option<&String> {
        self.all.get(key)
    }

    pub fn keep(&mut self, key: &str, data: &str) {
        if key.is_empty() || data.len() > LARGEST || self.all.get(key).is_some_and(|d| d == data) {
            return;
        }
        if self.all.len() >= MOST
            && !self.all.contains_key(key)
            && let Some(other) = self.all.keys().next().cloned()
        {
            self.all.remove(&other);
        }
        self.all.insert(key.into(), data.into());
        if let Ok(text) = serde_json::to_string(&self.all)
            && let Err(e) = std::fs::write(&self.file, text)
        {
            eprintln!("featherfall: {e}");
        }
    }

    pub fn clear(&mut self) {
        self.all.clear();
        // It may not be there.
        let _ = std::fs::remove_file(&self.file);
    }
}

/// A picture as a `data:` address, or `None` if the bytes are not a picture.
pub fn data_url(bytes: &[u8]) -> Option<String> {
    let start = bytes.trim_ascii_start();
    let kind = if bytes.starts_with(b"\x89PNG") {
        "image/png"
    } else if bytes.starts_with(&[0, 0, 1, 0]) {
        "image/x-icon"
    } else if bytes.starts_with(b"GIF8") {
        "image/gif"
    } else if bytes.starts_with(&[0xff, 0xd8, 0xff]) {
        "image/jpeg"
    } else if start.starts_with(b"<svg") {
        "image/svg+xml"
    } else {
        return None;
    };
    Some(format!("data:{kind};base64,{}", base64(bytes)))
}

fn base64(bytes: &[u8]) -> String {
    const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = (0..3).fold(0, |n, i| n << 8 | u32::from(*chunk.get(i).unwrap_or(&0)));
        for i in 0..4 {
            out.push(if i <= chunk.len() {
                char::from(ABC[(n >> (18 - 6 * i)) as usize & 63])
            } else {
                '='
            });
        }
    }
    out
}

/// Asks a site for its icon. Only the site itself is asked.
pub fn fetch(site: &str) -> Option<String> {
    let host = site.split(['/', '?', '#']).next()?;
    let agent = crate::blocker::agent();
    let bytes = agent
        .get(format!("https://{host}/favicon.ico"))
        .call()
        .ok()?
        .body_mut()
        .with_config()
        .limit(64_000)
        .read_to_vec()
        .ok()?;
    data_url(&bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_pictures_become_addresses() {
        assert_eq!(
            data_url(b"GIF8ab").unwrap(),
            "data:image/gif;base64,R0lGOGFi"
        );
        assert_eq!(base64(b"a"), "YQ==");
        assert_eq!(base64(b"ab"), "YWI=");
        assert!(data_url(b"<!doctype html>").is_none());
    }
}
