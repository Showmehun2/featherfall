//! The night outside the browser's own page: the window's title bar takes the sky's colour,
//! and web pages float in the sky, with room around them and round corners.

/// The browser's own page, its letters put in: the policy of the page lets it fetch nothing.
pub fn page() -> String {
    use base64::Engine;
    let font = |bytes: &[u8]| base64::engine::general_purpose::STANDARD.encode(bytes);
    include_str!("../ui/index.html")
        .replace(
            "__OUTFIT__",
            &font(include_bytes!("../ui/fonts/outfit-latin.woff2")),
        )
        .replace(
            "__OUTFIT_EXT__",
            &font(include_bytes!("../ui/fonts/outfit-latin-ext.woff2")),
        )
}

/// The sky beside a web page: its edges line up with the bar above it.
pub const EDGE: f64 = 24.0;
/// Under a page, and between two pages side by side.
const FOOT: f64 = 16.0;
const BETWEEN: f64 = 10.0;
/// The roundest a page's corners get, however round the person likes theirs.
const ROUND: u32 = 18;
const NIGHT: [u8; 3] = [0x0d, 0x11, 0x30];

/// The sky behind the browser: the theme's, a private tab's, or the person's own, which is
/// darkened if light, as the page does it.
pub fn sky(theme: &str, own: &str, private: bool) -> [u8; 3] {
    if private {
        return [0x16, 0x0b, 0x22];
    }
    match theme {
        "aurora" => [0x06, 0x23, 0x2b],
        "sea" => [0x08, 0x14, 0x2f],
        "sunset" => [0x2d, 0x13, 0x30],
        "fireflies" => [0x06, 0x16, 0x0f],
        "blossom" => [0x2a, 0x18, 0x36],
        "own" => hex(own).map_or(NIGHT, darkened),
        _ => NIGHT,
    }
}

fn hex(text: &str) -> Option<[u8; 3]> {
    let digits = text
        .strip_prefix('#')
        .filter(|d| d.len() == 6 && d.is_ascii())?;
    let part = |i: usize| u8::from_str_radix(&digits[i..i + 2], 16).ok();
    Some([part(0)?, part(2)?, part(4)?])
}

fn darkened(colour: [u8; 3]) -> [u8; 3] {
    let [r, g, b] = colour.map(|v| f64::from(v) / 255.0);
    if 0.2126 * r + 0.7152 * g + 0.0722 * b <= 0.3 {
        return colour;
    }
    colour.map(|v| (f64::from(v) * 0.45).round() as u8)
}

/// A colour as Windows writes it: blue first.
pub fn colorref([r, g, b]: [u8; 3]) -> u32 {
    u32::from(r) | u32::from(g) << 8 | u32::from(b) << 16
}

pub fn page_corners(corners: u32) -> u32 {
    corners.min(ROUND)
}

/// Where a web page goes: left, top, width and height in the window's own pixels. `side` is
/// what tabs down the left take and `panel` what the open menu takes. `second` is for two
/// pages shown together: `Some(false)` is the left one and `Some(true)` the right.
pub fn page_box(
    window: (f64, f64),
    side: f64,
    top: f64,
    panel: f64,
    second: Option<bool>,
) -> (f64, f64, f64, f64) {
    let mut left = side.max(EDGE);
    // The open menu brings its own margin.
    let right = if panel > 0.0 { panel } else { EDGE };
    let mut width = window.0 - left - right;
    if let Some(second) = second {
        width = (width - BETWEEN) / 2.0;
        if second {
            left += width + BETWEEN;
        }
    }
    (left, top, width.max(0.0), (window.1 - top - FOOT).max(0.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: &str = include_str!("../ui/index.html");

    /// The sky colour the page's styles give a selector.
    fn styled(selector: &str) -> [u8; 3] {
        let rule = &PAGE[PAGE.find(selector).expect(selector)..];
        let rule = &rule[..rule.find('}').unwrap()];
        let at = rule.find("--sky:#").expect(selector) + 7;
        [0, 2, 4].map(|i| u8::from_str_radix(&rule[at + i..at + i + 2], 16).unwrap())
    }

    // The sky colours are written once in the page's styles and once here.
    #[test]
    fn the_title_bar_has_the_colour_of_every_sky() {
        assert_eq!(
            sky("night", "", false),
            styled("body{background:var(--sky)")
        );
        for theme in ["aurora", "sea", "sunset", "fireflies", "blossom"] {
            let selector = format!("body[data-theme={theme}]{{--sky");
            assert_eq!(sky(theme, "", false), styled(&selector), "{theme}");
        }
        assert_eq!(sky("aurora", "", true), styled("body.private{"));
    }

    #[test]
    fn a_light_sky_of_ones_own_is_darkened_as_the_page_darkens_it() {
        assert_eq!(sky("own", "#102030", false), [0x10, 0x20, 0x30]);
        assert_eq!(sky("own", "#ffffff", false), [115, 115, 115]);
        assert_eq!(sky("own", "not a colour", false), sky("night", "", false));
    }

    #[test]
    fn the_browsers_page_is_handed_over_with_its_letters() {
        let page = page();
        assert!(!page.contains("__OUTFIT"));
        // "wOF2", the first bytes of each of the two font files.
        assert_eq!(page.matches("base64,d09GMg").count(), 2);
    }

    #[test]
    fn windows_takes_colours_blue_first() {
        assert_eq!(colorref([0x0d, 0x11, 0x30]), 0x0030_110d);
    }

    #[test]
    fn a_page_floats_with_sky_around_it() {
        let window = (1280.0, 800.0);
        assert_eq!(
            page_box(window, 0.0, 138.0, 0.0, None),
            (24.0, 138.0, 1232.0, 646.0)
        );
        // Tabs down the side leave their own sky on the left.
        assert_eq!(
            page_box(window, 220.0, 78.0, 0.0, None),
            (220.0, 78.0, 1036.0, 706.0)
        );
        // The open menu takes its width from the page.
        // Its own margin is the gap to it.
        assert_eq!(page_box(window, 0.0, 138.0, 344.0, None).2, 912.0);
    }

    #[test]
    fn page_corners_follow_the_persons_own_up_to_a_point() {
        assert_eq!([0, 8, 32].map(page_corners), [0, 8, 18]);
    }

    #[test]
    fn two_pages_beside_each_other_have_sky_between_them() {
        let window = (1280.0, 800.0);
        let left = page_box(window, 0.0, 138.0, 0.0, Some(false));
        let right = page_box(window, 0.0, 138.0, 0.0, Some(true));
        assert_eq!(left, (24.0, 138.0, 611.0, 646.0));
        assert_eq!(right, (645.0, 138.0, 611.0, 646.0));
    }
}
