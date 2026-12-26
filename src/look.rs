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
        // Every colour of it is chosen, the writing on it too, so it is taken as it is.
        "custom" => hex(own).unwrap_or(NIGHT),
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

/// Whether dark writing reads better on a colour than light.
pub fn light(colour: [u8; 3]) -> bool {
    let [r, g, b] = colour.map(|v| f64::from(v) / 255.0);
    0.2126 * r + 0.7152 * g + 0.0722 * b > 0.45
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

/// Width the menu takes from a page while it is open.
const PANEL: f64 = 344.0;
/// Width the tabs take when they stand down the left side.
const COLUMN: f64 = 220.0;

/// The room a layout leaves round a web page, in the window's own pixels.
pub struct Room {
    left: f64,
    top: f64,
    right: f64,
    bottom: f64,
    /// The side bars, left and right.
    bars: (f64, f64),
    /// The menu opens at the left, beside the side bar there.
    menu_left: bool,
    /// Tabs down the left side.
    vertical: bool,
}

/// What a size setting adds to the height of the bar or of a tab, in pixels: 2 for each step of
/// five percent. The page's styles have it as --dh and --dt.
fn grown(percent: u32) -> f64 {
    (f64::from(percent) - 100.0) * 2.0 / 5.0
}

impl Room {
    /// The room with the address bar and the tabs at the sizes of the settings.
    pub fn menu_at_left(mut self, menu: bool) -> Self {
        self.menu_left &= menu;
        self
    }

    pub fn sized(mut self, bar: u32, tab: u32) -> Self {
        self.top += grown(bar);
        if self.vertical {
            // The column of tabs grows sideways with them.
            self.left += 2.0 * grown(tab);
        } else {
            self.top += grown(tab);
        }
        self
    }
}

/// The room of a layout of the settings; `vertical` is for tabs down the left side. The page's
/// styles have the same numbers, under each layout's name.
pub fn room(layout: &str, vertical: bool) -> Room {
    // The tabs' row, the toolbar, the side bars left and right, the sky left round a page.
    let [strip, bar, left, right, gap] = match layout {
        "chrome" => [42.0, 46.0, 0.0, 0.0, 0.0],
        "edge" => [40.0, 44.0, 0.0, 46.0, 6.0],
        "firefox" => [48.0, 46.0, 0.0, 0.0, 0.0],
        "brave" => [44.0, 46.0, 0.0, 0.0, 0.0],
        "opera" => [44.0, 44.0, 48.0, 0.0, 0.0],
        "operagx" => [42.0, 46.0, 56.0, 0.0, 4.0],
        // Featherfall's own.
        _ => {
            return Room {
                left: if vertical { COLUMN } else { EDGE },
                top: if vertical { 78.0 } else { 138.0 },
                right: EDGE,
                bottom: FOOT,
                bars: (0.0, 0.0),
                menu_left: false,
                vertical,
            };
        }
    };
    let (strip, column) = if vertical {
        (0.0, COLUMN)
    } else {
        (strip, 0.0)
    };
    Room {
        left: left + gap + column,
        top: strip + bar,
        right: right + gap,
        bottom: gap,
        bars: (left, right),
        menu_left: matches!(layout, "opera" | "operagx"),
        vertical,
    }
}

/// Where a web page goes: left, top, width and height in the window's own pixels. `menu` says
/// that the menu is open. `second` is for two pages shown together: `Some(false)` is the left
/// one and `Some(true)` the right.
pub fn page_box(
    window: (f64, f64),
    room: &Room,
    menu: bool,
    second: Option<bool>,
) -> (f64, f64, f64, f64) {
    let (mut left, mut right) = (room.left, room.right);
    // The open menu brings its own margin.
    if menu && room.menu_left {
        left = left.max(room.bars.0 + PANEL);
    } else if menu {
        right = room.bars.1 + PANEL;
    }
    let mut width = window.0 - left - right;
    if let Some(second) = second {
        width = (width - BETWEEN) / 2.0;
        if second {
            left += width + BETWEEN;
        }
    }
    (
        left,
        room.top,
        width.max(0.0),
        (window.1 - room.top - room.bottom).max(0.0),
    )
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
        let own = room("featherfall", false);
        assert_eq!(
            page_box(window, &own, false, None),
            (24.0, 138.0, 1232.0, 646.0)
        );
        // Tabs down the side leave their own sky on the left.
        assert_eq!(
            page_box(window, &room("featherfall", true), false, None),
            (220.0, 78.0, 1036.0, 706.0)
        );
        // The open menu takes its width from the page.
        // Its own margin is the gap to it.
        assert_eq!(page_box(window, &own, true, None).2, 912.0);
    }

    #[test]
    fn every_layout_puts_a_page_where_its_bars_leave_room() {
        let window = (1280.0, 800.0);
        let place = |layout, vertical, menu| page_box(window, &room(layout, vertical), menu, None);
        assert_eq!(place("chrome", false, false), (0.0, 88.0, 1280.0, 712.0));
        assert_eq!(place("edge", false, false), (6.0, 84.0, 1222.0, 710.0));
        assert_eq!(place("firefox", false, false), (0.0, 94.0, 1280.0, 706.0));
        assert_eq!(place("brave", false, false), (0.0, 90.0, 1280.0, 710.0));
        assert_eq!(place("opera", false, false), (48.0, 88.0, 1232.0, 712.0));
        assert_eq!(place("operagx", false, false), (60.0, 88.0, 1216.0, 708.0));
        // Down the side there is no tab row, and the column takes its width.
        assert_eq!(place("chrome", true, false), (220.0, 46.0, 1060.0, 754.0));
        assert_eq!(place("opera", true, false), (268.0, 44.0, 1012.0, 756.0));
        // The menu opens beside the side bar it belongs to.
        assert_eq!(place("chrome", false, true), (0.0, 88.0, 936.0, 712.0));
        assert_eq!(place("edge", false, true), (6.0, 84.0, 884.0, 710.0));
        assert_eq!(place("opera", false, true), (392.0, 88.0, 888.0, 712.0));
        assert_eq!(place("operagx", true, true), (400.0, 46.0, 876.0, 750.0));
    }

    #[test]
    fn the_page_and_the_window_agree_on_every_layout() {
        for layout in crate::model::LAYOUTS.into_iter().skip(1) {
            let selector = format!("body.browser[data-layout={layout}]{{--strip:");
            let rule = &PAGE[PAGE.find(&selector).expect(layout)..];
            let rule = &rule[..rule.find('}').unwrap()];
            let px = |name: &str| {
                let at = rule.find(name).expect(name) + name.len();
                rule[at..at + rule[at..].find("px").unwrap()]
                    .parse::<f64>()
                    .unwrap()
            };
            let [strip, bar, left, right, gap] =
                ["--strip:", "--bh:", "--sl:", "--sr:", "--gap:"].map(px);
            let room = room(layout, false);
            assert_eq!(
                (room.left, room.top, room.right, room.bottom, room.bars),
                (left + gap, strip + bar, right + gap, gap, (left, right)),
                "{layout}"
            );
        }
    }

    /// A length of the page's styles such as "calc(64px + var(--dh))", with the sizes put in.
    fn length(rule: &str, property: &str, dh: f64, dt: f64) -> f64 {
        let at = PAGE.find(rule).expect(rule) + rule.len();
        let text = &PAGE[at..at + PAGE[at..].find('}').unwrap()];
        let at = text.find(property).expect(property) + property.len();
        let text = text[at..].split([';', '}']).next().unwrap();
        let text = text.trim_start_matches("calc(");
        let mut total = 0.0;
        for part in text.split(" + ") {
            let part = part.trim_end_matches(')');
            total += match part {
                "var(--dh" => dh,
                "var(--dt" => dt,
                "var(--dt)*2" => 2.0 * dt,
                px => px.trim_end_matches("px").parse().expect(px),
            };
        }
        total
    }

    #[test]
    fn pages_move_with_the_sizes_of_the_bar_and_the_tabs() {
        for (bar, tab) in [(80, 100), (100, 80), (150, 100), (100, 150), (115, 135)] {
            let (dh, dt) = (grown(bar), grown(tab));
            // Featherfall's own: the bar ends 8 above the page.
            let own = room("featherfall", false).sized(bar, tab);
            let top = length("\n#top{", ";top:", dh, dt) + length("\n#top{", "height:", dh, dt);
            assert_eq!(own.top, top + 8.0);
            assert_eq!(
                own.top,
                length("#settings{position:fixed;", ";top:", dh, dt)
            );
            assert_eq!(own.left, EDGE);
            let side = room("featherfall", true).sized(bar, tab);
            let rule = "body.vertical #settings{";
            assert_eq!(side.top, length(rule, "top:", dh, dt));
            assert_eq!(side.left, length(rule, "left:", dh, dt));
            // The others: the two rows grow, and down the side the column does.
            for layout in crate::model::LAYOUTS.into_iter().skip(1) {
                let (plain, grew) = (room(layout, false), room(layout, false).sized(bar, tab));
                assert_eq!((grew.top, grew.left), (plain.top + dh + dt, plain.left));
                let (plain, grew) = (room(layout, true), room(layout, true).sized(bar, tab));
                assert_eq!(
                    (grew.top, grew.left),
                    (plain.top + dh, plain.left + 2.0 * dt)
                );
            }
        }
        for said in [
            "--sh:calc(var(--strip) + var(--dt));--th:calc(var(--bh) + var(--dh));--T:calc(var(--sh) + var(--th));",
            "body.browser.vertical{--strip:0px;--sh:0px;--col:calc(220px + var(--dt)*2)}",
            "set('--dh',bar===100?'':(bar-100)*2/5+'px')",
            "set('--dt',tab===100?'':(tab-100)*2/5+'px')",
        ] {
            assert!(PAGE.contains(said), "{said}");
        }
    }

    #[test]
    fn the_advanced_themes_sky_is_the_title_bars() {
        assert_eq!(sky("custom", "#ffffff", false, false), [255; 3]);
        assert_eq!(
            sky("custom", "", false, false),
            sky("night", "", false, false)
        );
        assert_eq!(
            sky("custom", "#ffffff", true, false),
            sky("night", "", true, false)
        );
        assert!(light([255; 3]) && !light(NIGHT) && !light([0x70, 0x30, 0x5f]));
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
        let own = room("featherfall", false);
        let left = page_box(window, &own, false, Some(false));
        let right = page_box(window, &own, false, Some(true));
        assert_eq!(left, (24.0, 138.0, 611.0, 646.0));
        assert_eq!(right, (645.0, 138.0, 611.0, 646.0));
    }
}
