//! Websites' own icons, as the sites themselves give them, kept in the data folder.

use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};

use base64::Engine;

const MOST: usize = 200;
const LARGEST: usize = 90_000;
/// The most bytes of a picture that is fetched: as a `data:` address it then still fits.
const PICTURE: u64 = 64_000;
/// How much of a home page is read: the icons are named near its start.
const PAGE: u64 = 200_000;
/// How wide an icon is wanted, in pixels: sharp, and not so wide that it takes much memory.
const WANTED: RangeInclusive<u32> = 96..=256;
/// Wider than this one is not taken at all: each of its pixels takes four bytes.
const WIDEST: u32 = 1024;
/// A shortcut whose icon is narrower than this is asked about again.
const SHARP: u32 = 64;
/// How many of the icons a page names are asked for, at most.
const TRIES: usize = 4;
/// How much of one tag is read, so that unclosed quotes cannot make a page take for ever.
const TAG: usize = 4_096;
/// The width of a drawing (SVG), which is sharp at any size.
const DRAWING: u32 = u32::MAX;

#[derive(Default)]
pub struct Icons {
    all: HashMap<String, String>,
    file: PathBuf,
    /// Counts the changes.
    version: u64,
}

impl Icons {
    /// The icons kept in `folder`. Those of before were small: their file is removed, so
    /// that the shortcuts' are asked for once more.
    pub fn load(folder: &Path) -> Self {
        // It may not be there.
        let _ = std::fs::remove_file(folder.join("icons.json"));
        let file = folder.join("icons2.json");
        let all = std::fs::read_to_string(&file)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default();
        Self {
            all,
            file,
            version: 0,
        }
    }

    pub fn get(&self, key: &str) -> Option<&String> {
        self.all.get(key)
    }

    /// Whether the icon kept is wide enough to look sharp.
    pub fn sharp(&self, key: &str) -> bool {
        self.all.get(key).is_some_and(|d| width_of(d) >= SHARP)
    }

    /// Another number after every change.
    pub fn version(&self) -> u64 {
        self.version
    }

    pub fn keep(&mut self, key: &str, data: &str) {
        if key.is_empty() || data.len() > LARGEST {
            return;
        }
        if let Some(old) = self.all.get(key) {
            let (was, is) = (width_of(old), width_of(data));
            // Never a narrower one over a wider one. Nor, where the old one is sharp, one
            // wider than wanted: that only takes more memory.
            let costlier = is > was && was >= *WANTED.start() && is > *WANTED.end();
            if old == data || is < was || costlier {
                return;
            }
        }
        if self.all.len() >= MOST
            && !self.all.contains_key(key)
            // A narrow one makes way, so that the shortcuts' wide ones stay.
            && let Some(other) = self.all.iter().min_by_key(|(_, d)| width_of(d))
        {
            let other = other.0.clone();
            self.all.remove(&other);
        }
        self.all.insert(key.into(), data.into());
        self.version += 1;
        if let Ok(text) = serde_json::to_string(&self.all)
            && let Err(e) = std::fs::write(&self.file, text)
        {
            eprintln!("featherfall: {e}");
        }
    }

    pub fn clear(&mut self) {
        self.all.clear();
        self.version += 1;
        // It may not be there.
        let _ = std::fs::remove_file(&self.file);
    }
}

/// What sort of picture the bytes are, or `None` if they are not one.
fn kind(bytes: &[u8]) -> Option<&'static str> {
    let start = bytes.trim_ascii_start();
    // A drawing may begin with a note that it is XML.
    let drawing = start.starts_with(b"<svg")
        || (start.starts_with(b"<?xml")
            && start[..start.len().min(1024)]
                .windows(4)
                .any(|w| w == b"<svg"));
    Some(if bytes.starts_with(b"\x89PNG") {
        "image/png"
    } else if bytes.starts_with(&[0, 0, 1, 0]) {
        "image/x-icon"
    } else if bytes.starts_with(b"GIF8") {
        "image/gif"
    } else if bytes.starts_with(&[0xff, 0xd8, 0xff]) {
        "image/jpeg"
    } else if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
        "image/webp"
    } else if drawing {
        "image/svg+xml"
    } else {
        return None;
    })
}

