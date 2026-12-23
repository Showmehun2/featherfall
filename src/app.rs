//! The window: tabs, their web views, and the messages from the browser's own page.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};

use adblock::Engine;
use serde_json::json;
use tao::dpi::{LogicalPosition, LogicalSize};
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoop, EventLoopBuilder, EventLoopProxy};
use tao::platform::windows::{IconExtWindows, WindowBuilderExtWindows};
use tao::window::{Fullscreen, Window, WindowBuilder};
use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Environment;
use wry::{
    MemoryUsageLevel, NewWindowResponse, Rect, WebContext, WebView, WebViewBuilder,
    WebViewBuilderExtWindows, WebViewExtWindows,
};

use crate::blocker;
use crate::downloads::{self, webview};
use crate::extras::{self, Closed, Sites};
use crate::files;
use crate::icons::{self, Icons};
use crate::import;
use crate::library::Library;
use crate::model::{
    NewWindow, Saved, TABS, clean_link, is_web, new_window, proxy_argument, to_url,
};
use crate::privacy;
use crate::recover::{self, Failed, Restart, Restarts};
use crate::win::{self, Rules};
use crate::win_extras;

/// Height of the tabs and the address bar above a page. The browser's page uses the same.
const TOP: f64 = 134.0;
/// Width the menu takes from a page while it is open.
const PANEL: f64 = 344.0;
/// How long the shooting star flies before the page shows.
const STAR: Duration = Duration::from_millis(1500);
/// A sleeping tab is closed altogether after this long, and loads again when picked.
const DISCARD: Duration = Duration::from_secs(20 * 60);
const UI: &str = include_str!("../ui/index.html");
/// Tells sites' own scripts not to sell or share what they learn.
const PRIVACY_SCRIPT: &str = "try{Object.defineProperty(Navigator.prototype,'globalPrivacyControl',{get:()=>true,configurable:true});Object.defineProperty(Navigator.prototype,'doNotTrack',{get:()=>'1',configurable:true})}catch(e){}";

/// What happens elsewhere, told to the window's loop.
pub enum Told {
    Ui(String),
    Title(usize, String),
    Address(usize, String),
    Clean(usize, String),
    /// A page asks for a window; the request waits in [`Rules::popups`].
    Popup,
    /// A page closed itself.
    Close(usize),
    Blocked(usize),
    /// A view got the keyboard: the browser's own page, or else a site's.
    Focused(bool),
    Key(&'static str),
    FullScreen(usize, bool),
    Lists(Box<Engine>),
    /// A download waits in the rules.
    Download,
    /// A page's icon, or one fetched for a shortcut.
    PageIcon(usize, String),
    SiteIcon(String, String),
    Cleared,
    Changed,
    Zoomed(usize, f64),
    /// Whether a tab makes sound.
    Sound(usize, bool),
    /// A view's process ended; 0 is the browser's own page.
    /// An address or file a second start left for us.
    Handed(String),
    Failed(usize, Failed),
}

struct Tab {
    id: usize,
    /// The page shown; empty on the home sky.
    url: String,
    /// Where "forward" leads from the home sky.
    last: String,
    title: String,
    private: bool,
    view: Option<WebView>,
    asleep: bool,
    seen: Instant,
    blocked: u32,
    /// Set while the star flies.
    reveal: Option<Instant>,
    muted: bool,
    sound: bool,
    pinned: bool,
}

struct App {
    // Views go before the window they are in.
    tabs: Vec<Tab>,
    /// Views of closed tabs whose downloads still run, hidden and on an empty page.
    kept: Vec<(usize, WebView)>,
    downloads: downloads::List<webview::Handle>,
    ui: WebView,
    /// The state the page was last given.
    sent: RefCell<String>,
    window: Window,
    context: WebContext,
    proxy: EventLoopProxy<Told>,
    rules: Rc<RefCell<Rules>>,
    saved: Saved,
    folder: PathBuf,
    /// The browser switches; the same for every view, as WebView2 requires.
    switches: String,
    /// The proxy the views were started with; a change needs a restart.
    started_proxy: Option<String>,
    /// Extensions are chosen at start: every view must agree.
    extensions: bool,
    current: usize,
    next: usize,
    panel: String,
    full: bool,
    memory: u64,
    ready: bool,
    /// Whether the browser's own page had the keyboard last.
    ui_focused: bool,
    icons: Icons,
    sites: Sites,
    closed: Closed,
    /// Full screen asked for with F11; `full` is a page's own.
    wide: bool,
    library: Library,
    /// What is searched for in the open list of bookmarks or history.
    query: String,
    /// Room the address suggestions take from the top of a page.
    drop: f64,
    restarts: Restarts,
    /// Held as long as the browser runs, so that only one runs on this data.
    _lock: std::fs::File,
}

fn rect(x: f64, y: f64, width: f64, height: f64) -> Rect {
    Rect {
        position: LogicalPosition::new(x, y).into(),
        size: LogicalSize::new(width.max(0.0), height.max(0.0)).into(),
    }
}

fn size(window: &Window) -> LogicalSize<f64> {
    window.inner_size().to_logical(window.scale_factor())
}

fn host(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    rest.split(['/', '?', '#']).next().unwrap_or_default()
}

fn proxy_of(saved: &Saved) -> Option<String> {
    saved
        .settings
        .proxy_on
        .then(|| proxy_argument(&saved.settings.proxy))
        .flatten()
}

fn switches(saved: &Saved) -> String {
    let proxy = proxy_of(saved);
    let options = privacy::Options {
        proxy_on: proxy.is_some(),
    };
    let mut out = String::new();
    for (name, value) in privacy::switches(options) {
        out.push_str("--");
        out.push_str(name);
        if let Some(value) = value {
            out.push('=');
            out.push_str(&value);
        }
        // Chromium heeds only one list of features: Edge's own two join ours.
        if name == "disable-features" {
            out.push_str(",msWebOOUI,msPdfOOUI");
        }
        out.push(' ');
    }
    // SmartScreen stays on: it warns of dangerous sites.
    if saved.settings.save_memory {
        out.push_str("--renderer-process-limit=4 --js-flags=--optimize-for-size ");
    }
    if let Some(proxy) = proxy {
        out.push_str("--proxy-server=");
        out.push_str(&proxy);
    }
    // Only in the program built for the tests (tests/windows), never in the download.
    #[cfg(feature = "test-hooks")]
    if let Some(port) = std::env::var("FEATHERFALL_TEST_PORT")
        .ok()
        .and_then(|p| p.parse::<u16>().ok())
    {
        out.push_str(&format!(" --remote-debugging-port={port}"));
    }
    out
}

/// The name a site's icon and choices are kept under.
pub fn icon_key(site: &str) -> &str {
    let host = host(site);
    host.strip_prefix("www.").unwrap_or(host)
}

fn extension_names(folder: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let text = std::fs::read_to_string(entry.path().join("manifest.json")).ok()?;
            let manifest: serde_json::Value = serde_json::from_str(&text).ok()?;
            let name = manifest["name"].as_str().unwrap_or_default();
            Some(if name.is_empty() || name.starts_with("__MSG_") {
                entry.file_name().to_string_lossy().into_owned()
            } else {
                name.to_string()
            })
        })
        .collect()
}

