//! The window: tabs, their web views, and the messages from the browser's own page.

use std::cell::RefCell;
use std::hash::{BuildHasher, RandomState};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use adblock::Engine;
use serde_json::json;
use tao::dpi::{LogicalPosition, LogicalSize};
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoop, EventLoopBuilder, EventLoopProxy};
#[cfg(windows)]
use tao::platform::windows::{IconExtWindows, WindowBuilderExtWindows};
use tao::window::ResizeDirection;
use tao::window::{Fullscreen, Window, WindowBuilder};
#[cfg(windows)]
use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Environment as Environment;
#[cfg(windows)]
use wry::{MemoryUsageLevel, WebViewBuilderExtWindows, WebViewExtWindows};
use wry::{NewWindowResponse, Rect, WebContext, WebView, WebViewBuilder};
use zeroize::Zeroizing;

use crate::addons;
use crate::blocker;
use crate::browsers::{self, Family};
#[cfg(not(windows))]
use crate::compat::{BuilderExt, Environment, MemoryUsageLevel, ViewExt, WindowExt};
use crate::downloads::{self, webview};
use crate::extras::{self, Closed, Sites};
use crate::files;
use crate::firefox;
use crate::icons::{self, Icons};
use crate::import;
use crate::lang;
use crate::library::Library;
use crate::look;
use crate::model::{
    NewWindow, Saved, TABS, clean_link, is_web, new_window, proxy_argument, search_url, to_url,
};
use crate::platform;
use crate::privacy;
use crate::recover::{self, Failed, Restart, Restarts};
use crate::rest;
use crate::suggest;
use crate::translate;
use crate::update;
use crate::vault::session::{self, Session};
use crate::win::{self, Rules};
use crate::win_extras;

mod commands;
mod events;
mod extra;
mod passwords;
mod quiet;
mod screen;
mod tabs;
mod updates;

