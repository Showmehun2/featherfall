//! The night outside the browser's own page: the window's title bar takes the sky's colour,
//! and web pages float in the sky, with room around them.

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
const NIGHT: [u8; 3] = [0x0d, 0x11, 0x30];

/// The sky behind the browser: the theme's, a private tab's, or the person's own, which is
/// darkened if light, as the page does it. `og` asks for the skies as they were before.
pub fn sky(theme: &str, own: &str, private: bool, og: bool) -> [u8; 3] {
    if private {
        return [0x13, 0x0f, 0x30];
    }
    match theme {
        "aurora" if og => [0x06, 0x23, 0x2b],
        "aurora" => [0x06, 0x1b, 0x29],
        "sea" if og => [0x08, 0x14, 0x2f],
        "sea" => [0x07, 0x12, 0x2d],
        "sunset" if og => [0x2d, 0x13, 0x30],
        "sunset" => [0x2b, 0x0e, 0x33],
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

/// The rectangle of a popup of the browser's page, as it says it: "x y width height radius".
pub fn popup(text: &str) -> Option<[f64; 5]> {
    let numbers: Vec<f64> = text
        .split_whitespace()
        .map(str::parse)
        .collect::<Result<_, _>>()
        .ok()?;
    let popup: [f64; 5] = numbers.try_into().ok()?;
    let sized = popup[2] > 0.0 && popup[3] > 0.0 && popup[4] >= 0.0;
    (popup.iter().all(|n| n.is_finite()) && sized).then_some(popup)
}

/// What a popup takes out of a web page below it, so that it is seen and can be clicked: left,
/// top, right, bottom and radius in the page's own pixels. `view` is the page as left, top,
/// width and height. `None` if the two do not meet.
pub fn hole(view: (f64, f64, f64, f64), popup: [f64; 5]) -> Option<[f64; 5]> {
    let (left, top, width, height) = view;
    let [x, y, w, h, radius] = popup;
    let (x, y) = (x - left, y - top);
    let meets = x < width && x + w > 0.0 && y < height && y + h > 0.0;
    meets.then_some([x, y, x + w, y + h, radius])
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
        let rule = &PAGE[PAGE.rfind(selector).expect(selector)..];
        let rule = &rule[..rule.find('}').unwrap()];
        let at = rule.find("--sky:#").expect(selector) + 7;
        [0, 2, 4].map(|i| u8::from_str_radix(&rule[at + i..at + i + 2], 16).unwrap())
    }

    // The sky colours are written once in the page's styles and once here.
    #[test]
    fn the_title_bar_has_the_colour_of_every_sky() {
        assert_eq!(
            sky("night", "", false, false),
            styled("body{background:var(--sky)")
        );
        for theme in ["aurora", "sea", "sunset", "fireflies", "blossom"] {
            let selector = format!("body[data-theme={theme}]{{--sky");
            assert_eq!(sky(theme, "", false, false), styled(&selector), "{theme}");
        }
        assert_eq!(sky("aurora", "", true, false), styled("body.private{"));
        assert_eq!(sky("aurora", "", false, true), [0x06, 0x23, 0x2b]);
        assert_eq!(sky("sunset", "", false, true), [0x2d, 0x13, 0x30]);
        assert_eq!(sky("sea", "", false, true), [0x08, 0x14, 0x2f]);
    }

    #[test]
    fn a_light_sky_of_ones_own_is_darkened_as_the_page_darkens_it() {
        assert_eq!(sky("own", "#102030", false, false), [0x10, 0x20, 0x30]);
        assert_eq!(sky("own", "#ffffff", false, false), [115, 115, 115]);
        assert_eq!(
            sky("own", "not a colour", false, false),
            sky("night", "", false, false)
        );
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
    fn a_popup_is_cut_out_of_the_page_it_lies_over() {
        assert_eq!(
            popup("10 20.5 200 100 14"),
            Some([10.0, 20.5, 200.0, 100.0, 14.0])
        );
        for text in [
            "",
            "1 2 3 4",
            "1 2 3 4 5 6",
            "a b c d e",
            "1 2 0 4 5",
            "1 2 3 -4 5",
            "NaN 2 3 4 5",
        ] {
            assert_eq!(popup(text), None, "{text}");
        }
        let view = (100.0, 130.0, 800.0, 600.0);
        // Partly above the page: the rest is in the page's own pixels.
        assert_eq!(
            hole(view, [300.0, 100.0, 200.0, 90.0, 12.0]),
            Some([200.0, -30.0, 400.0, 60.0, 12.0])
        );
        // Not over it at all.
        for popup in [
            [0.0, 0.0, 90.0, 900.0, 0.0],
            [100.0, 0.0, 300.0, 130.0, 0.0],
        ] {
            assert_eq!(hole(view, popup), None);
        }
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