fn open_folder(path: &Path) {
    let _ = std::fs::create_dir_all(path);
    // The person's own file manager; nothing to do if it cannot start.
    let _ = std::process::Command::new("explorer").arg(path).spawn();
}

impl App {
    fn index(&self, id: usize) -> Option<usize> {
        self.tabs.iter().position(|t| t.id == id)
    }

    fn current(&self) -> usize {
        self.index(self.current).unwrap_or(0)
    }

    /// `opener` is given for a page's own window, which must share its environment.
    fn page_view(
        &mut self,
        id: usize,
        private: bool,
        opener: Option<ICoreWebView2Environment>,
    ) -> wry::Result<WebView> {
        let title = self.proxy.clone();
        let area = size(&self.window);
        let mut builder = WebViewBuilder::new_with_web_context(&mut self.context)
            .with_bounds(rect(0.0, TOP, area.width, area.height - TOP))
            .with_visible(false)
            .with_focused(false)
            .with_incognito(private)
            .with_additional_browser_args(self.switches.clone())
            .with_browser_extensions_enabled(self.extensions)
            .with_document_title_changed_handler(move |text| {
                let _ = title.send_event(Told::Title(id, text));
            });
        if self.saved.settings.do_not_track {
            builder = builder.with_initialization_script_for_main_only(PRIVACY_SCRIPT, false);
        }
        if self.extensions {
            let folder = self.folder.join("extensions");
            if folder.is_dir() {
                builder = builder.with_extensions_path(folder);
            }
        }
        if let Some(environment) = opener {
            builder = builder.with_environment(environment);
        }
        let view = builder.build_as_child(&self.window)?;
        if let Err(e) = win::guard(&view, id, private, self.rules.clone(), self.proxy.clone()) {
            eprintln!("featherfall: {e}");
        }
        if let Err(e) = win_extras::watch(&view, id, self.proxy.clone()) {
            eprintln!("featherfall: {e}");
        }
        if self.index(id).is_some_and(|i| self.tabs[i].muted) {
            win_extras::mute(&view, true);
        }
        if let Err(e) = win::focus_told(&view, false, self.proxy.clone()) {
            eprintln!("featherfall: {e}");
        }
        if let Err(e) = win::watch(&view, id, self.proxy.clone()) {
            eprintln!("featherfall: {e}");
        }
        Ok(view)
    }

    fn blank_tab(&mut self, private: bool) -> usize {
        let id = self.next;
        self.next += 1;
        self.tabs.push(Tab {
            id,
            url: String::new(),
            last: String::new(),
            title: String::new(),
            private,
            view: None,
            asleep: false,
            seen: Instant::now(),
            blocked: 0,
            reveal: None,
            muted: false,
            sound: false,
            pinned: false,
        });
        id
    }

    fn new_tab(&mut self, url: &str, private: bool) -> wry::Result<()> {
        if self.tabs.len() >= TABS {
            return Ok(());
        }
        let id = self.blank_tab(private);
        self.pick(id)?;
        if !url.is_empty() {
            self.visit(url, false)?;
        }
        Ok(())
    }

    /// A page from the last run, as a sleeping tab: nothing is loaded until it is picked.
    fn restore(&mut self, url: &str) {
        if self.tabs.len() >= TABS || !is_web(url) {
            return;
        }
        self.blank_tab(false);
        if let Some(tab) = self.tabs.last_mut() {
            tab.url = url.into();
            tab.last = url.into();
            tab.asleep = true;
        }
    }

    /// Opens an address or a search in the current tab, with the star first if asked.
    fn visit(&mut self, typed: &str, star: bool) -> wry::Result<()> {
        if typed.trim().is_empty() {
            return Ok(());
        }
        let mut url = to_url(typed, &self.saved.settings.search);
        if self.saved.settings.clean_links {
            url = clean_link(&url).unwrap_or(url);
        }
        self.drop = 0.0;
        let i = self.current();
        if self.tabs[i].view.is_none() {
            let (id, private) = (self.tabs[i].id, self.tabs[i].private);
            self.tabs[i].view = Some(self.page_view(id, private, None)?);
        }
        let star = star
            && self.tabs[i].url.is_empty()
            && self.saved.settings.motion
            && self.saved.settings.shooting_star;
        let tab = &mut self.tabs[i];
        if let Some(view) = &tab.view {
            win::wake(view);
            view.load_url(&url)?;
        }
        tab.asleep = false;
        tab.blocked = 0;
        tab.title.clear();
        tab.url.clone_from(&url);
        tab.last = url;
        tab.reveal = star.then(|| Instant::now() + STAR);
        self.zoom_to_site(i);
        self.layout()
    }

    fn leave_full_screen(&mut self) {
        if !self.full {
            return;
        }
        self.full = false;
        self.window.set_fullscreen(None);
        if let Some(view) = self
            .index(self.current)
            .and_then(|i| self.tabs[i].view.as_ref())
        {
            // The page may be gone already; then there is nothing to tell.
            let _ = view.evaluate_script("document.exitFullscreen&&document.exitFullscreen()");
        }
    }

    fn pick(&mut self, id: usize) -> wry::Result<()> {
        let Some(at) = self.index(id) else {
            return Ok(());
        };
        if id != self.current {
            self.leave_full_screen();
        }
        if let Some(old) = self.index(self.current) {
            self.tabs[old].seen = Instant::now();
            self.tabs[old].reveal = None;
        }
        self.current = id;
        self.drop = 0.0;
        self.tabs[at].seen = Instant::now();
        self.tabs[at].asleep = false;
        if self.tabs[at].view.is_none() && !self.tabs[at].url.is_empty() {
            // It was closed to save memory.
            let (private, url) = (self.tabs[at].private, self.tabs[at].url.clone());
            let view = self.page_view(id, private, None)?;
            view.load_url(&url)?;
            self.tabs[at].view = Some(view);
            self.zoom_to_site(at);
        }
        if let Some(view) = &self.tabs[at].view {
            win::wake(view);
        }
        self.layout()
    }

