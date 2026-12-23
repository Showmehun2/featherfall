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
use wry::{NewWindowResponse, Rect, WebContext, WebView, WebViewBuilder, WebViewBuilderExtWindows};

use crate::blocker;
use crate::downloads::{self, webview};
use crate::extras::{self, Closed, Sites};
use crate::icons::{self, Icons};
use crate::library::Library;
use crate::model::{Saved, TABS, clean_link, is_web, proxy_argument, to_url};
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
    Popup(usize, String),
    Blocked(usize),
    Key(&'static str),
    FullScreen(bool),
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
}

struct App {
    // Views go before the window they are in.
    tabs: Vec<Tab>,
    /// Views of closed tabs whose downloads still run, hidden and on an empty page.
    kept: Vec<(usize, WebView)>,
    downloads: downloads::List<webview::Handle>,
    ui: WebView,
    window: Window,
    context: WebContext,
    proxy: EventLoopProxy<Told>,
    rules: Rc<RefCell<Rules>>,
    saved: Saved,
    folder: PathBuf,
    /// The browser switches; the same for every view, as WebView2 requires.
    switches: String,
    /// Extensions are chosen at start: every view must agree.
    extensions: bool,
    current: usize,
    next: usize,
    panel: String,
    full: bool,
    memory: u64,
    ready: bool,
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

fn switches(saved: &Saved) -> String {
    let proxy = saved
        .settings
        .proxy_on
        .then(|| proxy_argument(&saved.settings.proxy))
        .flatten();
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
        out.push_str("--renderer-process-limit=4 ");
    }
    if let Some(proxy) = proxy {
        out.push_str("--proxy-server=");
        out.push_str(&proxy);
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

    fn page_view(&mut self, id: usize, private: bool) -> wry::Result<WebView> {
        let (title, links, popup) = (self.proxy.clone(), self.proxy.clone(), self.proxy.clone());
        let clean = self.saved.settings.clean_links;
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
            })
            .with_navigation_handler(move |url| match clean_link(&url) {
                Some(better) if clean => {
                    let _ = links.send_event(Told::Clean(id, better));
                    false
                }
                _ => true,
            })
            .with_new_window_req_handler(move |url, features| {
                // A small window a site opens (to sign in) must stay one to work.
                if features.size.is_some() {
                    return NewWindowResponse::Allow;
                }
                let _ = popup.send_event(Told::Popup(id, url));
                NewWindowResponse::Deny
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
        let view = builder.build_as_child(&self.window)?;
        if let Err(e) = win::guard(&view, id, self.rules.clone(), self.proxy.clone()) {
            eprintln!("featherfall: {e}");
        }
        if let Err(e) = win_extras::watch(&view, id, self.proxy.clone()) {
            eprintln!("featherfall: {e}");
        }
        if self.index(id).is_some_and(|i| self.tabs[i].muted) {
            win_extras::mute(&view, true);
        }
        if let Err(e) = win::watch(&view, id, self.proxy.clone()) {
            eprintln!("featherfall: {e}");
        }
        Ok(view)
    }

    fn new_tab(&mut self, url: &str, private: bool) -> wry::Result<()> {
        if self.tabs.len() >= TABS {
            return Ok(());
        }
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
        });
        self.pick(id)?;
        if !url.is_empty() {
            self.visit(url, false)?;
        }
        Ok(())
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
            self.tabs[i].view = Some(self.page_view(id, private)?);
        }
        let star = star && self.tabs[i].url.is_empty() && self.saved.settings.motion;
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

    fn pick(&mut self, id: usize) -> wry::Result<()> {
        let Some(at) = self.index(id) else {
            return Ok(());
        };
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
            let view = self.page_view(id, private)?;
            view.load_url(&url)?;
            self.tabs[at].view = Some(view);
            self.zoom_to_site(at);
        }
        if let Some(view) = &self.tabs[at].view {
            win::wake(view);
        }
        self.layout()
    }

    /// True if the window should close.
    fn close(&mut self, id: usize) -> wry::Result<bool> {
        let Some(at) = self.index(id) else {
            return Ok(false);
        };
        let tab = self.tabs.remove(at);
        self.closed.keep(&tab.url, tab.private);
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
        }
        Ok(())
    }

    /// Sends the browser's page what to show.
    fn show(&self) -> wry::Result<()> {
        if !self.ready {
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
            "siteOff": self.sites.is_off(icon_key(&tab.url)),
            "page": !tab.url.is_empty() && tab.reveal.is_none(),
            "tabs": tabs,
            "url": tab.url,
            "bookmarked": self.library.is_bookmarked(&tab.url),
            "blocked": tab.blocked,
            "memory": self.memory,
            "shortcuts": self.saved.shortcuts,
            "settings": self.saved.settings,
            "panel": (!self.panel.is_empty()).then_some(&self.panel),
            "extensions": extensions,
        });
        self.ui.evaluate_script(&format!("ff.apply({state})"))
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
        self.saved.tabs = if self.saved.settings.restore_tabs {
            self.tabs
                .iter()
                .filter(|t| !t.private && is_web(&t.url))
                .map(|t| t.url.clone())
                .collect()
        } else {
            Vec::new()
        };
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

    fn apply_rules(&self) {
        let s = &self.saved.settings;
        let mut rules = self.rules.borrow_mut();
        rules.block = s.blocker;
        rules.cookie_popups = s.cookie_popups;
        rules.refuse_permissions = s.block_permissions;
        rules.do_not_track = s.do_not_track;
        rules.off = self.sites.off().cloned().collect();
    }

    fn command(&mut self, command: &str, arg: &str) -> wry::Result<bool> {
        let i = self.current();
        match command {
            "ready" => {
                self.ready = true;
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
                // Not past a proxy: the request would show the person's own address.
                if self.saved.shortcuts.len() > before
                    && !self.saved.settings.proxy_on
                    && let Some(site) = self.saved.shortcuts.last().cloned()
                    && self.icons.get(icon_key(&site)).is_none()
                {
                    let proxy = self.proxy.clone();
                    std::thread::spawn(move || {
                        if let Some(data) = icons::fetch(&site) {
                            let _ = proxy.send_event(Told::SiteIcon(site, data));
                        }
                    });
                }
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
            "find" => {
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
            "extfolder" => open_folder(&self.folder.join("extensions")),
            "address" => {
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
            Told::Popup(id, url) => {
                let wanted = is_web(&url) && {
                    let rules = self.rules.borrow();
                    let page = self.index(id).map_or("", |i| &self.tabs[i].url);
                    !(rules.block
                        && !rules.is_off(page)
                        && rules
                            .engine
                            .as_ref()
                            .is_some_and(|e| blocker::blocks(e, &url, page, "popup")))
                };
                if wanted {
                    let private = self.index(id).is_some_and(|i| self.tabs[i].private);
                    self.new_tab(&url, private)?;
                }
            }
            Told::Blocked(id) => {
                if let Some(i) = self.index(id) {
                    self.tabs[i].blocked += 1;
                    // A busy page blocks hundreds: the count follows at the next tick.
                    return Ok(false);
                }
            }
            Told::FullScreen(full) => {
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
            Told::Failed(id, what) => self.failed(id, what)?,
        }
        self.show()?;
        Ok(false)
    }

    /// Once a second: the star, sleeping tabs and the memory number.
    fn tick(&mut self, count: u32) -> wry::Result<()> {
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
                } else if tab.asleep && idle >= DISCARD && !tab.url.is_empty() {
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
    let ui = WebViewBuilder::new_with_web_context(context)
        .with_bounds(rect(0.0, 0.0, area.width, area.height))
        .with_additional_browser_args(switches.to_string())
        .with_browser_extensions_enabled(extensions)
        .with_background_color((13, 17, 48, 255))
        .with_html(UI)
        // The browser's own page goes nowhere else.
        .with_navigation_handler(|url| url.starts_with("data:") || url.starts_with("about:"))
        .with_new_window_req_handler(|_, _| NewWindowResponse::Deny)
        .with_ipc_handler(move |request| {
            let _ = messages.send_event(Told::Ui(request.into_body()));
        })
        .build_as_child(window)?;
    win::no_zoom(&ui);
    win_extras::no_engine_keys(&ui);
    win::shortcuts(&ui, proxy.clone())?;
    win::watch(&ui, 0, proxy.clone())?;
    Ok(ui)
}

fn start(events: &EventLoop<Told>) -> Result<App, Box<dyn std::error::Error>> {
    let local = std::env::var_os("LOCALAPPDATA").ok_or("LOCALAPPDATA is not set")?;
    let folder = PathBuf::from(local).join("Featherfall");
    let saved: Saved = recover::load(&folder.join("saved.json")).unwrap_or_default();
    if saved.settings.clear_on_close {
        // Also here, in case the last run ended without closing properly.
        let _ = std::fs::remove_dir_all(folder.join("web"));
    }

    // Resource 1 is the icon build.rs puts into the program.
    let icon = tao::window::Icon::from_resource(1, None).ok();
    let window = WindowBuilder::new()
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
    let engines = proxy.clone();
    std::thread::spawn(move || {
        let send = |folder: &Path| {
            let _ = engines.send_event(Told::Lists(Box::new(blocker::build(folder))));
        };
        send(&lists);
        if blocker::refresh(&lists) {
            send(&lists);
        }
    });

    let mut app = App {
        tabs: Vec::new(),
        kept: Vec::new(),
        downloads: Default::default(),
        ui,
        window,
        context,
        proxy,
        rules: Rc::default(),
        saved,
        folder,
        switches,
        extensions,
        current: 0,
        next: 1,
        panel: String::new(),
        full: false,
        memory: 0,
        ready: false,
        icons: Icons::default(),
        sites: Sites::default(),
        closed: Closed::default(),
        wide: false,
        library: Library::default(),
        query: String::new(),
        drop: 0.0,
        restarts: Restarts::default(),
    };
    app.library = Library::load(app.folder.join("library.json"));
    if app.saved.settings.clear_on_close {
        app.library.clear_history();
        app.library.flush();
    }
    app.icons = Icons::load(app.folder.join("icons.json"));
    app.sites = Sites::load(app.folder.join("sites.json"));
    app.apply_rules();
    let mut open: Vec<String> = app.saved.tabs.clone();
    open.extend(std::env::args().skip(1).filter(|a| !a.starts_with("--")));
    if open.is_empty() {
        app.new_tab("", false)?;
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
        if Instant::now() >= next_tick {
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
        if reveal.is_some_and(|at| at <= Instant::now())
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
            ControlFlow::WaitUntil(wait)
        };
    });
}
