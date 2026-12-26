//! What `win.rs` does on Windows, for WebKit on Linux and macOS. Much less: see
//! `docs/linux-mac.md` for what is missing.

use std::cell::{Cell, RefCell};
#[cfg(not(target_os = "linux"))]
use std::collections::HashMap;
use std::collections::{HashSet, VecDeque};
use std::path::PathBuf;
use std::rc::Rc;

use adblock::Engine;
use tao::event_loop::EventLoopProxy;
use tao::window::Window;
use wry::{NewWindowResponse, PageLoadEvent, WebView, WebViewBuilder};

use crate::app::Told;
use crate::downloads;
use crate::model;

#[cfg(target_os = "linux")]
pub mod linux;
#[cfg(not(target_os = "linux"))]
mod mac;

/// Whether a hole can be cut into a page for a popup of the browser's own to show through.
/// Where it cannot, the page is put out of sight meanwhile.
pub const CUTS: bool = false;

/// What every page view goes by. Changed by the settings while pages are open.
#[derive(Default)]
pub struct Rules {
    pub engine: Option<Engine>,
    pub block: bool,
    pub hide: bool,
    pub refuse_permissions: bool,
    pub strict_tracking: bool,
    pub do_not_track: bool,
    pub off: HashSet<String>,
    pub off_private: HashSet<String>,
    pub started: RefCell<Vec<(usize, downloads::webview::Handle)>>,
    pub clean_links: bool,
    pub popups: VecDeque<Popup>,
    /// The lists as WebKit compiled them.
    pub filters: Vec<Filter>,
    /// Counts the times they were asked for, so that a late one of before is left out.
    pub asked: u32,
}

#[cfg(target_os = "linux")]
pub use linux::{Filter, compile};
#[cfg(not(target_os = "linux"))]
pub use mac::{Filter, compile};

/// Puts the compiled lists on a page view, or takes them off it.
pub fn filter(view: &WebView, rules: &Rc<RefCell<Rules>>, on: bool) {
    let rules = rules.borrow();
    let filters: &[Filter] = if on { &rules.filters } else { &[] };
    #[cfg(target_os = "linux")]
    linux::filter(view, filters);
    #[cfg(not(target_os = "linux"))]
    mac::filter(view, filters);
}

impl Rules {
    pub fn is_off(&self, page: &str, private: bool) -> bool {
        let off = if private {
            &self.off_private
        } else {
            &self.off
        };
        off.contains(crate::app::icon_key(page))
    }
}

/// A page that asked for a window. It gets a tab, without a link back to its opener.
pub struct Popup {
    pub opener: usize,
    pub url: String,
    pub clicked: bool,
}

impl Popup {
    pub fn accept(&self, view: &WebView) {
        if let Err(e) = view.load_url(&self.url) {
            eprintln!("featherfall: {e}");
        }
    }
}

/// What a page view is told before it is made: WebKit cannot be told later.
pub fn prepare<'a>(
    mut builder: WebViewBuilder<'a>,
    id: usize,
    rules: &Rc<RefCell<Rules>>,
    tint: &Rc<Cell<bool>>,
    proxy: &EventLoopProxy<Told>,
) -> WebViewBuilder<'a> {
    let p = proxy.clone();
    let tint = tint.clone();
    // The page someone is on, for the filter to be put on it once it has loaded.
    builder = builder.with_on_page_load_handler(move |event, url| {
        if matches!(event, PageLoadEvent::Finished) {
            let _ = p.send_event(Told::Address(id, url));
            if tint.get() {
                let _ = p.send_event(Told::Tint(id));
            }
        }
        let _ = p.send_event(Told::Changed);
    });
    if rules.borrow().block {
        builder = builder.with_initialization_script(include_str!("../ytads.js"));
    }

    let (r, p) = (rules.clone(), proxy.clone());
    let cleaned = RefCell::new(String::new());
    builder = builder.with_navigation_handler(move |url| {
        if !r.borrow().clean_links {
            return true;
        }
        let clean = model::to_clean(&url, false, false, &cleaned.borrow());
        match clean {
            Some(clean) => {
                cleaned.borrow_mut().clone_from(&clean);
                let _ = p.send_event(Told::Clean(id, clean));
                false
            }
            None => true,
        }
    });

    let (r, p) = (rules.clone(), proxy.clone());
    builder = builder.with_new_window_req_handler(move |url, _| {
        // WebKit asks only for windows that a click or a script allowed to open.
        r.borrow_mut().popups.push_back(Popup {
            opener: id,
            url,
            clicked: true,
        });
        let _ = p.send_event(Told::Popup);
        NewWindowResponse::Deny
    });

    // Linux takes its downloads from the engine itself, which says more: see `linux.rs`.
    #[cfg(not(target_os = "linux"))]
    {
        builder = mac_downloads(builder, id, rules, proxy);
    }
    builder
}