    /// A window a page asked for becomes a tab, under the same rules as any other.
    fn popup(&mut self) -> wry::Result<()> {
        let Some(popup) = self.rules.borrow_mut().popups.pop_front() else {
            return Ok(());
        };
        let Some(at) = self.index(popup.opener) else {
            return Ok(());
        };
        match new_window(&popup.url, popup.clicked) {
            NewWindow::Refuse => {}
            // Going there makes WebView2 ask the person before it starts a program.
            NewWindow::Program => {
                if let Some(view) = &self.tabs[at].view {
                    view.load_url(&popup.url)?;
                }
            }
            NewWindow::Tab => {
                let blocked = {
                    let rules = self.rules.borrow();
                    rules.block
                        && !rules.is_off(&self.tabs[at].url, self.tabs[at].private)
                        && rules.engine.as_ref().is_some_and(|e| {
                            blocker::blocks(e, &popup.url, &self.tabs[at].url, "subdocument")
                        })
                };
                if blocked {
                    self.tabs[at].blocked += 1;
                } else if self.tabs.len() < TABS {
                    let private = self.tabs[at].private;
                    let Some(environment) = self.tabs[at].view.as_ref().map(|v| v.environment())
                    else {
                        return Ok(());
                    };
                    let id = self.blank_tab(private);
                    let view = self.page_view(id, private, Some(environment))?;
                    // Before the view has gone anywhere, so that it keeps its opener.
                    popup.accept(&view);
                    if let Some(tab) = self.tabs.last_mut() {
                        // Not the address asked for: until it arrives (it may never, with
                        // a "204" answer) the opener can write into the blank page, which
                        // must not carry another site's name.
                        tab.url = "about:blank".into();
                        tab.view = Some(view);
                    }
                    self.pick(id)?;
                }
            }
        }
        Ok(())
    }

    /// True if the window should close.
    fn close(&mut self, id: usize) -> wry::Result<bool> {
        let Some(at) = self.index(id) else {
            return Ok(false);
        };
        if id == self.current {
            self.leave_full_screen();
        }
        let tab = self.tabs.remove(at);
        self.closed.keep(&tab.url, tab.private);
        if tab.private && !self.tabs.iter().any(|t| t.private) {
            self.sites.forget_private();
            self.apply_rules();
        }
        if let Some(view) = tab.view
            && self.downloads.busy(id)
        {
            // Closing the view would end its downloads.
            view.set_visible(false)?;
            view.load_url("about:blank")?;
            self.kept.push((id, view));
        }
        self.downloads.tab_closed(id);
        if self.tabs.is_empty() {
            return Ok(true);
        }
        if id == self.current {
            let next = self.tabs[at.min(self.tabs.len() - 1)].id;
            self.pick(next)?;
        }
        Ok(false)
    }

    /// How many tabs are pinned; they are the first ones.
    fn pins(&self) -> usize {
        self.tabs.iter().filter(|t| t.pinned).count()
    }

    fn pin(&mut self, at: usize) {
        let mut tab = self.tabs.remove(at);
        tab.pinned = !tab.pinned;
        // The end of the pinned ones when pinned, the start of the others when not.
        let wanted = if tab.pinned { usize::MAX } else { 0 };
        let to = extras::tab_place(wanted, self.pins(), self.tabs.len(), tab.pinned);
        self.tabs.insert(to, tab);
    }

    fn move_tab(&mut self, at: usize, wanted: usize) {
        let tab = self.tabs.remove(at);
        let to = extras::tab_place(wanted, self.pins(), self.tabs.len(), tab.pinned);
        self.tabs.insert(to, tab);
    }

    /// The pinned tabs of the last run; each loads only when picked.
    fn restore_pinned(&mut self) {
        // One place stays free for a new tab.
        for url in self.saved.pinned.clone().into_iter().take(TABS - 1) {
            if is_web(&url) {
                self.blank_tab(false);
                if let Some(tab) = self.tabs.last_mut() {
                    tab.pinned = true;
                    tab.asleep = true;
                    tab.url.clone_from(&url);
                    tab.last = url;
                }
            }
        }
    }

    /// Closes the menu, so that the whole page is there again.
    fn close_menu(&mut self) -> wry::Result<()> {
        self.panel.clear();
        self.layout()
    }

    fn screenshot(&mut self) -> wry::Result<()> {
        self.close_menu()?;
        let tab = &self.tabs[self.current()];
        let (Some(view), Some(home)) = (&tab.view, std::env::var_os("USERPROFILE")) else {
            return Ok(());
        };
        if tab.url.is_empty() {
            return Ok(());
        }
        let folder = PathBuf::from(home).join("Downloads");
        let _ = std::fs::create_dir_all(&folder);
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let path = extras::screenshot_path(&folder, stamp);
        let saved = path.clone();
        // Showing the file says it is done.
        let done = move || downloads::show_in_folder(&saved.to_string_lossy());
        if let Err(e) = win_extras::screenshot(view, &path, done) {
            eprintln!("featherfall: {e}");
        }
        Ok(())
    }

    fn fill_screen(&self) {
        let fill = self.full || self.wide;
        self.window
            .set_fullscreen(fill.then_some(Fullscreen::Borderless(None)));
    }

    /// Gives a page the size chosen for its site. Private tabs keep the normal one.
    fn zoom_to_site(&self, i: usize) {
        let tab = &self.tabs[i];
        if let Some(view) = &tab.view
            && !tab.private
        {
            win_extras::set_zoom(view, self.sites.zoom(icon_key(&tab.url)));
        }
    }

    fn focus_current(&self) -> wry::Result<()> {
        let tab = &self.tabs[self.current()];
        match &tab.view {
            Some(view) if !tab.url.is_empty() && tab.reveal.is_none() => view.focus(),
            _ => self.ui.focus(),
        }
    }

    /// Windows gives a returning window the keyboard, but not the view that had it: typing
    /// and the browser's keys would go nowhere.
    fn focus_again(&self) -> wry::Result<()> {
        if self.tabs.is_empty() {
            Ok(())
        } else if self.ui_focused || !self.panel.is_empty() {
            self.ui.focus()
        } else {
            self.focus_current()
        }
    }