/// A picture as a `data:` address, or `None` if the bytes are not a picture.
pub fn data_url(bytes: &[u8]) -> Option<String> {
    Some(format!("data:{};base64,{}", kind(bytes)?, base64(bytes)))
}

/// How wide a picture is, in pixels, as its header says; 0 where that is not read.
fn width(bytes: &[u8]) -> u32 {
    // The number in `len` bytes from `at`, the least one first.
    let number = |at: usize, len: usize| {
        let part = bytes.get(at..at + len).unwrap_or_default();
        part.iter().rev().fold(0, |n, &b| n << 8 | u32::from(b))
    };
    match kind(bytes) {
        Some("image/png") => bytes
            .get(16..20)
            .map_or(0, |part| part.iter().fold(0, |n, &b| n << 8 | u32::from(b))),
        // The widest of the pictures it holds, where 0 stands for 256.
        Some("image/x-icon") => (0..number(4, 2) as usize)
            .filter_map(|i| bytes.get(6 + 16 * i))
            .map(|&w| if w == 0 { 256 } else { u32::from(w) })
            .max()
            .unwrap_or(0),
        Some("image/gif") => number(6, 2),
        Some("image/webp") => match bytes.get(12..16) {
            // Lossy, lossless, and with more in it.
            Some(b"VP8 ") => number(26, 2) & 0x3fff,
            Some(b"VP8L") => (number(21, 2) & 0x3fff) + 1,
            Some(b"VP8X") => number(24, 3) + 1,
            _ => 0,
        },
        Some("image/svg+xml") => DRAWING,
        _ => 0,
    }
}