#[cfg(not(target_os = "linux"))]
fn mac_downloads<'a>(
    builder: WebViewBuilder<'a>,
    id: usize,
    rules: &Rc<RefCell<Rules>>,
    proxy: &EventLoopProxy<Told>,
) -> WebViewBuilder<'a> {
    let going: Rc<RefCell<HashMap<String, downloads::webview::Handle>>> = Rc::default();
    let (r, p, g) = (rules.clone(), proxy.clone(), going.clone());
    let builder = builder.with_download_started_handler(move |url, path| {
        *path = free_name(&url, path);
        let handle = downloads::webview::begun(path);
        g.borrow_mut().insert(url, handle.clone());
        r.borrow().started.borrow_mut().push((id, handle));
        let _ = p.send_event(Told::Download);
        true
    });
    builder.with_download_completed_handler(move |url, _, done| {
        if let Some(handle) = going.borrow_mut().remove(&url) {
            downloads::webview::ended(&handle, done);
        }
    })
}

/// A file in Downloads that is not there yet, named as the engine or the address suggests.
pub fn free_name(url: &str, suggested: &std::path::Path) -> PathBuf {
    let folder = crate::platform::home()
        .unwrap_or_else(std::env::temp_dir)
        .join("Downloads");
    let _ = std::fs::create_dir_all(&folder);
    let from_url = url
        .split(['?', '#'])
        .next()
        .unwrap_or(url)
        .rsplit('/')
        .next();
    let name = suggested
        .file_name()
        .and_then(|n| n.to_str())
        .or(from_url)
        .map(|n| n.trim_start_matches('.'))
        .filter(|n| !n.is_empty() && !n.contains(':'))
        .unwrap_or("download");
    let (stem, end) = match name.rfind('.') {
        Some(at) if at > 0 => name.split_at(at),
        _ => (name, ""),
    };
    let mut path = folder.join(name);
    let mut n = 1;
    while path.exists() {
        path = folder.join(format!("{stem} ({n}){end}"));
        n += 1;
    }
    path
}

/// Puts the browser's rules on a page view.
pub fn guard(
    view: &WebView,
    id: usize,
    private: bool,
    rules: Rc<RefCell<Rules>>,
    proxy: EventLoopProxy<Told>,
) -> wry::Result<()> {
    #[cfg(target_os = "linux")]
    linux::guard(view, id, private, rules, proxy);
    #[cfg(not(target_os = "linux"))]
    let _ = (view, id, private, rules, proxy);
    Ok(())
}

pub fn set_tracking(view: &WebView, strict: bool) -> wry::Result<()> {
    #[cfg(target_os = "linux")]
    linux::set_tracking(view, strict);
    #[cfg(not(target_os = "linux"))]
    let _ = (view, strict);
    Ok(())
}

pub fn shortcuts(view: &WebView, proxy: EventLoopProxy<Told>) -> wry::Result<()> {
    #[cfg(target_os = "linux")]
    linux::shortcuts(view, proxy);
    #[cfg(not(target_os = "linux"))]
    let _ = (view, proxy);
    Ok(())
}

pub fn focus_told(view: &WebView, own: bool, proxy: EventLoopProxy<Told>) -> wry::Result<()> {
    #[cfg(target_os = "linux")]
    linux::focus_told(view, own, proxy);
    #[cfg(not(target_os = "linux"))]
    let _ = (view, own, proxy);
    Ok(())
}

pub fn watch(_: &WebView, _: usize, _: EventLoopProxy<Told>) -> wry::Result<()> {
    Ok(())
}

pub fn can_go_back(view: &WebView) -> bool {
    view.can_go_back().unwrap_or(false)
}