    /// Puts every view where it belongs.
    fn layout(&self) -> wry::Result<()> {
        let area = size(&self.window);
        self.ui
            .set_bounds(rect(0.0, 0.0, area.width, area.height))?;
        for tab in &self.tabs {
            let Some(view) = &tab.view else { continue };
            let shown = tab.id == self.current && !tab.url.is_empty() && tab.reveal.is_none();
            if shown {
                let bounds = if self.full {
                    rect(0.0, 0.0, area.width, area.height)
                } else {
                    let panel = if self.panel.is_empty() { 0.0 } else { PANEL };
                    let top = TOP + self.drop;
                    rect(0.0, top, area.width - panel, area.height - top)
                };
                view.set_bounds(bounds)?;
            }
            view.set_visible(shown)?;
            // A page nobody looks at may give memory back.
            let level = if tab.id == self.current {
                MemoryUsageLevel::Normal
            } else {
                MemoryUsageLevel::Low
            };
            let _ = view.set_memory_usage_level(level);
        }
        Ok(())
    }

    /// Sends the browser's page what to show.
    fn show(&self) -> wry::Result<()> {
        if !self.ready || self.tabs.is_empty() {
            return Ok(());
        }
        let tab = &self.tabs[self.current()];
        let tabs: Vec<_> = self
            .tabs
            .iter()
            .map(|t| {
                json!({
                    "id": t.id,
                    "title": t.title,
                    "host": host(&t.url),
                    "asleep": t.asleep,
                    "private": t.private,
                    "current": t.id == self.current,
                    "muted": t.muted,
                    "sound": t.sound,
                    "pinned": t.pinned,
                })
            })
            .collect();
        let extensions = if self.panel == "extensions" {
            extension_names(&self.folder.join("extensions"))
        } else {
            Vec::new()
        };
        let icons: serde_json::Map<String, serde_json::Value> = self
            .tabs
            .iter()
            .map(|t| host(&t.url))
            .chain(self.saved.shortcuts.iter().map(String::as_str))
            .filter_map(|name| Some((name.to_string(), json!(self.icons.get(icon_key(name))?))))
            .collect();
        let downloads = if self.panel == "downloads" {
            self.downloads.json()
        } else {
            Vec::new()
        };
        let state = json!({
            "downloads": downloads,
            "icons": icons,
            "siteOff": self.sites.is_off(icon_key(&tab.url), tab.private),
            "page": !tab.url.is_empty() && tab.reveal.is_none(),
            "tabs": tabs,
            "url": tab.url,
            "bookmarked": self.library.is_bookmarked(&tab.url),
            "blocked": if tab.url.is_empty() { 0 } else { tab.blocked },
            "memory": self.memory,
            "shortcuts": self.saved.shortcuts,
            "names": self.saved.names,
            "settings": self.saved.settings,
            "panel": (!self.panel.is_empty()).then_some(&self.panel),
            "extensions": extensions,
        });
        // Most ticks change nothing; the page then has nothing to redraw.
        let script = format!("ff.apply({state})");
        if *self.sent.borrow() == script {
            return Ok(());
        }
        self.ui.evaluate_script(&script)?;
        *self.sent.borrow_mut() = script;
        Ok(())
    }

    /// Entries for the page, with the icons the browser already has for them.
    fn entries(
        &self,
        entries: &[&crate::library::Entry],
    ) -> (serde_json::Value, serde_json::Value) {
        let icons: serde_json::Map<String, serde_json::Value> = entries
            .iter()
            .map(|e| host(&e.url))
            .filter_map(|name| Some((name.to_string(), json!(self.icons.get(icon_key(name))?))))
            .collect();
        (json!(entries), icons.into())
    }

    /// Fills the open list of bookmarks or history.
    fn send_found(&self) -> wry::Result<()> {
        let found = match self.panel.as_str() {
            "bookmarks" => self.library.bookmarks(&self.query, 200),
            "history" => self.library.history(&self.query, 100),
            _ => return Ok(()),
        };
        let (list, icons) = self.entries(&found);
        let kind = json!(self.panel);
        self.ui
            .evaluate_script(&format!("ff.found({kind},{list},{icons})"))
    }

    fn send_suggestions(&mut self, typed: &str) -> wry::Result<()> {
        let found = self.library.suggest(typed, 6);
        let count = found.len();
        let (list, icons) = self.entries(&found);
        let typed = json!(typed);
        self.ui
            .evaluate_script(&format!("ff.suggest({typed},{list},{icons})"))?;
        // The list hangs below the address bar, where the page view would cover it.
        let drop = if count == 0 {
            0.0
        } else {
            count as f64 * 40.0 + 8.0
        };
        if drop != self.drop {
            self.drop = drop;
            self.layout()?;
        }
        Ok(())
    }

    fn send_background(&self) -> wry::Result<()> {
        let picture = std::fs::read_to_string(self.folder.join("background.txt")).ok();
        self.ui
            .evaluate_script(&format!("ff.background({})", json!(picture)))
    }

    /// Writes what is kept between starts.
    fn save(&mut self) {
        // Forgetting on close keeps no address at all, pinned or not.
        let forget = self.saved.settings.clear_on_close;
        let open = |pinned| {
            self.tabs
                .iter()
                .filter(move |t| t.pinned == pinned && !t.private)
                .map(|t| t.url.as_str())
        };
        let pinned = open(true)
            .filter(|url| !forget && is_web(url))
            .map(String::from)
            .collect();
        let tabs = self.saved.settings.tabs_to_keep(open(false));
        self.saved.pinned = pinned;
        self.saved.tabs = tabs;
        let _ = std::fs::create_dir_all(&self.folder);
        if let Ok(text) = serde_json::to_string_pretty(&self.saved)
            && let Err(e) = recover::save(&self.folder.join("saved.json"), &text)
        {
            eprintln!("featherfall: {e}");
        }
    }

    /// Carries on after a process ended.
    fn failed(&mut self, id: usize, what: Failed) -> wry::Result<()> {
        match what {
            Failed::Engine => {
                match self.restarts.ask(Instant::now()) {
                    Restart::Yes => {}
                    Restart::Already => return Ok(()),
                    Restart::GiveUp => {
                        win::tell("The web engine keeps stopping. Please start Featherfall again.");
                        self.save();
                        std::process::exit(1);
                    }
                }
                // The page views go first, so the new browser's page lies below the new ones.
                // Views kept only to finish a download died with the engine too.
                self.kept.clear();
                for tab in &mut self.tabs {
                    tab.view = None;
                    tab.asleep = false;
                }
                self.ready = false;
                self.ui = ui_view(
                    &mut self.context,
                    &self.window,
                    &self.switches,
                    self.extensions,
                    &self.proxy,
                )?;
                self.pick(self.current)?;
            }
            Failed::Page if id == 0 => {
                self.ready = false;
                self.ui.load_html(UI)?;
            }
            Failed::Page => {
                let Some(i) = self.index(id) else {
                    return Ok(());
                };
                let tab = &mut self.tabs[i];
                if tab.id != self.current || tab.url.is_empty() {
                    // Not looked at: it loads again when picked.
                    tab.view = None;
                    tab.asleep = false;
                } else if let Some(view) = &tab.view {
                    view.load_html(&recover::crash_page(&tab.url))?;
                }
            }
        }
        Ok(())
    }