/// Where a new page stands until it is laid out: under Featherfall's tabs and address bar.
const TOP: f64 = 138.0;
/// How long the shooting star flies before the page shows.
const STAR: Duration = Duration::from_millis(1500);
/// How long a page is given to say whether closing its tab would lose something.
const ANSWER: Duration = Duration::from_secs(5);
/// How many seconds a page is left after loading before its leftovers are thrown away.
const TIDY: u8 = 5;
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
    /// The lists in WebKit's form, to be compiled.
    #[cfg(not(windows))]
    Rules(Vec<(&'static str, String)>),
    /// One of them is compiled and waits for the pages.
    #[cfg(not(windows))]
    Filtered,
    /// What the search engine thinks was being typed.
    Searches(String, Vec<String>),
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
    /// An address or file a second start left for us.
    Handed(String),
    /// A newer version is out.
    Update(update::Release),
    /// Its setup file was fetched and checked, or that failed.
    Got(Option<PathBuf>),
    /// Whether closing this tab would lose something.
    Keep(usize, bool),
    /// A page finished loading and wants the colourblind filter. Not said on Windows.
    #[cfg(not(windows))]
    Tint(usize),
    /// A view's process ended; 0 is the browser's own page.
    Failed(usize, Failed),
    /// The thread making the vault's key is done.
    Unlocked(Box<session::Opened>),
    /// What login.js answered in a page.
    Form(session::Asked, Zeroizing<String>),
    /// A page or a part of one came with a certificate that is wrong, from this address.
    BadCertificate(String),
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
    /// Shows the settings, not a page.
    settings: bool,
    sound: bool,
    pinned: bool,
    /// The colour of its group; empty for none.
    group: &'static str,
    /// Its page's answer to whether closing it would lose something, and when it was asked.
    keep: Option<bool>,
    asked: Option<Instant>,
    /// How often it was asked for memory back since it went out of sight.
    trimmed: u8,
    /// Whether the page shown was given the colourblind filter.
    tinted: std::cell::Cell<bool>,
    ads: Rc<RefCell<win::AdScript>>,
    /// Seconds until what loading the page left behind is thrown away; 0 for never.
    tidy: u8,
}

struct App {
    /// The colourblind setting, where every view's handler reads it.
    tint: Rc<std::cell::Cell<bool>>,
    // Views go before the window they are in.
    tabs: Vec<Tab>,
    /// Views of closed tabs whose downloads still run, hidden and on an empty page.
    kept: Vec<(usize, WebView)>,
    downloads: downloads::List<webview::Handle>,
    ui: WebView,
    /// The state the page was last given.
    sent: RefCell<String>,
    /// Which icons it was last given.
    icons_sent: RefCell<String>,
    /// The language whose words it was last given.
    words_sent: RefCell<String>,
    window: Window,
    context: WebContext,
    proxy: EventLoopProxy<Told>,
    rules: Rc<RefCell<Rules>>,
    /// Asks for another blocker engine; `lists_on` is what the last one asked for has in it.
    lists: std::sync::mpsc::Sender<Option<blocker::On>>,
    lists_on: std::cell::Cell<blocker::On>,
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
    /// A popup of the browser's page, cut out of the web pages lying over it.
    hole: Option<[f64; 5]>,
    /// The part of the settings being looked at.
    section: String,
    /// Asks the search engine for suggestions: the engine and what is typed.
    searcher: std::sync::mpsc::Sender<(String, String)>,
    /// The tab shown beside the current one.
    split: Option<usize>,
    /// Names of the tab groups, by colour.
    group_names: std::collections::BTreeMap<String, String>,
    /// The newer version that is out, if one is.
    release: Option<update::Release>,
    /// How fetching it stands: "", "getting", "failed" or "wait" (for downloads).
    getting: &'static str,
    /// Its setup file, once checked: run when the window closes.
    installer: Option<PathBuf>,
    /// When to look for a newer version again.
    next_look: Instant,
    /// Since when the window has been minimized.
    minimized: Option<Instant>,
    /// The event pages are asked with, another one at every start.
    keeper: String,
    /// The sky the title bar was last painted in.
    painted: std::cell::Cell<[u8; 3]>,
    restarts: Restarts,
    /// The password manager.
    passwords: Session,
    /// Held as long as the browser runs, so that only one runs on this data.
    _lock: std::fs::File,
}

fn rect(x: f64, y: f64, width: f64, height: f64) -> Rect {
    Rect {
        position: LogicalPosition::new(x, y).into(),
        size: LogicalSize::new(width.max(0.0), height.max(0.0)).into(),
    }
}

/// The blocker's three switches, as set.
fn switched_on(s: &crate::model::Settings) -> blocker::On {
    blocker::On {
        ads: s.blocker,
        trackers: s.trackers.unwrap_or(s.blocker),
        cookies: s.cookie_popups,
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

/// The languages a website is told are wanted, best first: the chosen one, then English.
fn accept_languages(code: &str) -> String {
    match code.split_once('-') {
        _ if code == "en" => "en-US,en".into(),
        Some((short, _)) => format!("{code},{short},en-US,en"),
        None => format!("{code},en-US,en"),
    }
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
    // Websites are asked for Featherfall's language. Left alone, the engine would name the
    // language of Windows, which says where the person likely is.
    out.push_str("--accept-lang=");
    out.push_str(&accept_languages(&saved.settings.language));
    out.push(' ');
    out.push_str("--js-flags=--optimize-for-size ");
    // Of video and sound already fetched, this much is kept in memory (MB), not Chromium's 150.
    out.push_str("--mse-video-buffer-size-limit-mb=60 --mse-audio-buffer-size-limit-mb=6 ");
    // A sleeping tab that shares its process with the page in front cannot give its memory
    // back, so tabs do not share unless asked to.
    if saved.settings.share_processes {
        out.push_str("--renderer-process-limit=4 ");
    }
    if saved.settings.dark_pages {
        out.push_str("--enable-features=WebContentsForceDark ");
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

    /// Writes what is kept between starts.
    fn save(&mut self) {
        // Forgetting on close keeps no address at all, pinned or not.
        let forget = self.saved.settings.clear_on_close;
        let open = |pinned| {
            self.tabs
                .iter()
                .filter(move |t| t.pinned == pinned && !t.private)
                // Settings that took a page's place do not make it forgotten.
                .map(|t| if t.settings { &t.last } else { &t.url }.as_str())
        };
        let pinned = open(true)
            .filter(|url| !forget && is_web(url))
            .map(String::from)
            .collect();
        // An update closes the browser and opens it again: the pages are then back.
        let updating = self.installer.is_some();
        let tabs = self.saved.settings.tabs_to_keep(open(false), updating);
        self.saved.pinned = pinned;
        self.saved.tabs = tabs;
        let _ = std::fs::create_dir_all(&self.folder);
        if let Ok(text) = serde_json::to_string_pretty(&self.saved)
            && let Err(e) = recover::save(&self.folder.join("saved.json"), &text)
        {
            eprintln!("featherfall: {e}");
        }
    }

    /// Asks a site for its icon, through the proxy the pages use, unless the one kept is
    /// sharp already.
    fn fetch_icon(&self, site: String) {
        if self.icons.sharp(icon_key(&site)) {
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

    /// What websites are told about light and dark: the night, or as Windows has it.
    fn site_theme(&self) -> wry::Theme {
        if self.saved.settings.dark_sites {
            wry::Theme::Dark
        } else {
            wry::Theme::Auto
        }
    }

    fn apply_rules(&self) {
        let s = &self.saved.settings;
        let mut rules = self.rules.borrow_mut();
        let on = switched_on(s);
        rules.block = on.stops();
        rules.hide = on.ads || on.cookies;
        if self.lists_on.replace(on) != on {
            // Another engine, of just what is switched on now.
            let _ = self.lists.send(Some(on));
        }
        rules.refuse_permissions = s.block_permissions;
        rules.do_not_track = s.do_not_track;
        rules.off = self.sites.off(false);
        rules.off_private = self.sites.off(true);
        rules.clean_links = s.clean_links;
        rules.strict_tracking = s.strict_tracking;
        // Views already open follow too.
        for tab in &self.tabs {
            if let Some(view) = &tab.view {
                let on = s.blocker && !self.sites.is_off("youtube.com", tab.private);
                win::youtube_ads(view, on, &tab.ads);
            }
        }
        let theme = self.site_theme();
        for view in self.tabs.iter().filter_map(|t| t.view.as_ref()) {
            // An engine too old for the choice goes by Windows.
            let _ = view.set_theme(theme);
            if let Err(e) = win::set_tracking(view, s.strict_tracking) {
                eprintln!("featherfall: {e}");
            }
        }
        #[cfg(not(windows))]
        {
            drop(rules);
            self.filter_pages();
        }
    }

    /// Puts the compiled lists on each page, or takes them off where its site is left alone.
    #[cfg(not(windows))]
    pub(super) fn filter_pages(&self) {
        for tab in &self.tabs {
            if let Some(view) = &tab.view {
                let on = {
                    let rules = self.rules.borrow();
                    (rules.block || rules.hide) && !rules.is_off(&tab.url, tab.private)
                };
                win::filter(view, &self.rules, on);
            }
        }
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
    let builder = WebViewBuilder::new_with_web_context(context)
        .with_bounds(rect(0.0, 0.0, area.width, area.height))
        .with_additional_browser_args(switches.to_string())
        .with_browser_extensions_enabled(extensions)
        .with_background_color((13, 17, 48, 255))
        .with_html(look::page())
        // The browser's own page goes nowhere else: not even to another `data:` page.
        .with_navigation_handler(move |url| {
            url.starts_with("about:")
                || (url.starts_with("data:") && *first.get_or_init(|| url.clone()) == url)
        })
        .with_new_window_req_handler(|_, _| NewWindowResponse::Deny)
        .with_ipc_handler(move |request| {
            let _ = messages.send_event(Told::Ui(request.into_body()));
        });
    let ui = platform::build(builder, window)?;
    win::no_zoom(&ui);
    win::drag_regions(&ui);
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
    let folder = platform::data_home()
        .ok_or("there is nowhere to keep the data")?
        .join("Featherfall");
    std::fs::create_dir_all(&folder)?;
    // Started by the setup after an update, the old version may still be on its way out.
    let patience = if std::env::args().any(|a| a == "--updated") {
        Duration::from_secs(15)
    } else {
        Duration::ZERO
    };
    let until = Instant::now() + patience;
    let lock = std::fs::File::create(folder.join("lock"))?;
    while lock.try_lock().is_err() {
        if Instant::now() < until {
            std::thread::sleep(Duration::from_millis(250));
            continue;
        }
        // Two would write over each other's settings, or clear data the other is using.
        // Handed to the one that runs, which would otherwise never hear of them.
        if let Err(e) = files::hand_over(&folder, &start_addresses()) {
            eprintln!("featherfall: {e}");
        }
        win::show_other();
        std::process::exit(0);
    }
    let file = folder.join("saved.json");
    // A profile that was used keeps what it had, even where its file does not say.
    let used = recover::saved(&file) || folder.join("web").exists();
    let mut saved = Saved::at_start(recover::load(&file), used);
    if !used {
        // Written down at once, so that a first run that ends badly stays a fresh one.
        if let Ok(text) = serde_json::to_string_pretty(&saved)
            && let Err(e) = recover::save(&file, &text)
        {
            eprintln!("featherfall: {e}");
        }
    }
    saved.settings.upgrade();
    if saved.settings.clear_on_close {
        // Also here, in case the last run ended without closing properly.
        let _ = std::fs::remove_dir_all(folder.join("web"));
    }

    // Resource 1 is the icon build.rs puts into the program.
    #[cfg(windows)]
    let icon = tao::window::Icon::from_resource(1, None).ok();
    #[cfg(not(windows))]
    let icon: Option<tao::window::Icon> = None;
    // A screen too small for the window gets it maximized, or its bottom bar is cut off.
    let small = events.primary_monitor().is_some_and(|m| {
        let screen = m.size().to_logical::<f64>(m.scale_factor());
        screen.width < 1320.0 || screen.height < 940.0
    });
    let window = WindowBuilder::new()
        .with_maximized(small)
        .with_title("Featherfall")
        // No title bar of Windows: the tabs' row moves the window and has the three buttons.
        // The shadow keeps the sides and the bottom as borders to resize by.
        .with_decorations(platform::NATIVE_FRAME)
        .with_undecorated_shadow(true)
        .with_inner_size(LogicalSize::new(1280.0, 860.0))
        .with_min_inner_size(LogicalSize::new(760.0, 520.0))
        .with_window_icon(icon.clone())
        .with_taskbar_icon(icon)
        .build(events)?;
    platform::prepare(&window);
    // At once, so that no white strip shows while the engine starts.
    let s = &saved.settings;
    let sky = look::sky(&s.theme, s.chosen_sky(), false, s.og_themes);
    win::title_bar(&window, sky);
    // Again at each start: an update writes the shortcuts anew.
    if s.app_icon != "now" {
        win::app_icon(&window, crate::model::icon_resource(&s.app_icon));
    }
    let proxy = events.create_proxy();
    let mut context = WebContext::new(Some(folder.join("web")));
    let switches = switches(&saved);
    let extensions = saved.settings.extensions;
    let ui = loop {
        match ui_view(&mut context, &window, &switches, extensions, &proxy) {
            Ok(ui) => break ui,
            // The old version's engine refuses one with other settings until it has gone.
            Err(_) if Instant::now() < until => std::thread::sleep(Duration::from_millis(500)),
            Err(e) => return Err(e.into()),
        }
    };
    // A setup file left from an update. One that still runs stays until the next start.
    let _ = std::fs::remove_dir_all(folder.join("update"));

    let started_proxy = proxy_of(&saved);
    let answers = proxy.clone();
    let searcher = suggest::start(started_proxy.clone(), move |typed, list| {
        let _ = answers.send_event(Told::Searches(typed, list));
    });
    let engines = proxy.clone();
    let on = switched_on(&saved.settings);
    #[cfg(not(windows))]
    let listed = folder.join("lists");
    let lists = blocker::start(
        folder.join("lists"),
        started_proxy.clone(),
        on,
        move |engine, _on| {
            let _ = engines.send_event(Told::Lists(Box::new(engine)));
            // Turning the lists over takes a moment, so it is done here, off the window's thread.
            #[cfg(not(windows))]
            let _ = engines.send_event(Told::Rules(blocker::content_rules(&listed, _on)));
        },
    );

    let mut app = App {
        tabs: Vec::new(),
        kept: Vec::new(),
        downloads: Default::default(),
        ui,
        sent: RefCell::default(),
        icons_sent: RefCell::default(),
        words_sent: RefCell::default(),
        window,
        context,
        proxy,
        rules: Rc::default(),
        lists,
        lists_on: std::cell::Cell::new(on),
        saved,
        passwords: Session::new(&folder),
        folder,
        switches,
        started_proxy,
        extensions,
        tint: Rc::default(),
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
        hole: None,
        section: "look".into(),
        searcher,
        split: None,
        group_names: Default::default(),
        release: None,
        getting: "",
        installer: None,
        next_look: Instant::now(),
        minimized: None,
        keeper: format!("ff{:x}", RandomState::new().hash_one(std::process::id())),
        painted: std::cell::Cell::new(sky),
        restarts: Restarts::default(),
        _lock: lock,
    };
    app.library = Library::load(app.folder.join("library.json"));
    if app.saved.settings.clear_on_close {
        app.library.clear_history();
        app.library.flush();
    }
    app.icons = Icons::load(&app.folder);
    app.sites = Sites::load(app.folder.join("sites.json"));
    if app.saved.settings.clear_on_close {
        // What tells where someone has been, if the last run did not get to wipe it.
        app.icons.clear();
        app.sites.forget();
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
        match panel.as_str() {
            "settings" => app.command("settings", "")?,
            _ => app.command("panel", &panel)?,
        };
    }
    Ok(app)
}

/// The language to say something in before the browser has started.
fn saved_language() -> String {
    platform::data_home()
        .and_then(|local| recover::load::<Saved>(&local.join("Featherfall/saved.json")))
        .map_or_else(|| "en".into(), |saved| saved.settings.language)
}

pub fn run() {
    // Without the runtime there is no page to say so on.
    if wry::webview_version().map_or(true, |v| v.is_empty()) {
        if win::ask(&recover::start_message(&saved_language(), true, "")) {
            let _ = std::process::Command::new("explorer")
                .arg(recover::RUNTIME_PAGE)
                .spawn();
        }
        std::process::exit(1);
    }
    let events: EventLoop<Told> = EventLoopBuilder::with_user_event().build();
    // Without a menu of its own a macOS program has no copy and paste keys.
    #[cfg(target_os = "macos")]
    let _menu = mac_menu(events.create_proxy());
    let mut app = match start(&events) {
        Ok(app) => app,
        Err(e) => {
            // There is no console to print to.
            win::tell(&recover::start_message(
                &saved_language(),
                false,
                &e.to_string(),
            ));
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
                WindowEvent::Moved(_) => {
                    app.moved();
                    Ok(false)
                }
                WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
                    app.resized().map(|()| false)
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
            app.close_passwords();
            app.save();
            if app.saved.settings.clear_on_close {
                app.library.clear_history();
                app.icons.clear();
                app.sites.forget();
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
            if let Some(setup) = app.installer.take() {
                updates::run_setup(&setup, &app.saved.settings.language);
            }
            ControlFlow::Exit
        } else {
            ControlFlow::WaitUntil(closing.unwrap_or(wait))
        };
    });
}

/// The menu at the top of the screen. Its keys work wherever the keyboard is, also while a
/// website has it, which the page's own keys do not.
#[cfg(target_os = "macos")]
fn mac_menu(proxy: EventLoopProxy<Told>) -> muda::Menu {
    use muda::accelerator::{Accelerator, Code, Modifiers};
    use muda::{Menu, MenuEvent, MenuItem, PredefinedMenuItem as Item, Submenu};
    const COMMANDS: [(&str, &str, bool, Code); 15] = [
        ("new", "New Tab", false, Code::KeyT),
        ("private", "New Private Tab", true, Code::KeyP),
        ("reopen", "Reopen Closed Tab", true, Code::KeyT),
        ("close", "Close Tab", false, Code::KeyW),
        ("address", "Address", false, Code::KeyL),
        ("reload", "Reload", false, Code::KeyR),
        ("find", "Find on Page", false, Code::KeyF),
        ("zoom_in", "Zoom In", false, Code::Equal),
        ("zoom_out", "Zoom Out", false, Code::Minus),
        ("zoom_reset", "Actual Size", false, Code::Digit0),
        ("bookmark", "Bookmark Page", false, Code::KeyD),
        ("history", "History", false, Code::KeyY),
        ("screenshot", "Screenshot", true, Code::KeyS),
        ("mute", "Mute Tab", false, Code::KeyM),
        ("settings", "Settings", false, Code::Comma),
    ];
    let menu = Menu::new();
    let app = Submenu::new("Featherfall", true);
    let _ = app.append_items(&[&Item::hide(None), &Item::quit(None)]);
    let edit = Submenu::new("Edit", true);
    let _ = edit.append_items(&[
        &Item::undo(None),
        &Item::redo(None),
        &Item::cut(None),
        &Item::copy(None),
        &Item::paste(None),
        &Item::select_all(None),
    ]);
    let tabs = Submenu::new("Browse", true);
    for (command, name, shift, code) in COMMANDS {
        let mut held = Modifiers::SUPER;
        if shift {
            held |= Modifiers::SHIFT;
        }
        let keys = Accelerator::new(Some(held), code);
        let _ = tabs.append(&MenuItem::with_id(command, name, true, Some(keys)));
    }
    let _ = menu.append_items(&[&app, &edit, &tabs]);
    MenuEvent::set_event_handler(Some(move |event: MenuEvent| {
        if let Some((command, ..)) = COMMANDS.iter().find(|c| event.id == c.0) {
            let _ = proxy.send_event(Told::Key(command));
        }
    }));
    menu.init_for_nsapp();
    menu
}

#[cfg(test)]
mod tests {
    use super::accept_languages;

    #[test]
    fn websites_are_told_the_browsers_language_and_english_after_it() {
        assert_eq!(accept_languages("en"), "en-US,en");
        assert_eq!(accept_languages("hu"), "hu,en-US,en");
        assert_eq!(accept_languages("pt-BR"), "pt-BR,pt,en-US,en");
    }
}