/// The same of a picture kept as a `data:` address.
fn width_of(data: &str) -> u32 {
    let Some((head, body)) = data.split_once(',') else {
        return 0;
    };
    if head.starts_with("data:image/svg+xml") {
        return DRAWING;
    }
    // The header is enough: about the first kilobyte.
    let body = body.get(..body.len().min(1368)).unwrap_or_default();
    let engine = base64::engine::general_purpose::STANDARD;
    width(&engine.decode(body).unwrap_or_default())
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

fn host_of(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    rest.split(['/', '?', '#']).next().unwrap_or_default()
}

/// Where a redirect from `host` may lead: an https address of the same site.
fn same_site(host: &str, to: &str) -> Option<String> {
    let base = host.strip_prefix("www.").unwrap_or(host);
    if to.starts_with('/') && !to.starts_with("//") {
        return Some(format!("https://{host}{to}"));
    }
    let next = host_of(to.strip_prefix("https://")?);
    (next == base || next.strip_suffix(base).is_some_and(|s| s.ends_with('.'))).then(|| to.into())
}

/// The https address that `to`, written on the page at `base`, stands for. `None` for what
/// is not an address on the web, such as a `data:` one.
fn join(base: &str, to: &str) -> Option<String> {
    let to = to.trim();
    if to.is_empty() {
        return None;
    }
    // A colon before any slash ends the name of a scheme.
    if let Some((scheme, rest)) = to.split_once(':')
        && !scheme.contains(['/', '?', '#'])
    {
        let web = scheme.eq_ignore_ascii_case("https") || scheme.eq_ignore_ascii_case("http");
        return web.then(|| format!("https:{rest}"));
    }
    if to.starts_with("//") {
        return Some(format!("https:{to}"));
    }
    let host = host_of(base);
    let rest = base.split_once("://").map_or(base, |(_, r)| r);
    let path = rest[host.len()..]
        .split(['?', '#'])
        .next()
        .unwrap_or_default();
    // Beside the page, unless it starts at the site's root.
    let folder = match path.rfind('/') {
        _ if to.starts_with('/') => "",
        Some(last) => &path[..=last],
        None => "/",
    };
    let to = to.strip_prefix("./").unwrap_or(to);
    Some(format!("https://{host}{folder}{to}"))
}

/// The attributes of a tag, read from just after its name to its end.
fn attributes(mut rest: &str) -> HashMap<String, String> {
    let space = |c: char| c.is_ascii_whitespace();
    let mut found = HashMap::new();
    loop {
        rest = rest.trim_start_matches(|c: char| space(c) || c == '/');
        let mut letters = rest.char_indices();
        // The tag ends here, or the page does.
        if letters.next().is_none_or(|(_, c)| c == '>') {
            return found;
        }
        // The first letter is the name's even if it is a `=`, so that this goes forward.
        let end = letters
            .find(|&(_, c)| space(c) || matches!(c, '=' | '/' | '>'))
            .map_or(rest.len(), |(i, _)| i);
        let name = rest[..end].to_ascii_lowercase();
        rest = rest[end..].trim_start_matches(space);
        let mut value = "";
        if let Some(after) = rest.strip_prefix('=') {
            let after = after.trim_start_matches(space);
            if let Some(quote) = after.chars().next().filter(|&c| c == '"' || c == '\'') {
                let inner = &after[1..];
                (value, rest) = inner.split_once(quote).unwrap_or((inner, ""));
            } else {
                let end = after
                    .find(|c: char| space(c) || c == '>')
                    .unwrap_or(after.len());
                (value, rest) = after.split_at(end);
            }
        }
        // Of two by one name the first counts, as in a browser. Then the few character
        // references that turn up in addresses are put back.
        found.entry(name).or_insert_with(|| {
            value
                .replace("&#x2F;", "/")
                .replace("&#47;", "/")
                .replace("&amp;", "&")
        });
    }
}

/// The icons a page names in its `<link>` tags: the address of each and how wide the page
/// says it is (0 where it does not). `base` is the page's own address.
fn links(page: &str, base: &str) -> Vec<(String, u32)> {
    // The same text in small letters, byte for byte, to search in.
    let small = page.to_ascii_lowercase();
    let mut found = Vec::new();
    let mut at = 0;
    while let Some(next) = small[at..].find('<') {
        at += next;
        let rest = &small[at..];
        // What stands in a comment or a script is not said by the page.
        let unread = [
            ("<!--", "-->"),
            ("<script", "</script"),
            ("<style", "</style"),
        ]
        .into_iter()
        .find(|(open, _)| rest.starts_with(open));
        if let Some((open, close)) = unread {
            at += rest[open.len()..]
                .find(close)
                .map_or(rest.len(), |end| open.len() + end + close.len());
            continue;
        }
        at += 1;
        let link = rest
            .strip_prefix("<link")
            .is_some_and(|r| r.starts_with(|c: char| c.is_ascii_whitespace() || c == '/'));
        if !link {
            continue;
        }
        let start = at + "link".len();
        let tag = attributes(&page[start..page.floor_char_boundary(start + TAG)]);
        let of = |name: &str| tag.get(name).map_or("", String::as_str);
        let rel = of("rel").to_ascii_lowercase();
        let mut kinds = rel.split_ascii_whitespace();
        let touch = kinds.clone().any(|k| k.starts_with("apple-touch-icon"));
        if !touch && !kinds.any(|k| k == "icon") {
            continue;
        }
        let Some(url) = join(base, of("href")) else {
            continue;
        };
        let path = url.split(['?', '#']).next().unwrap_or_default();
        let drawing = of("type").eq_ignore_ascii_case("image/svg+xml")
            || path.to_ascii_lowercase().ends_with(".svg");
        let width = if drawing {
            DRAWING
        } else {
            of("sizes")
                .to_ascii_lowercase()
                .split_ascii_whitespace()
                .filter_map(|size| size.split_once('x')?.0.parse().ok())
                .max()
                // Apple's usual size, where a touch icon does not say.
                .unwrap_or(if touch { 180 } else { 0 })
        };
        found.push((url, width));
    }
    found
}

/// Less is better: the narrowest that is sharp and no wider than wanted, then a drawing,
/// then a wider one (it takes more memory), and last the widest of those too narrow.
fn rank(width: u32) -> (u8, u32) {
    match width {
        w if WANTED.contains(&w) => (0, w),
        DRAWING => (1, 0),
        w if w > *WANTED.end() => (2, w),
        w => (3, *WANTED.start() - w),
    }
}

/// The rank hoped of a named icon: one that does not say its width may be nearly enough.
fn hoped(width: u32) -> (u8, u32) {
    rank(if width == 0 {
        *WANTED.start() - 1
    } else {
        width
    })
}

/// Sharp and no wider than wanted: no need to look further.
fn good(best: &Option<(u32, String)>) -> bool {
    best.as_ref()
        .is_some_and(|&(width, _)| rank(width) <= rank(DRAWING))
}

/// Takes `bytes` if they are a picture that beats the best so far.
fn offer(best: &mut Option<(u32, String)>, bytes: &[u8]) {
    let width = width(bytes);
    if bytes.len() as u64 <= PICTURE
        && (width <= WIDEST || width == DRAWING)
        && best
            .as_ref()
            .is_none_or(|&(had, _)| rank(width) < rank(had))
        && let Some(data) = data_url(bytes)
    {
        *best = Some((width, data));
    }
}

/// The best icon of those a site offers, asking for as few as will do. `get` fetches an
/// address, reading little more than `limit` bytes, and says where it was found.
fn choose(
    host: &str,
    mut get: impl FnMut(&str, u64) -> Option<(String, Vec<u8>)>,
) -> Option<String> {
    let touch = format!("https://{host}/apple-touch-icon.png");
    let old = format!("https://{host}/favicon.ico");
    let mut best = None;
    // Many sites have one at this address, and most of those are just right.
    if let Some((_, bytes)) = get(&touch, PICTURE) {
        offer(&mut best, &bytes);
    }
    // Else the home page may name a better one.
    if !good(&best)
        && let Some((page, html)) = get(&format!("https://{host}/"), PAGE)
    {
        let mut named = links(&String::from_utf8_lossy(&html), &page);
        // Nothing is asked for twice.
        let mut seen = HashSet::from([touch.clone(), old.clone()]);
        named.retain(|(url, _)| seen.insert(url.clone()));
        named.sort_by_key(|&(_, width)| hoped(width));
        for (url, width) in named.into_iter().take(TRIES) {
            // They are in order: where one cannot beat what there is, no later one can.
            if best
                .as_ref()
                .is_some_and(|&(had, _)| hoped(width) >= rank(had))
            {
                break;
            }
            if let Some((_, bytes)) = get(&url, PICTURE) {
                offer(&mut best, &bytes);
            }
        }
    }
    // Last, the old favicon.
    if !good(&best)
        && let Some((_, bytes)) = get(&old, PICTURE)
    {
        offer(&mut best, &bytes);
    }
    best.map(|(_, data)| data)
}

/// Fetches an https address: at most `limit` bytes, and one more, by which a picture that
/// is too big shows. A redirect may not leave the site that was asked. No cookies go along,
/// and nothing says where we come from.
fn get(agent: &ureq::Agent, url: &str, limit: u64) -> Option<(String, Vec<u8>)> {
    let site = host_of(url);
    let mut at = url.to_string();
    for _ in 0..4 {
        let mut response = agent
            .get(&at)
            .config()
            .https_only(true)
            .max_redirects(0)
            .max_redirects_will_error(false)
            .build()
            .call()
            .ok()?;
        if response.status().is_redirection() {
            let to = response.headers().get("location")?.to_str().ok()?;
            at = same_site(site, &join(&at, to)?)?;
            continue;
        }
        let mut bytes = Vec::new();
        let body = response.body_mut().as_reader();
        body.take(limit + 1).read_to_end(&mut bytes).ok()?;
        return Some((at, bytes));
    }
    None
}

/// Asks a site for its icon: the site itself, and any address its home page names for one.
pub fn fetch(site: &str, proxy: Option<&str>) -> Option<String> {
    let agent = crate::blocker::agent(proxy)?;
    choose(host_of(site), |url, limit| get(&agent, url, limit))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redirects_stay_on_the_site() {
        assert!(same_site("a.example", "https://www.a.example/i.ico").is_some());
        assert!(same_site("www.a.example", "https://a.example/i.ico").is_some());
        assert!(same_site("a.example", "/i.ico").is_some());
        assert!(same_site("a.example", "https://evila.example/i.ico").is_none());
        assert!(same_site("a.example", "//b.example/i.ico").is_none());
        assert!(same_site("a.example", "http://a.example/i.ico").is_none());
    }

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

    fn png(width: u32) -> Vec<u8> {
        let mut bytes = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
        bytes.extend(width.to_be_bytes());
        bytes.extend(width.to_be_bytes());
        bytes
    }

    fn ico(widths: &[u8]) -> Vec<u8> {
        let mut bytes = vec![0, 0, 1, 0, widths.len() as u8, 0];
        for &w in widths {
            bytes.extend([w, w, 0, 0, 1, 0, 32, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        }
        bytes
    }

    fn webp(kind: &[u8; 4], body: &[u8]) -> Vec<u8> {
        let mut bytes = b"RIFF\0\0\0\0WEBP".to_vec();
        bytes.extend(kind);
        bytes.extend((body.len() as u32).to_le_bytes());
        bytes.extend(body);
        bytes
    }

    fn address(width: u32) -> String {
        data_url(&png(width)).unwrap()
    }

    fn empty_folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("ff-icons-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    #[test]
    fn the_width_is_read_from_the_header() {
        assert_eq!(width(&png(180)), 180);
        // The widest of the pictures an ICO holds; 0 stands for 256.
        assert_eq!(width(&ico(&[16, 48, 32])), 48);
        assert_eq!(width(&ico(&[16, 0])), 256);
        // The three kinds of WebP: lossy (300, with its scaling bits set), lossless and
        // with more in it.
        let lossy = webp(b"VP8 ", &[0, 0, 0, 0x9d, 1, 0x2a, 0x2c, 0x41, 0x2c, 0x01]);
        assert_eq!(width(&lossy), 300);
        let mut body = vec![0x2f];
        body.extend((119u32 | 119 << 14).to_le_bytes());
        assert_eq!(width(&webp(b"VP8L", &body)), 120);
        let extended = webp(b"VP8X", &[0x10, 0, 0, 0, 0x1f, 0, 0, 0x1f, 0, 0]);
        assert_eq!(width(&extended), 32);
        assert_eq!(width(b"GIF89a\x40\x00\x40\x00"), 64);
        // A drawing is sharp at any width.
        assert_eq!(
            width(b"<svg xmlns='http://www.w3.org/2000/svg'/>"),
            u32::MAX
        );
        assert_eq!(width(b"<?xml version='1.0'?>\n<svg/>"), u32::MAX);
        // What does not say.
        for bytes in [
            &b""[..],
            b"<!doctype html>",
            b"\x89PNG",
            b"RIFF\0\0\0\0WEBPVP8 ",
        ] {
            assert_eq!(width(bytes), 0, "{bytes:?}");
        }
        // The same from the address a picture is kept as, without decoding all of it.
        for bytes in [png(192), ico(&[32; 40]), extended] {
            assert_eq!(width_of(&data_url(&bytes).unwrap()), width(&bytes));
        }
        assert_eq!(width_of("data:image/svg+xml;base64,PHN2Zy8+"), u32::MAX);
        assert_eq!(width_of("data:image/png;base64,not base64"), 0);
        assert_eq!(width_of("data:image/png;base64,é"), 0);
    }

    #[test]
    fn webp_and_written_out_drawings_are_pictures_too() {
        let picture = data_url(&webp(b"VP8X", &[0; 10])).unwrap();
        assert!(picture.starts_with("data:image/webp;base64,"));
        let drawing = data_url(b"<?xml version='1.0'?><svg/>").unwrap();
        assert!(drawing.starts_with("data:image/svg+xml;base64,"));
        assert!(data_url(b"<?xml version='1.0'?><Error/>").is_none());
        assert!(data_url(b"RIFF\0\0\0\0WAVEfmt ").is_none());
    }

    #[test]
    fn the_icons_a_page_names_are_found() {
        let page = r#"<!doctype html><head>
<!-- <link rel="icon" href="/commented.png" sizes="96x96"> -->
<script>document.write('<link rel="icon" href="/scripted.png">')</script>
<link rel="stylesheet" href="/s.css">
<LINK REL="Shortcut Icon" HREF=/favicon.ico>
<link rel='icon' type='image/png' sizes='32x32' href='img/a.png?v=1&amp;w=2'>
<link sizes="16x16 48x48" rel="icon" href="//cdn.example.net/b.png" />
<link rel="apple-touch-icon" href="http://cdn.example.net/touch.png">
<link rel="apple-touch-icon-precomposed" sizes="120x120" href="https:&#x2F;&#x2F;cdn.example.net/pre.png">
<link rel="mask-icon" href="/mask.svg" color="black">
<link rel="icon" type="image/svg+xml" sizes="any" href="/v">
<link rel="icon" sizes="any" href="./w.SVG?x=1">
<link rel="icon" href="data:,">
<link rel="icon" href="">
<link rel="icon">
<linkx rel="icon" href="/x.png">
<p>café</p><link rel="icon" href="/é.png" title="a > b">
</head>"#;
        let found = links(page, "https://www.example.com/a/page.html?x=/y");
        let found: Vec<(&str, u32)> = found.iter().map(|(u, w)| (u.as_str(), *w)).collect();
        assert_eq!(
            found,
            [
                ("https://www.example.com/favicon.ico", 0),
                ("https://www.example.com/a/img/a.png?v=1&w=2", 32),
                ("https://cdn.example.net/b.png", 48),
                // A touch icon that does not say is taken for Apple's usual size.
                ("https://cdn.example.net/touch.png", 180),
                ("https://cdn.example.net/pre.png", 120),
                ("https://www.example.com/v", u32::MAX),
                ("https://www.example.com/a/w.SVG?x=1", u32::MAX),
                ("https://www.example.com/é.png", 0),
            ]
        );
        // Cut off in the middle, as a long page is: no panic, and nothing made up.
        for end in (0..page.len()).filter(|&at| page.is_char_boundary(at)) {
            links(&page[..end], "https://example.com");
        }
        assert_eq!(
            links("<link rel=icon href=i.png>", "https://example.com")[0].0,
            "https://example.com/i.png"
        );
    }

    #[test]
    fn the_narrowest_sharp_one_is_best() {
        let mut widths = [16, 512, 32, 256, 96, u32::MAX, 180, 400, 64, 0];
        widths.sort_by_key(|&w| rank(w));
        assert_eq!(widths, [96, 180, 256, u32::MAX, 400, 512, 64, 32, 16, 0]);
    }

    /// Chooses an icon for `a.example` from a site with these addresses, and tells what
    /// was asked for.
    fn choose_from(site: &[(&str, &[u8])]) -> (Option<String>, Vec<String>) {
        let mut asked = Vec::new();
        let best = choose("a.example", |url, _| {
            asked.push(url.replace("https://a.example", ""));
            site.iter()
                .find(|(path, _)| url == format!("https://a.example{path}"))
                .map(|(_, bytes)| (url.to_string(), bytes.to_vec()))
        });
        (best, asked)
    }

    #[test]
    fn a_good_touch_icon_is_enough() {
        let (best, asked) = choose_from(&[
            ("/apple-touch-icon.png", &png(180)),
            ("/favicon.ico", &ico(&[16])),
        ]);
        assert_eq!(best, Some(address(180)));
        assert_eq!(asked, ["/apple-touch-icon.png"]);
    }

    #[test]
    fn the_icons_the_home_page_names_come_next() {
        let page = br#"<link rel="shortcut icon" href="/favicon.ico">
<link rel="icon" href="/32.png" sizes="32x32">
<link rel="icon" href="/96.png" sizes="96x96">
<link rel="icon" href="/144.png" sizes="144x144">"#;
        let (best, asked) = choose_from(&[
            ("/", page),
            ("/32.png", &png(32)),
            ("/96.png", &png(96)),
            ("/144.png", &png(144)),
            ("/favicon.ico", &ico(&[16])),
        ]);
        assert_eq!(best, Some(address(96)));
        assert_eq!(asked, ["/apple-touch-icon.png", "/", "/96.png"]);
    }

    #[test]
    fn a_size_that_was_not_so_leads_to_the_next_one() {
        // Instagram says 192 of a picture 32 wide.
        let page = br#"<link rel="icon" sizes="152x152" href="/b.png">
<link rel="icon" sizes="96x96" href="/a.png">"#;
        let (best, asked) =
            choose_from(&[("/", page), ("/a.png", &png(32)), ("/b.png", &png(152))]);
        assert_eq!(best, Some(address(152)));
        assert_eq!(asked, ["/apple-touch-icon.png", "/", "/a.png", "/b.png"]);
    }

    #[test]
    fn a_needlessly_big_one_is_taken_only_for_want_of_better() {
        let big = png(400);
        let (best, asked) = choose_from(&[
            ("/apple-touch-icon.png", &big),
            ("/", b"<p>no icons here"),
            ("/favicon.ico", &png(32)),
        ]);
        assert_eq!(best, Some(address(400)));
        assert_eq!(asked, ["/apple-touch-icon.png", "/", "/favicon.ico"]);
        let page = br#"<link rel="icon" sizes="512x512" href="/512.png">
<link rel="icon" sizes="192x192" href="/192.png">"#;
        let (best, asked) = choose_from(&[
            ("/apple-touch-icon.png", &big),
            ("/", page),
            ("/192.png", &png(192)),
        ]);
        assert_eq!(best, Some(address(192)));
        assert_eq!(asked, ["/apple-touch-icon.png", "/", "/192.png"]);
    }

    #[test]
    fn a_small_one_is_better_than_none() {
        let (best, _) = choose_from(&[("/favicon.ico", &ico(&[16]))]);
        assert_eq!(best, data_url(&ico(&[16])));
        let page = br#"<link rel="icon" sizes="32x32" href="/32.png">"#;
        let (best, _) = choose_from(&[
            ("/", page),
            ("/32.png", &png(32)),
            ("/favicon.ico", &ico(&[16])),
        ]);
        assert_eq!(best, Some(address(32)));
        let (best, _) = choose_from(&[("/favicon.ico", b"<!doctype html>")]);
        assert_eq!(best, None);
    }

    #[test]
    fn huge_pictures_are_left_alone() {
        let mut heavy = png(180);
        heavy.resize(PICTURE as usize + 1, 0);
        for bytes in [&heavy, &png(4096)] {
            let (best, _) = choose_from(&[
                ("/apple-touch-icon.png", bytes),
                ("/favicon.ico", &ico(&[32])),
            ]);
            assert_eq!(best, data_url(&ico(&[32])));
        }
    }

    #[test]
    fn only_a_few_named_icons_are_asked_for() {
        let page: String = (0..20)
            .map(|i| format!("<link rel=icon href=/{i}.png>"))
            .collect();
        let (_, asked) = choose_from(&[("/", page.as_bytes())]);
        // The two well known, the page, and some of those it names.
        assert_eq!(asked.len(), 3 + TRIES);
    }

    #[test]
    fn a_tag_is_only_read_so_far() {
        let long = format!(
            "<link rel=icon title=\"{}\" href=/late.png><link rel=icon href=/next.png>",
            "é".repeat(TAG)
        );
        assert_eq!(
            links(&long, "https://example.com"),
            [("https://example.com/next.png".to_string(), 0)]
        );
    }

    #[test]
    fn a_well_known_address_is_asked_once() {
        let page = br#"<link rel="shortcut icon" href="/favicon.ico">
<link rel="apple-touch-icon" href="/apple-touch-icon.png">
<link rel="icon" href="/a.png"><link rel="icon" href="/a.png">"#;
        let (_, asked) = choose_from(&[("/", page), ("/favicon.ico", &ico(&[16]))]);
        assert_eq!(
            asked,
            ["/apple-touch-icon.png", "/", "/a.png", "/favicon.ico"]
        );
    }

    #[test]
    fn links_are_read_from_where_the_page_really_is() {
        let mut asked = Vec::new();
        choose("a.example", |url, _| {
            asked.push(url.to_string());
            (url == "https://a.example/").then(|| {
                let page = b"<link rel=icon href=i.png>".to_vec();
                ("https://www.a.example/en/".into(), page)
            })
        });
        assert!(
            asked.contains(&"https://www.a.example/en/i.png".to_string()),
            "{asked:?}"
        );
    }

    #[test]
    fn a_bigger_icon_is_never_replaced_by_a_smaller_one() {
        let folder = empty_folder("keep");
        let mut icons = Icons::load(&folder);
        icons.keep("a", &address(180));
        let version = icons.version();
        for smaller in [16, 96, 179] {
            icons.keep("a", &address(smaller));
        }
        // Nor a sharp one by one that only costs more.
        icons.keep("a", &address(512));
        icons.keep("a", &address(180));
        assert_eq!(icons.get("a"), Some(&address(180)));
        assert_eq!(icons.version(), version);
        icons.keep("a", &address(192));
        assert_eq!(icons.get("a"), Some(&address(192)));
        assert_ne!(icons.version(), version);
        icons.keep("b", &address(16));
        icons.keep("b", &address(32));
        assert_eq!(icons.get("b"), Some(&address(32)));
        assert!(icons.sharp("a") && !icons.sharp("b") && !icons.sharp("c"));
        icons.keep("b", &address(64));
        assert!(icons.sharp("b"));
        let version = icons.version();
        icons.clear();
        assert_ne!(icons.version(), version);
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn a_full_store_gives_up_a_narrow_one() {
        let folder = empty_folder("full");
        let mut icons = Icons::load(&folder);
        icons.keep("narrow", &address(16));
        for i in 1..MOST {
            icons.keep(&i.to_string(), &address(180));
        }
        icons.keep("new", &address(32));
        assert_eq!(icons.get("narrow"), None);
        assert_eq!(icons.get("new"), Some(&address(32)));
        assert_eq!(icons.all.len(), MOST);
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn the_small_icons_of_before_are_thrown_away() {
        let folder = empty_folder("load");
        std::fs::write(folder.join("icons.json"), r#"{"a":"data:old"}"#).unwrap();
        std::fs::write(folder.join("icons2.json"), r#"{"b":"data:new"}"#).unwrap();
        let mut icons = Icons::load(&folder);
        assert!(!folder.join("icons.json").exists());
        assert_eq!(icons.get("a"), None);
        assert_eq!(icons.get("b").map(String::as_str), Some("data:new"));
        icons.keep("c", &address(96));
        let written = std::fs::read_to_string(folder.join("icons2.json")).unwrap();
        assert!(written.contains("\"c\""));
        icons.clear();
        assert!(!folder.join("icons2.json").exists());
        let _ = std::fs::remove_dir_all(folder);
    }
}