    /// Asks a site for its icon, through the proxy the pages use.
    fn fetch_icon(&self, site: String) {
        if self.icons.get(icon_key(&site)).is_some() {
            return;
        }
        let proxy = self.proxy.clone();
        let through = self.started_proxy.clone();
        std::thread::spawn(move || {
            if let Some(data) = icons::fetch(&site, through.as_deref()) {
                let _ = proxy.send_event(Told::SiteIcon(site, data));
            }
        });
    }

    /// Takes in the bookmarks of an exported file; says what happened.
    fn import_bookmarks(&mut self, text: &str) -> String {
        match import::bookmarks(text) {
            Ok(found) => {
                let mut added = 0;
                for mark in &found {
                    if !self.library.is_bookmarked(&mark.url) {
                        self.library.toggle_bookmark(&mark.url, &mark.title);
                        added += usize::from(self.library.is_bookmarked(&mark.url));
                    }
                }
                self.library.flush();
                format!("Added {added} bookmarks.")
            }
            Err(_) => "That is not a bookmarks file, or it is too big.".into(),
        }
    }

    /// Tells the person something in the open menu.
    fn note(&self, text: &str) -> wry::Result<()> {
        self.ui
            .evaluate_script(&format!("ff.note({})", json!(text)))
    }

    fn apply_rules(&self) {
        let s = &self.saved.settings;
        let mut rules = self.rules.borrow_mut();
        rules.block = s.blocker;
        rules.cookie_popups = s.cookie_popups;
        rules.refuse_permissions = s.block_permissions;
        rules.do_not_track = s.do_not_track;
        rules.off = self.sites.off(false);
        rules.off_private = self.sites.off(true);
        rules.clean_links = s.clean_links;
    }