pub fn can_go_forward(view: &WebView) -> bool {
    view.can_go_forward().unwrap_or(false)
}

pub fn go_back(view: &WebView) {
    let _ = view.go_back();
}

pub fn go_forward(view: &WebView) {
    let _ = view.go_forward();
}

pub fn collect_garbage(_: &WebView) {}

pub fn playing(view: &WebView) -> bool {
    #[cfg(target_os = "linux")]
    return linux::playing(view);
    #[cfg(not(target_os = "linux"))]
    {
        let _ = view;
        false
    }
}

pub fn suspended(_: &WebView) -> bool {
    false
}

pub fn memory_load() -> u32 {
    0
}

pub fn title_bar(_: &Window, _: [u8; 3]) {}

pub fn cut(_: &WebView, _: (i32, i32), _: Option<[i32; 5]>) {}

pub fn trim(_: &WebView) {}

/// WebKit cannot be put to sleep; a tab left long enough is still closed to free memory.
pub fn sleep(_: &WebView) -> bool {
    false
}

pub fn wake(_: &WebView) {}

pub fn show_other() {}

/// WebKit follows the window by itself.
pub fn moved(_: &WebView) {}

/// The resident memory of this program and all that it started, in bytes. Memory that the
/// processes share is counted once for each, so the number is on the high side.
pub fn memory(_: &WebView) -> u64 {
    let Ok(out) = std::process::Command::new("ps")
        .args(["-A", "-o", "pid=,ppid=,rss="])
        .output()
    else {
        return 0;
    };
    total(&String::from_utf8_lossy(&out.stdout), std::process::id())
}

fn total(table: &str, own: u32) -> u64 {
    let rows: Vec<(u32, u32, u64)> = table
        .lines()
        .filter_map(|line| {
            let mut n = line.split_whitespace();
            Some((
                n.next()?.parse().ok()?,
                n.next()?.parse().ok()?,
                n.next()?.parse().ok()?,
            ))
        })
        .collect();
    let mut family = HashSet::from([own]);
    loop {
        let before = family.len();
        for (pid, parent, _) in &rows {
            if family.contains(parent) {
                family.insert(*pid);
            }
        }
        if family.len() == before {
            break;
        }
    }
    rows.iter()
        .filter(|(pid, ..)| family.contains(pid))
        .map(|(.., kb)| kb * 1024)
        .sum()
}

pub fn clear(view: &WebView, done: impl FnOnce() + 'static) -> wry::Result<()> {
    view.clear_all_browsing_data()?;
    done();
    Ok(())
}

pub fn no_zoom(_: &WebView) {}

/// The script that hides YouTube's ads goes into a view as it is made.
#[derive(Default)]
pub struct AdScript;

pub fn youtube_ads(_: &WebView, _: bool, _: &Rc<RefCell<AdScript>>) {}

pub fn tint(view: &WebView, on: bool) {
    let script = include_str!("../tint.js").trim_end().trim_end_matches(';');
    let _ = view.evaluate_script(&format!("{script}({on});"));
}

pub fn drag_regions(_: &WebView) {}

pub fn tell(text: &str) {
    #[cfg(target_os = "linux")]
    linux::tell(text);
    #[cfg(target_os = "macos")]
    {
        let said = text.replace('\\', "\\\\").replace('"', "\\\"");
        let _ = std::process::Command::new("osascript")
            .args([
                "-e",
                &format!("display alert \"Featherfall\" message \"{said}\""),
            ])
            .status();
    }
}

/// Only asked about a missing engine, which on these systems comes with the program.
pub fn ask(text: &str) -> bool {
    tell(text);
    false
}

pub fn app_icon(_: &Window, _: u16) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_counts_the_program_and_all_it_started() {
        let table = "1 0 10\n20 1 100\n30 20 200\n40 30 300\n50 1 999\n";
        assert_eq!(total(table, 20), 600 * 1024);
    }

    #[test]
    fn a_download_never_takes_the_place_of_a_file() {
        let name = free_name("https://a.example/x/y.zip?k=1", std::path::Path::new(""));
        assert!(name.ends_with("y.zip"), "{name:?}");
        let odd = free_name("https://a.example/", std::path::Path::new("/tmp/..hidden"));
        assert!(!odd.file_name().unwrap().to_str().unwrap().starts_with('.'));
    }
}