    fn command(&mut self, command: &str, arg: &str) -> wry::Result<bool> {
        // Nothing is left to do once the last tab has gone.
        if self.tabs.is_empty() {
            return Ok(false);
        }
        let i = self.current();
        match command {
            "ready" => {
                self.ready = true;
                self.sent.borrow_mut().clear();
                self.send_background()?;
            }
            "go" => {
                self.visit(arg, true)?;
                self.save();
            }
            "new" => self.new_tab("", self.tabs[i].private)?,
            "private" => {
                self.panel.clear();
                self.new_tab("", true)?;
            }
            "pick" => {
                if let Ok(id) = arg.parse() {
                    self.pick(id)?;
                }
            }
            "close" => {
                let closed = self.close(arg.parse().unwrap_or(self.current))?;
                self.save();
                return Ok(closed);
            }
            "back" => {
                let tab = &mut self.tabs[i];
                match &tab.view {
                    Some(view) if !tab.url.is_empty() && win::can_go_back(view) => {
                        win::go_back(view);
                    }
                    _ => tab.url.clear(),
                }
                tab.reveal = None;
                self.layout()?;
            }
            "forward" => {
                let tab = &mut self.tabs[i];
                if let Some(view) = &tab.view {
                    if tab.url.is_empty() {
                        tab.url.clone_from(&tab.last);
                    } else {
                        win::go_forward(view);
                    }
                }
                self.layout()?;
            }
            "reload" => {
                let tab = &mut self.tabs[i];
                if let Some(view) = &tab.view
                    && !tab.url.is_empty()
                {
                    tab.blocked = 0;
                    view.reload()?;
                }
            }
            "reopen" => {
                // A full row keeps the address for later.
                if self.tabs.len() < TABS
                    && let Some(url) = self.closed.take()
                {
                    self.new_tab(&url, false)?;
                    self.save();
                }
            }
            "mute" => {
                let at = arg.parse().ok().and_then(|id| self.index(id)).unwrap_or(i);
                let tab = &mut self.tabs[at];
                tab.muted = !tab.muted;
                if let Some(view) = &tab.view {
                    win_extras::mute(view, tab.muted);
                }
            }
            "pin" => {
                let at = arg.parse().ok().and_then(|id| self.index(id)).unwrap_or(i);
                self.pin(at);
                self.close_menu()?;
                self.save();
            }
            "tabmove" => {
                if let Some((id, to)) = arg.split_once(' ')
                    && let Some(at) = id.parse().ok().and_then(|id| self.index(id))
                    && let Ok(to) = to.parse()
                {
                    self.move_tab(at, to);
                    self.save();
                }
            }
            "pip" => {
                self.close_menu()?;
                let tab = &self.tabs[self.current()];
                if let Some(view) = &tab.view
                    && !tab.url.is_empty()
                {
                    win_extras::picture_in_picture(view);
                }
            }
            "screenshot" => self.screenshot()?,
            "find" => {
                let tab = &self.tabs[i];
                if let Some(view) = &tab.view
                    && !tab.url.is_empty()
                {
                    view.focus()?;
                    win_extras::find(view);
                }
            }
            "fullscreen" => {
                self.wide = !self.wide;
                self.fill_screen();
            }
            "zoom_in" | "zoom_out" | "zoom_reset" => {
                let tab = &self.tabs[i];
                if let Some(view) = &tab.view
                    && !tab.url.is_empty()
                {
                    let zoom = extras::zoom_step(win_extras::zoom(view), command);
                    win_extras::set_zoom(view, zoom);
                    if !tab.private {
                        self.sites.set_zoom(icon_key(&tab.url), zoom);
                    }
                }
            }
            "site" => {
                let private = self.tabs[i].private;
                let site = icon_key(&self.tabs[i].url).to_string();
                self.sites.toggle(&site, private);
                self.apply_rules();
                return self.command("reload", "");
            }
            "next" | "prev" | "tab1" | "tab2" | "tab3" | "tab4" | "tab5" | "tab6" | "tab7"
            | "tab8" | "tab9" => {
                if let Some(at) = extras::tab_target(command, i, self.tabs.len()) {
                    self.pick(self.tabs[at].id)?;
                }
            }
            "home" => {
                self.tabs[i].url.clear();
                self.tabs[i].reveal = None;
                self.layout()?;
            }
            "add" => {
                let before = self.saved.shortcuts.len();
                self.saved.add_shortcut(arg);
                self.save();
                // Through the proxy the pages use, whatever the setting says by now.
                if self.saved.shortcuts.len() > before
                    && let Some(site) = self.saved.shortcuts.last()
                {
                    self.fetch_icon(site.clone());
                }
            }
            "move" | "rename" => {
                self.saved.arrange(command, arg);
                self.save();
            }
            "remove" => {
                self.saved.remove_shortcut(arg);
                self.save();
            }
            "bookmark" => {
                let tab = &self.tabs[i];
                if !tab.url.is_empty() {
                    self.library.toggle_bookmark(&tab.url, &tab.title);
                    self.library.flush();
                    self.send_found()?;
                }
            }
            "history" => {
                let next = if self.panel == "history" {
                    ""
                } else {
                    "history"
                };
                return self.command("panel", next);
            }
            "lookup" => {
                self.query = arg.chars().take(200).collect();
                self.send_found()?;
            }
            "forget" => {
                if self.panel == "bookmarks" {
                    self.library.remove_bookmark(arg);
                } else {
                    self.library.forget(arg);
                }
                self.library.flush();
                self.send_found()?;
            }
            "clearhistory" => {
                self.library.clear_history();
                self.library.flush();
                self.send_found()?;
            }
            "suggest" => self.send_suggestions(arg)?,
            "panel" => {
                self.query.clear();
                self.panel = arg.to_string();
                self.layout()?;
                if !arg.is_empty() {
                    self.ui.focus()?;
                }
            }
            "background" => {
                if arg.starts_with("data:image/") && arg.len() < 8_000_000 {
                    let _ = std::fs::create_dir_all(&self.folder);
                    if let Err(e) = std::fs::write(self.folder.join("background.txt"), arg) {
                        eprintln!("featherfall: {e}");
                    }
                    self.send_background()?;
                }
            }
            "nopicture" => {
                // It may not be there.
                let _ = std::fs::remove_file(self.folder.join("background.txt"));
                self.send_background()?;
            }
            "clear" => {
                self.downloads.clear();
                self.icons.clear();
                self.sites.forget_zoom();
                self.closed.clear();
                self.library.clear_history();
                self.library.flush();
                if let Err(e) = win::clear(&self.ui, || {}) {
                    eprintln!("featherfall: {e}");
                }
            }
            "downloads" => {
                if let Some(home) = std::env::var_os("USERPROFILE") {
                    open_folder(&PathBuf::from(home).join("Downloads"));
                }
            }
            "dl" => self.download(arg),
            "importbookmarks" => {
                let said = self.import_bookmarks(arg);
                self.note(&said)?;
            }
            "importsettings" => {
                let said = if import::import_settings(arg, &mut self.saved).is_ok() {
                    self.apply_rules();
                    self.save();
                    "Settings taken over. Check the privacy switches."
                } else {
                    "That is not a Featherfall settings file."
                };
                self.note(said)?;
            }
            "exportsettings" => {
                let written = std::env::var_os("USERPROFILE").is_some_and(|home| {
                    let file = PathBuf::from(home).join("Downloads/featherfall-settings.json");
                    std::fs::write(file, import::export_settings(&self.saved)).is_ok()
                });
                self.note(if written {
                    "Saved to Downloads as featherfall-settings.json."
                } else {
                    "Could not write to the Downloads folder."
                })?;
            }
            "extfolder" => open_folder(&self.folder.join("extensions")),
            "address" => {
                self.leave_full_screen();
                self.layout()?;
                self.ui.focus()?;
                self.ui.evaluate_script(
                    "(document.getElementById(document.getElementById('top').hidden?'where':'addr')).focus()",
                )?;
            }
            _ => {
                if let Some(name) = command.strip_prefix("set:") {
                    self.saved.settings.set(name, arg);
                    self.apply_rules();
                    self.save();
                }
            }
        }
        Ok(false)
    }

    /// A button of the downloads list: `action` or `action:id`.
    fn download(&mut self, arg: &str) {
        let (action, id) = arg.split_once(':').unwrap_or((arg, ""));
        if action == "clear" {
            self.downloads.clear();
            return;
        }
        let Some(item) = id.parse().ok().and_then(|id| self.downloads.get(id)) else {
            return;
        };
        match action {
            "open" if item.state == downloads::State::Done => downloads::open(&item.path),
            "show" => downloads::show_in_folder(&item.path),
            _ => webview::act(&item.handle, action),
        }
        self.downloads.refresh(webview::progress);
    }

    /// Returns true when the window should close.
    fn told(&mut self, told: Told) -> wry::Result<bool> {
        match told {
            Told::Ui(message) => {
                // The page may have changed itself; tell it again how things are.
                self.sent.borrow_mut().clear();
                if let Ok((command, arg)) = serde_json::from_str::<(String, String)>(&message) {
                    let close = self.command(&command, &arg)?;
                    if close {
                        return Ok(true);
                    }
                }
            }
            Told::Key(command) => {
                if self.command(command, "")? {
                    return Ok(true);
                }
                // Keys go to whatever has the focus: after a change of tab, the new one.
                if matches!(
                    command,
                    "new" | "private" | "close" | "reopen" | "next" | "prev"
                ) || command.starts_with("tab")
                {
                    self.focus_current()?;
                }
            }
            Told::Title(id, title) => {
                if let Some(i) = self.index(id) {
                    let tab = &mut self.tabs[i];
                    tab.title = title;
                    if !tab.private && !tab.url.is_empty() {
                        self.library.retitle(&tab.url, &tab.title);
                    }
                }
            }
            Told::Address(id, url) => {
                // Not while on the home sky, and not the empty page a view starts with.
                if let Some(i) = self.index(id)
                    && !self.tabs[i].url.is_empty()
                    && is_web(&url)
                {
                    if !self.tabs[i].private {
                        self.library.visit(&url);
                    }
                    let moved = icon_key(&self.tabs[i].url) != icon_key(&url);
                    self.tabs[i].url.clone_from(&url);
                    self.tabs[i].last = url;
                    if moved {
                        self.zoom_to_site(i);
                    }
                    self.save();
                }
            }
            Told::Clean(id, url) => {
                if let Some(view) = self.index(id).and_then(|i| self.tabs[i].view.as_ref()) {
                    view.load_url(&url)?;
                }
            }
            Told::Popup => self.popup()?,
            Told::Close(id) => {
                if self.close(id)? {
                    return Ok(true);
                }
                self.save();
            }
            Told::Blocked(id) => {
                if let Some(i) = self.index(id) {
                    self.tabs[i].blocked += 1;
                    // A busy page blocks hundreds: the count follows at the next tick.
                    return Ok(false);
                }
            }
            Told::FullScreen(id, full) => {
                // A tab that is not looked at does not get to take the screen.
                if id != self.current {
                    return Ok(false);
                }
                self.full = full;
                self.fill_screen();
                self.layout()?;
            }
            Told::Lists(engine) => self.rules.borrow_mut().engine = Some(*engine),
            Told::Cleared => return Ok(true),
            Told::PageIcon(id, data) => {
                if let Some(i) = self.index(id)
                    && !self.tabs[i].private
                {
                    let key = icon_key(&self.tabs[i].url).to_string();
                    self.icons.keep(&key, &data);
                }
            }
            Told::SiteIcon(site, data) => self.icons.keep(icon_key(&site), &data),
            Told::Changed => {}
            Told::Zoomed(id, factor) => {
                if let Some(i) = self.index(id)
                    && !self.tabs[i].private
                {
                    self.sites.set_zoom(icon_key(&self.tabs[i].url), factor);
                }
            }
            Told::Sound(id, sound) => {
                if let Some(i) = self.index(id) {
                    self.tabs[i].sound = sound;
                }
            }
            Told::Download => {
                let started = std::mem::take(&mut *self.rules.borrow().started.borrow_mut());
                for (tab, handle) in started {
                    let private = self.index(tab).is_none_or(|i| self.tabs[i].private);
                    let progress = webview::progress(&handle);
                    self.downloads.add(tab, private, progress, handle);
                }
            }
            Told::Handed(url) => {
                self.new_tab(&url, false)?;
                self.save();
            }
            Told::Failed(id, what) => self.failed(id, what)?,
            Told::Focused(ui) => {
                self.ui_focused = ui;
                return Ok(false);
            }
        }
        self.show()?;
        Ok(false)
    }

    /// Once a second: the star, sleeping tabs and the memory number.
    fn tick(&mut self, count: u32) -> wry::Result<()> {
        if self.tabs.is_empty() {
            return Ok(());
        }
        // Opened as an event of its own, never from here: building a view runs a nested
        // message loop, which panics the window's loop when the timer fired between events.
        for url in files::handed_over(&self.folder) {
            let _ = self.proxy.send_event(Told::Handed(url));
        }
        let now = Instant::now();
        let mut revealed = false;
        for tab in &mut self.tabs {
            if tab.reveal.is_some_and(|at| at <= now) {
                tab.reveal = None;
                revealed = true;
            }
        }
        if revealed {
            self.layout()?;
            if let Some(view) = &self.tabs[self.current()].view {
                view.focus()?;
            }
        }
        self.downloads.refresh(webview::progress);
        self.kept.retain(|(id, _)| self.downloads.busy(*id));
        let after = self.saved.settings.sleep_after;
        for tab in &mut self.tabs {
            // A tab that is downloading stays awake.
            if tab.id == self.current || after == 0 || self.downloads.busy(tab.id) {
                continue;
            }
            let idle = tab.seen.elapsed();
            if let Some(view) = &tab.view {
                if !tab.asleep && idle >= Duration::from_secs(after) {
                    tab.asleep = win::sleep(view);
                } else if tab.asleep && idle >= DISCARD && !tab.url.is_empty() && !tab.private {
                    // A private tab is never closed: its sign-ins live only as long as it.
                    tab.view = None;
                    tab.sound = false;
                }
            }
        }
        if count.is_multiple_of(5) {
            self.library.flush();
        }
        if count.is_multiple_of(3) {
            self.memory = win::memory(&self.ui) / (1024 * 1024);
        }
        self.show()
    }
}

/// The browser's own page. Made before any page view, so each of those lies on top of it.
fn ui_view(
    context: &mut WebContext,
    window: &Window,
    switches: &str,
    extensions: bool,
    proxy: &EventLoopProxy<Told>,
) -> wry::Result<WebView> {
    let messages = proxy.clone();
    let area = size(window);
    let first = std::sync::OnceLock::new();
    let ui = WebViewBuilder::new_with_web_context(context)
        .with_bounds(rect(0.0, 0.0, area.width, area.height))
        .with_additional_browser_args(switches.to_string())
        .with_browser_extensions_enabled(extensions)
        .with_background_color((13, 17, 48, 255))
        .with_html(UI)
        // The browser's own page goes nowhere else: not even to another `data:` page.
        .with_navigation_handler(move |url| {
            url.starts_with("about:")
                || (url.starts_with("data:") && *first.get_or_init(|| url.clone()) == url)
        })
        .with_new_window_req_handler(|_, _| NewWindowResponse::Deny)
        .with_ipc_handler(move |request| {
            let _ = messages.send_event(Told::Ui(request.into_body()));
        })
        .build_as_child(window)?;
    win::no_zoom(&ui);
    win_extras::no_engine_keys(&ui);
    win::shortcuts(&ui, proxy.clone())?;
    win::watch(&ui, 0, proxy.clone())?;
    win::focus_told(&ui, true, proxy.clone())?;
    Ok(ui)
}

/// The addresses and files the program was started with.
fn start_addresses() -> Vec<String> {
    std::env::args()
        .skip(1)
        .filter(|a| !a.starts_with("--"))
        .map(|a| files::argument(&a))
        .collect()
}

fn start(events: &EventLoop<Told>) -> Result<App, Box<dyn std::error::Error>> {
    let local = std::env::var_os("LOCALAPPDATA").ok_or("LOCALAPPDATA is not set")?;
    let folder = PathBuf::from(local).join("Featherfall");
    std::fs::create_dir_all(&folder)?;
    let lock = std::fs::File::create(folder.join("lock"))?;
    if lock.try_lock().is_err() {
        // Two would write over each other's settings, or clear data the other is using.
        // Handed to the one that runs, which would otherwise never hear of them.
        if let Err(e) = files::hand_over(&folder, &start_addresses()) {
            eprintln!("featherfall: {e}");
        }
        win::show_other();
        std::process::exit(0);
    }
    let saved: Saved = recover::load(&folder.join("saved.json")).unwrap_or_default();
    if saved.settings.clear_on_close {
        // Also here, in case the last run ended without closing properly.
        let _ = std::fs::remove_dir_all(folder.join("web"));
    }

    // Resource 1 is the icon build.rs puts into the program.
    let icon = tao::window::Icon::from_resource(1, None).ok();
    // A screen too small for the window gets it maximized, or its bottom bar is cut off.
    let small = events.primary_monitor().is_some_and(|m| {
        let screen = m.size().to_logical::<f64>(m.scale_factor());
        screen.width < 1320.0 || screen.height < 940.0
    });
    let window = WindowBuilder::new()
        .with_maximized(small)
        .with_title("Featherfall")
        .with_inner_size(LogicalSize::new(1280.0, 860.0))
        .with_min_inner_size(LogicalSize::new(760.0, 520.0))
        .with_window_icon(icon.clone())
        .with_taskbar_icon(icon)
        .build(events)?;
    let proxy = events.create_proxy();
    let mut context = WebContext::new(Some(folder.join("web")));
    let switches = switches(&saved);
    let extensions = saved.settings.extensions;
    let ui = ui_view(&mut context, &window, &switches, extensions, &proxy)?;

    let lists = folder.join("lists");
    let started_proxy = proxy_of(&saved);
    let through = started_proxy.clone();
    let engines = proxy.clone();
    std::thread::spawn(move || {
        let send = |folder: &Path| {
            let _ = engines.send_event(Told::Lists(Box::new(blocker::build(folder))));
        };
        send(&lists);
        if blocker::refresh(&lists, through.as_deref()) {
            send(&lists);
        }
    });

    let mut app = App {
        tabs: Vec::new(),
        kept: Vec::new(),
        downloads: Default::default(),
        ui,
        sent: RefCell::default(),
        window,
        context,
        proxy,
        rules: Rc::default(),
        saved,
        folder,
        switches,
        started_proxy,
        extensions,
        current: 0,
        next: 1,
        panel: String::new(),
        full: false,
        memory: 0,
        ready: false,
        ui_focused: true,
        icons: Icons::default(),
        sites: Sites::default(),
        closed: Closed::default(),
        wide: false,
        library: Library::default(),
        query: String::new(),
        drop: 0.0,
        restarts: Restarts::default(),
        _lock: lock,
    };
    app.library = Library::load(app.folder.join("library.json"));
    if app.saved.settings.clear_on_close {
        app.library.clear_history();
        app.library.flush();
    }
    app.icons = Icons::load(app.folder.join("icons.json"));
    app.sites = Sites::load(app.folder.join("sites.json"));
    if app.saved.settings.clear_on_close {
        // What tells where someone has been, if the last run did not get to wipe it.
        app.icons.clear();
        app.sites.forget_zoom();
    }
    app.apply_rules();
    for site in &app.saved.shortcuts {
        app.fetch_icon(site.clone());
    }
    app.restore_pinned();
    let pins = app.tabs.len();
    // Only the tab that is looked at loads now: start-up then does not grow with the tabs.
    for url in app.saved.tabs.clone() {
        app.restore(&url);
    }
    let open = start_addresses();
    if open.is_empty() {
        // A pinned tab waits to be picked; a reopened one is shown.
        match app.tabs.get(pins..).and_then(<[Tab]>::last).map(|t| t.id) {
            Some(last) => app.pick(last)?,
            None => app.new_tab("", false)?,
        }
    }
    for url in open {
        app.new_tab(&url, false)?;
    }
    // For the pictures the build takes of the program.
    if let Some(panel) = std::env::args().find_map(|a| a.strip_prefix("--panel=").map(String::from))
    {
        app.command("panel", &panel)?;
    }
    Ok(app)
}

pub fn run() {
    // Without the runtime there is no page to say so on.
    if wry::webview_version().map_or(true, |v| v.is_empty()) {
        if win::ask(&recover::start_message(true, "")) {
            let _ = std::process::Command::new("explorer")
                .arg(recover::RUNTIME_PAGE)
                .spawn();
        }
        std::process::exit(1);
    }
    let events: EventLoop<Told> = EventLoopBuilder::with_user_event().build();
    let mut app = match start(&events) {
        Ok(app) => app,
        Err(e) => {
            // There is no console to print to.
            win::tell(&recover::start_message(false, &e.to_string()));
            std::process::exit(1);
        }
    };
    let proxy = events.create_proxy();
    let mut next_tick = Instant::now() + Duration::from_secs(1);
    let mut ticks = 0;
    let mut closing: Option<Instant> = None;
    events.run(move |event, _, flow| {
        let result = match event {
            Event::UserEvent(told) => app.told(told),
            Event::WindowEvent { event, .. } => match event {
                WindowEvent::CloseRequested => Ok(true),
                WindowEvent::Focused(true) => app.focus_again().map(|()| false),
                WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
                    app.layout().map(|()| false)
                }
                _ => Ok(false),
            },
            _ => Ok(false),
        };
        let mut close = match result {
            Ok(close) => close,
            Err(e) => {
                eprintln!("featherfall: {e}");
                false
            }
        };
        if Instant::now() >= next_tick && !close && closing.is_none() {
            next_tick = Instant::now() + Duration::from_secs(1);
            ticks += 1;
            if let Err(e) = app.tick(ticks) {
                eprintln!("featherfall: {e}");
            }
        }
        if close && closing.is_none() {
            app.save();
            if app.saved.settings.clear_on_close {
                app.library.clear_history();
                app.icons.clear();
                app.sites.forget_zoom();
                // Wait for the data to be gone before ending.
                let done = proxy.clone();
                let cleared = win::clear(&app.ui, move || {
                    let _ = done.send_event(Told::Cleared);
                });
                if cleared.is_ok() {
                    app.window.set_visible(false);
                    closing = Some(Instant::now() + Duration::from_secs(5));
                    close = false;
                }
            }
            app.library.flush();
        } else if closing.is_some_and(|at| !close && Instant::now() >= at) {
            close = true;
        }
        let reveal = app.tabs.iter().filter_map(|t| t.reveal).min();
        if closing.is_none()
            && reveal.is_some_and(|at| at <= Instant::now())
            && let Err(e) = app.tick(1)
        {
            eprintln!("featherfall: {e}");
        }
        let wait = app
            .tabs
            .iter()
            .filter_map(|t| t.reveal)
            .fold(next_tick, Instant::min);
        *flow = if close {
            ControlFlow::Exit
        } else {
            ControlFlow::WaitUntil(closing.unwrap_or(wait))
        };
    });
}
