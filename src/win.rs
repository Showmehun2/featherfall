//! What needs WebView2 itself: stopping requests, refusing permissions, hiding, sleeping,
//! and counting memory.

use std::cell::Cell;
use std::cell::RefCell;
use std::collections::HashSet;
use std::collections::VecDeque;
use std::os::windows::ffi::OsStrExt;
use std::rc::Rc;
use tao::platform::windows::IconExtWindows;
use tao::window::Icon;
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree, IPersistFile, STGM_READWRITE,
};
use windows::Win32::UI::Shell::{
    FOLDERID_Desktop, FOLDERID_Programs, IShellLinkW, KF_FLAG_DEFAULT, SHCNE_ASSOCCHANGED,
    SHCNF_IDLIST, SHChangeNotify, SHGetKnownFolderPath, ShellLink,
};
use windows_core::PCWSTR;

use adblock::Engine;
use tao::event_loop::EventLoopProxy;
use tao::platform::windows::WindowExtWindows;
use tao::window::Window;
use webview2_com::Microsoft::Web::WebView2::Win32::*;
use webview2_com::{
    AcceleratorKeyPressedEventHandler, AddScriptToExecuteOnDocumentCreatedCompletedHandler,
    CallDevToolsProtocolMethodCompletedHandler, ClearBrowsingDataCompletedHandler,
    ContainsFullScreenElementChangedEventHandler, ContentLoadingEventHandler,
    DOMContentLoadedEventHandler, ExecuteScriptCompletedHandler, FaviconChangedEventHandler,
    FocusChangedEventHandler, GetFaviconCompletedHandler, HistoryChangedEventHandler,
    NavigationStartingEventHandler, NewWindowRequestedEventHandler,
    PermissionRequestedEventHandler, ProcessFailedEventHandler, SourceChangedEventHandler,
    TrySuspendCompletedHandler, WebResourceRequestedEventHandler, WindowCloseRequestedEventHandler,
    take_pwstr,
};
use windows::Win32::Foundation::{CloseHandle, HWND};
use windows::Win32::Graphics::Dwm::{
    DWMWA_BORDER_COLOR, DWMWA_CAPTION_COLOR, DWMWA_TEXT_COLOR, DWMWA_USE_IMMERSIVE_DARK_MODE,
    DWMWINDOWATTRIBUTE, DwmSetWindowAttribute,
};
use windows::Win32::Graphics::Gdi::{
    CombineRgn, CreateRectRgn, CreateRoundRectRgn, DeleteObject, RGN_DIFF, SetWindowRgn,
};
use windows::Win32::System::Com::IStream;
use windows::Win32::System::ProcessStatus::{
    GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX,
    PROCESS_MEMORY_COUNTERS_EX2,
};
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_CONTROL, VK_MENU, VK_SHIFT};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowW, IDYES, MB_ICONERROR, MB_ICONWARNING, MB_OK, MB_YESNO, MESSAGEBOX_RESULT,
    MESSAGEBOX_STYLE, MessageBoxW, SW_RESTORE, SetForegroundWindow, ShowWindow,
};
use windows_core::{HSTRING, Interface, PWSTR, w};
use wry::{WebView, WebViewExtWindows};

use crate::app::Told;
use crate::blocker;
use crate::downloads;
use crate::extras;
use crate::icons;
use crate::look;
use crate::model;
use crate::recover::Failed;

/// A popup of the browser's page shows through a hole cut into the page above it.
pub const CUTS: bool = true;

/// What every page view goes by. Changed by the settings while pages are open.
#[derive(Default)]
pub struct Rules {
    pub engine: Option<Engine>,
    pub block: bool,
    /// Whether what the lists name is hidden on pages: ads or cookie pop-ups.
    pub hide: bool,
    pub refuse_permissions: bool,
    pub strict_tracking: bool,
    pub do_not_track: bool,
    /// Sites where the blocker was turned off.
    pub off: HashSet<String>,
    /// The same for private tabs, which may choose otherwise.
    pub off_private: HashSet<String>,
    /// Downloads begun and not yet taken into the list, with their tab.
    pub started: RefCell<Vec<(usize, downloads::webview::Handle)>>,
    pub clean_links: bool,
    /// Windows that pages ask for, until the window's loop has seen them.
    pub popups: VecDeque<Popup>,
}

/// A page waiting for the window it asked for. Refused unless accepted.
pub struct Popup {
    pub opener: usize,
    pub url: String,
    pub clicked: bool,
    args: ICoreWebView2NewWindowRequestedEventArgs,
    deferral: ICoreWebView2Deferral,
}

impl Popup {
    /// Gives the page `view`, which must not have gone anywhere yet.
    pub fn accept(&self, view: &WebView) {
        if let Err(e) = unsafe { self.args.SetNewWindow(&view.webview()) } {
            eprintln!("featherfall: {e}");
        }
    }
}

impl Drop for Popup {
    fn drop(&mut self) {
        // The page waits for this either way; wry has already marked the request handled.
        let _ = unsafe { self.deferral.Complete() };
    }
}

impl Rules {
    /// Whether the blocker is off for the site of this page.
    pub fn is_off(&self, page: &str, private: bool) -> bool {
        let off = if private {
            &self.off_private
        } else {
            &self.off
        };
        off.contains(crate::app::icon_key(page))
    }
}

/// Reads a string WebView2 hands out.
fn text(read: impl FnOnce(*mut PWSTR) -> windows_core::Result<()>) -> String {
    let mut out = PWSTR::null();
    match read(&mut out) {
        Ok(()) => take_pwstr(out),
        Err(_) => String::new(),
    }
}

fn kind(context: COREWEBVIEW2_WEB_RESOURCE_CONTEXT) -> &'static str {
    match context {
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT => "subdocument",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_STYLESHEET => "stylesheet",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_IMAGE => "image",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_MEDIA => "media",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FONT => "font",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_SCRIPT => "script",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_XML_HTTP_REQUEST
        | COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FETCH => "xmlhttprequest",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_WEBSOCKET => "websocket",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_PING => "ping",
        _ => "other",
    }
}

/// Puts the browser's rules on a page view, before it loads anything.
pub fn guard(
    view: &WebView,
    id: usize,
    private: bool,
    rules: Rc<RefCell<Rules>>,
    proxy: EventLoopProxy<Told>,
) -> windows_core::Result<()> {
    let web = view.webview();
    let environment = view.environment();
    let mut token = 0;
    let (r, p) = (rules.clone(), proxy.clone());
    downloads::webview::watch(&web, move |download| {
        r.borrow().started.borrow_mut().push((id, download));
        let _ = p.send_event(Told::Download);
    })?;
    unsafe {
        // Frames from other sites and workers too, where WebView2 is new enough to say.
        match web.cast::<ICoreWebView2_22>() {
            Ok(web) => web.AddWebResourceRequestedFilterWithRequestSourceKinds(
                w!("*"),
                COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
                COREWEBVIEW2_WEB_RESOURCE_REQUEST_SOURCE_KINDS_ALL,
            )?,
            Err(_) => {
                web.AddWebResourceRequestedFilter(w!("*"), COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL)?
            }
        }

        // Where the page itself is going, so that this is not mistaken for something it
        // pulls in.
        let going = Rc::new(RefCell::new(String::new()));
        let (r, p, g) = (rules.clone(), proxy.clone(), going.clone());
        let mut cleaned = String::new();
        web.add_NavigationStarting(
            &NavigationStartingEventHandler::create(Box::new(move |_, args| {
                let Some(args) = args else {
                    return Ok(());
                };
                let url = text(|s| args.Uri(s));
                let mut redirected = Default::default();
                args.IsRedirected(&mut redirected)?;
                // A form that is sent says what kind of content it sends.
                let mut has_body = Default::default();
                args.RequestHeaders()?
                    .Contains(w!("Content-Type"), &mut has_body)?;
                if r.borrow().clean_links
                    && let Some(clean) =
                        model::to_clean(&url, redirected.as_bool(), has_body.as_bool(), &cleaned)
                {
                    args.SetCancel(true)?;
                    cleaned.clone_from(&clean);
                    let _ = p.send_event(Told::Clean(id, clean));
                } else {
                    *g.borrow_mut() = url;
                }
                Ok(())
            })),
            &mut token,
        )?;

        let (r, p) = (rules.clone(), proxy.clone());
        web.add_WebResourceRequested(
            &WebResourceRequestedEventHandler::create(Box::new(move |sender, args| {
                let (Some(sender), Some(args)) = (sender, args) else {
                    return Ok(());
                };
                let request = args.Request()?;
                let url = text(|s| request.Uri(s));
                let page = text(|s| sender.Source(s));
                let mut context = COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL;
                args.ResourceContext(&mut context)?;
                let rules = r.borrow();
                // The page someone asked for is never stopped, only what it pulls in.
                let same = |other: &str| url.split('#').next() == other.split('#').next();
                let own = same(&page)
                    || (context == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT
                        && same(&going.borrow()));
                if rules.block
                    && !own
                    && !rules.is_off(&page, private)
                    && rules
                        .engine
                        .as_ref()
                        .is_some_and(|e| blocker::blocks(e, &url, &page, kind(context)))
                {
                    let response =
                        environment.CreateWebResourceResponse(None, 403, w!("Blocked"), w!(""))?;
                    args.SetResponse(&response)?;
                    let _ = p.send_event(Told::Blocked(id));
                } else if rules.do_not_track {
                    let headers = request.Headers()?;
                    headers.SetHeader(w!("DNT"), w!("1"))?;
                    headers.SetHeader(w!("Sec-GPC"), w!("1"))?;
                }
                Ok(())
            })),
            &mut token,
        )?;

        let r = rules.clone();
        web.add_PermissionRequested(
            &PermissionRequestedEventHandler::create(Box::new(move |_, args| {
                if let Some(args) = args
                    && r.borrow().refuse_permissions
                {
                    args.SetState(COREWEBVIEW2_PERMISSION_STATE_DENY)?;
                    // Not written into the profile: turning the setting off asks again.
                    if let Ok(args) = args.cast::<ICoreWebView2PermissionRequestedEventArgs3>() {
                        args.SetSavesInProfile(false)?;
                    }
                }
                Ok(())
            })),
            &mut token,
        )?;

        let r = rules.clone();
        web.cast::<ICoreWebView2_2>()?.add_DOMContentLoaded(
            &DOMContentLoadedEventHandler::create(Box::new(move |sender, _| match sender {
                Some(sender) => hide(&sender, private, &r),
                None => Ok(()),
            })),
            &mut token,
        )?;

        let p = proxy.clone();
        web.add_SourceChanged(
            &SourceChangedEventHandler::create(Box::new(move |sender, _| {
                if let Some(sender) = sender {
                    let _ = p.send_event(Told::Address(id, text(|s| sender.Source(s))));
                }
                Ok(())
            })),
            &mut token,
        )?;
        let p = proxy.clone();
        web.add_HistoryChanged(
            &HistoryChangedEventHandler::create(Box::new(move |_, _| {
                let _ = p.send_event(Told::Changed);
                Ok(())
            })),
            &mut token,
        )?;
        let p = proxy.clone();
        web.add_ContainsFullScreenElementChanged(
            &ContainsFullScreenElementChangedEventHandler::create(Box::new(move |sender, _| {
                if let Some(sender) = sender {
                    let mut full = Default::default();
                    sender.ContainsFullScreenElement(&mut full)?;
                    let _ = p.send_event(Told::FullScreen(id, full.as_bool()));
                }
                Ok(())
            })),
            &mut token,
        )?;

        let (r, p) = (rules.clone(), proxy.clone());
        web.add_NewWindowRequested(
            &NewWindowRequestedEventHandler::create(Box::new(move |_, args| {
                let Some(args) = args else {
                    return Ok(());
                };
                let mut clicked = Default::default();
                args.IsUserInitiated(&mut clicked)?;
                // The window cannot be made from inside this call: it waits for the loop.
                r.borrow_mut().popups.push_back(Popup {
                    opener: id,
                    url: text(|s| args.Uri(s)),
                    clicked: clicked.as_bool(),
                    deferral: args.GetDeferral()?,
                    args,
                });
                let _ = p.send_event(Told::Popup);
                Ok(())
            })),
            &mut token,
        )?;
        let p = proxy.clone();
        web.add_WindowCloseRequested(
            &WindowCloseRequestedEventHandler::create(Box::new(move |_, _| {
                let _ = p.send_event(Told::Close(id));
                Ok(())
            })),
            &mut token,
        )?;

        // Older WebView2 versions have no icons to give: the planet keeps its letter.
        if let Ok(web) = web.cast::<ICoreWebView2_15>() {
            let p = proxy.clone();
            web.add_FaviconChanged(
                &FaviconChangedEventHandler::create(Box::new(move |sender, _| {
                    match sender.map(|s| s.cast::<ICoreWebView2_15>()) {
                        Some(Ok(web)) => favicon(&web, id, p.clone()),
                        _ => Ok(()),
                    }
                })),
                &mut token,
            )?;
        }
    }
    set_tracking(view, rules.borrow().strict_tracking)?;
    shortcuts(view, proxy)
}

/// Sets how hard the engine itself blocks trackers. It holds for the view's whole profile.
/// Older WebView2 versions cannot be told.
pub fn set_tracking(view: &WebView, strict: bool) -> windows_core::Result<()> {
    let level = if strict {
        COREWEBVIEW2_TRACKING_PREVENTION_LEVEL_STRICT
    } else {
        COREWEBVIEW2_TRACKING_PREVENTION_LEVEL_NONE
    };
    unsafe {
        if let Ok(profile) = view
            .webview()
            .cast::<ICoreWebView2_13>()
            .and_then(|w| w.Profile())
            .and_then(|p| p.cast::<ICoreWebView2Profile3>())
        {
            profile.SetPreferredTrackingPreventionLevel(level)?;
        }
    }
    Ok(())
}

/// Hides what the lists name for this page: first the rules for the site, then the rules
/// for any site, for the class names and ids the page really has.
fn hide(
    web: &ICoreWebView2,
    private: bool,
    rules: &Rc<RefCell<Rules>>,
) -> windows_core::Result<()> {
    let page = text(|s| unsafe { web.Source(s) });
    {
        let held = rules.borrow();
        if held.is_off(&page, private) {
            return Ok(());
        }
        let (true, Some(engine)) = (held.hide, &held.engine) else {
            return Ok(());
        };
        if let Some(script) = blocker::hiding_script(engine, &page) {
            unsafe { web.ExecuteScript(&HSTRING::from(script), None)? };
        }
    }
    let (rules, again) = (rules.clone(), web.clone());
    unsafe {
        web.ExecuteScript(
            &HSTRING::from(blocker::COLLECT_NAMES),
            &ExecuteScriptCompletedHandler::create(Box::new(move |_, result| {
                // The script's text answer arrives written as a JSON string.
                let Ok(names) = serde_json::from_str::<String>(&result) else {
                    return Ok(());
                };
                let held = rules.borrow();
                if let Some(engine) = &held.engine
                    && let Some(script) = blocker::generic_hiding_script(engine, &page, &names)
                {
                    again.ExecuteScript(&HSTRING::from(script), None)?;
                }
                Ok(())
            })),
        )
    }
}

/// Takes the icon the page view already loaded.
fn favicon(
    web: &ICoreWebView2_15,
    id: usize,
    proxy: EventLoopProxy<Told>,
) -> windows_core::Result<()> {
    unsafe {
        web.GetFavicon(
            COREWEBVIEW2_FAVICON_IMAGE_FORMAT_PNG,
            &GetFaviconCompletedHandler::create(Box::new(move |_, stream| {
                if let Some(data) = stream.and_then(|s| icons::data_url(&read(&s))) {
                    let _ = proxy.send_event(Told::PageIcon(id, data));
                }
                Ok(())
            })),
        )
    }
}

/// A stream's bytes, up to a size no icon needs.
fn read(stream: &IStream) -> Vec<u8> {
    let mut out = Vec::new();
    let mut part = [0u8; 4096];
    while out.len() < 100_000 {
        let mut got = 0;
        let done = unsafe {
            stream.Read(
                part.as_mut_ptr().cast(),
                part.len() as u32,
                Some(&raw mut got),
            )
        };
        if done.is_err() || got == 0 {
            break;
        }
        out.extend_from_slice(&part[..(got as usize).min(part.len())]);
    }
    out
}

/// The browser's keys, which the page would otherwise keep to itself.
pub fn shortcuts(view: &WebView, proxy: EventLoopProxy<Told>) -> windows_core::Result<()> {
    let mut token = 0;
    unsafe {
        view.controller().add_AcceleratorKeyPressed(
            &AcceleratorKeyPressedEventHandler::create(Box::new(move |_, args| {
                let Some(args) = args else {
                    return Ok(());
                };
                let mut event = COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN;
                args.KeyEventKind(&mut event)?;
                let mut key = 0;
                args.VirtualKey(&mut key)?;
                if event != COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN {
                    return Ok(());
                }
                let down = |key: u16| GetKeyState(i32::from(key)) < 0;
                let (ctrl, shift, alt) = (down(VK_CONTROL.0), down(VK_SHIFT.0), down(VK_MENU.0));
                let Some(command) = extras::key(key, ctrl, shift, alt) else {
                    return Ok(());
                };
                args.SetHandled(true)?;
                let _ = proxy.send_event(Told::Key(command));
                Ok(())
            })),
            &mut token,
        )
    }
}

/// Tells the window which kind of view has the keyboard.
pub fn focus_told(
    view: &WebView,
    ui: bool,
    proxy: EventLoopProxy<Told>,
) -> windows_core::Result<()> {
    let mut token = 0;
    unsafe {
        view.controller().add_GotFocus(
            &FocusChangedEventHandler::create(Box::new(move |_, _| {
                let _ = proxy.send_event(Told::Focused(ui));
                Ok(())
            })),
            &mut token,
        )
    }
}

pub fn can_go_back(view: &WebView) -> bool {
    let mut can = Default::default();
    unsafe { view.webview().CanGoBack(&mut can) }.is_ok() && can.as_bool()
}

pub fn can_go_forward(view: &WebView) -> bool {
    let mut can = Default::default();
    unsafe { view.webview().CanGoForward(&mut can) }.is_ok() && can.as_bool()
}

pub fn go_back(view: &WebView) {
    // Nothing to do if there is no earlier page.
    let _ = unsafe { view.webview().GoBack() };
}

pub fn go_forward(view: &WebView) {
    let _ = unsafe { view.webview().GoForward() };
}

/// Has the page's script memory swept now; left alone, the engine puts that off for long.
pub fn collect_garbage(view: &WebView) {
    let done = CallDevToolsProtocolMethodCompletedHandler::create(Box::new(|_, _| Ok(())));
    // It is only memory: nothing to do where it cannot be asked for.
    let _ = unsafe {
        view.webview().CallDevToolsProtocolMethod(
            w!("HeapProfiler.collectGarbage"),
            w!("{}"),
            &done,
        )
    };
}

/// Whether the page is making sound.
pub fn playing(view: &WebView) -> bool {
    let mut playing = Default::default();
    let asked = view
        .webview()
        .cast::<ICoreWebView2_8>()
        .and_then(|w| unsafe { w.IsDocumentPlayingAudio(&mut playing) });
    asked.is_ok() && playing.as_bool()
}

/// Whether the page is already asleep.
pub fn suspended(view: &WebView) -> bool {
    let mut asleep = Default::default();
    let asked = view
        .webview()
        .cast::<ICoreWebView2_3>()
        .and_then(|w| unsafe { w.IsSuspended(&mut asleep) });
    asked.is_ok() && asleep.as_bool()
}

/// How full the computer's memory is, in percent; 0 if Windows will not say.
pub fn memory_load() -> u32 {
    let mut status = MEMORYSTATUSEX {
        dwLength: size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    match unsafe { GlobalMemoryStatusEx(&mut status) } {
        Ok(()) => status.dwMemoryLoad,
        Err(_) => 0,
    }
}

/// Paints the window's title bar in the sky's colour, so that no strip of another colour
/// lies over the night. Windows 10 knows only dark and light, and keeps its own dark.
pub fn title_bar(window: &Window, sky: [u8; 3]) {
    let window = HWND(window.hwnd() as *mut std::ffi::c_void);
    let set = |attribute: DWMWINDOWATTRIBUTE, value: u32| {
        // An older Windows does not know all of these.
        let _ = unsafe { DwmSetWindowAttribute(window, attribute, (&raw const value).cast(), 4) };
    };
    // Only a sky of one's own can be light; its writing and buttons are then dark.
    let light = look::light(sky);
    set(DWMWA_USE_IMMERSIVE_DARK_MODE, u32::from(!light));
    set(DWMWA_CAPTION_COLOR, look::colorref(sky));
    set(DWMWA_BORDER_COLOR, look::colorref(sky));
    let writing = if light {
        [0x17, 0x1c, 0x45]
    } else {
        [0xee, 0xf1, 0xff]
    };
    set(DWMWA_TEXT_COLOR, look::colorref(writing));
}

/// Cuts a hole into a page view's window, so that what the browser's page draws under it is
/// seen and can be clicked. The hole is left, top, right, bottom and radius in real pixels;
/// `None` makes the page whole again.
pub fn cut(view: &WebView, size: (i32, i32), hole: Option<[i32; 5]>) {
    let mut window = HWND::default();
    if unsafe { view.controller().ParentWindow(&mut window) }.is_err() {
        return;
    }
    let shape = hole.map(|[left, top, right, bottom, radius]| unsafe {
        let whole = CreateRectRgn(0, 0, size.0, size.1);
        let popup = CreateRoundRectRgn(left, top, right + 1, bottom + 1, 2 * radius, 2 * radius);
        CombineRgn(Some(whole), Some(whole), Some(popup), RGN_DIFF);
        let _ = DeleteObject(popup.into());
        whole
    });
    // The window owns the shape from here on, unless it would not take it.
    if unsafe { SetWindowRgn(window, shape, true) } == 0
        && let Some(shape) = shape
    {
        let _ = unsafe { DeleteObject(shape.into()) };
    }
}

/// Has a hidden page that keeps running give memory back. Saying "low" once as it is hidden
/// does little while it still loads, so this says it anew.
pub fn trim(view: &WebView) {
    let _ = view.set_memory_usage_level(wry::MemoryUsageLevel::Normal);
    let _ = view.set_memory_usage_level(wry::MemoryUsageLevel::Low);
}

/// Stops a hidden page's scripts and lets Windows take its memory back. A page that plays
/// sound is left alone; returns false for it.
pub fn sleep(view: &WebView) -> bool {
    if playing(view) {
        return false;
    }
    let web = view.webview();
    unsafe {
        web.cast::<ICoreWebView2_3>()
            .and_then(|w| {
                w.TrySuspend(&TrySuspendCompletedHandler::create(Box::new(|_, _| Ok(()))))
            })
            .is_ok()
    }
}

pub fn wake(view: &WebView) {
    if let Ok(web) = view.webview().cast::<ICoreWebView2_3>() {
        // An awake page stays as it is.
        let _ = unsafe { web.Resume() };
    }
}

/// Brings the browser that is already running to the front.
pub fn show_other() {
    unsafe {
        if let Ok(window) = FindWindowW(None, w!("Featherfall")) {
            let _ = ShowWindow(window, SW_RESTORE);
            let _ = SetForegroundWindow(window);
        }
    }
}

/// The memory, in bytes, of this program and of every WebView2 process working for it.
pub fn memory(view: &WebView) -> u64 {
    let mut total = process_memory(std::process::id());
    unsafe {
        let Ok(environment) = view.environment().cast::<ICoreWebView2Environment8>() else {
            return total;
        };
        let Ok(list) = environment.GetProcessInfos() else {
            return total;
        };
        let mut count = 0;
        if list.Count(&mut count).is_err() {
            return total;
        }
        for i in 0..count {
            let mut pid = 0;
            if let Ok(info) = list.GetValueAtIndex(i)
                && info.ProcessId(&mut pid).is_ok()
            {
                total += process_memory(pid as u32);
            }
        }
    }
    total
}

/// The memory one process has to itself, as Task Manager shows it, or 0 if Windows will
/// not say.
fn process_memory(pid: u32) -> u64 {
    unsafe {
        let Ok(process) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return 0;
        };
        let mut counters = PROCESS_MEMORY_COUNTERS_EX2::default();
        let out = (&raw mut counters).cast::<PROCESS_MEMORY_COUNTERS>();
        let size = size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32;
        let new = GetProcessMemoryInfo(process, out, size).is_ok();
        // Older Windows knows only the shorter form, without the working set of its own.
        let old = !new
            && GetProcessMemoryInfo(process, out, size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32)
                .is_ok();
        let _ = CloseHandle(process);
        if new {
            counters.PrivateWorkingSetSize as u64
        } else if old {
            counters.PrivateUsage as u64
        } else {
            0
        }
    }
}

/// Throws away cookies, cache, history and what sites stored. `done` runs when finished.
pub fn clear(view: &WebView, done: impl FnOnce() + 'static) -> windows_core::Result<()> {
    unsafe {
        view.webview()
            .cast::<ICoreWebView2_13>()?
            .Profile()?
            .cast::<ICoreWebView2Profile2>()?
            .ClearBrowsingDataAll(&ClearBrowsingDataCompletedHandler::create(Box::new(
                move |_| {
                    done();
                    Ok(())
                },
            )))
    }
}

/// The browser's own page does not zoom and shows no link previews.
pub fn no_zoom(view: &WebView) {
    unsafe {
        if let Ok(settings) = view.webview().Settings() {
            let _ = settings.SetIsZoomControlEnabled(false);
            let _ = settings.SetIsStatusBarEnabled(false);
        }
    }
}

/// Tells the window when the process behind a view ends.
pub fn watch(view: &WebView, id: usize, proxy: EventLoopProxy<Told>) -> windows_core::Result<()> {
    let mut token = 0;
    unsafe {
        view.webview().add_ProcessFailed(
            &ProcessFailedEventHandler::create(Box::new(move |_, args| {
                let Some(args) = args else {
                    return Ok(());
                };
                let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND_UNKNOWN_PROCESS_EXITED;
                args.ProcessFailedKind(&mut kind)?;
                // WebView2 gets over the other kinds by itself.
                let what = match kind {
                    COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED => Failed::Engine,
                    COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED => Failed::Page,
                    _ => return Ok(()),
                };
                let _ = proxy.send_event(Told::Failed(id, what));
                Ok(())
            })),
            &mut token,
        )
    }
}

const YOUTUBE_ADS: &str = include_str!("ytads.js");

/// Whether a view is to have the YouTube ad remover, and the engine's name for it once it has.
#[derive(Default)]
pub struct AdScript {
    wanted: bool,
    id: Option<String>,
}

/// Puts the YouTube ad remover into every page the view loads from now on, or takes it out.
pub fn youtube_ads(view: &WebView, on: bool, state: &Rc<RefCell<AdScript>>) {
    if std::mem::replace(&mut state.borrow_mut().wanted, on) == on {
        return;
    }
    let web = view.webview();
    let done = if on {
        let (state, again) = (state.clone(), web.clone());
        let added =
            AddScriptToExecuteOnDocumentCreatedCompletedHandler::create(Box::new(move |_, id| {
                let mut state = state.borrow_mut();
                if state.wanted {
                    state.id = Some(id);
                    Ok(())
                } else {
                    // Switched off before the engine had answered.
                    unsafe { again.RemoveScriptToExecuteOnDocumentCreated(&HSTRING::from(id)) }
                }
            }));
        unsafe { web.AddScriptToExecuteOnDocumentCreated(&HSTRING::from(YOUTUBE_ADS), &added) }
    } else {
        match state.borrow_mut().id.take() {
            Some(id) => unsafe { web.RemoveScriptToExecuteOnDocumentCreated(&HSTRING::from(id)) },
            None => Ok(()),
        }
    };
    if let Err(e) = done {
        eprintln!("featherfall: {e}");
    }
}

const TINT: &str = include_str!("tint.js");

/// Puts the colourblind filter on the page shown, or takes it off.
pub fn tint(view: &WebView, on: bool) {
    let _ = view.evaluate_script(&format!("{TINT}({on})"));
}

/// Gives every page the view loads the colourblind filter for as long as `on` says so.
pub fn tint_new_pages(view: &WebView, on: Rc<Cell<bool>>) -> windows_core::Result<()> {
    let mut token = 0;
    unsafe {
        view.webview().add_ContentLoading(
            &ContentLoadingEventHandler::create(Box::new(move |web, _| {
                if let Some(web) = web.filter(|_| on.get()) {
                    web.ExecuteScript(&HSTRING::from(format!("{TINT}(true)")), None)?;
                }
                Ok(())
            })),
            &mut token,
        )
    }
}

/// Lets the page's styles say where the window can be taken hold of (`app-region`). An older
/// engine does not know this; the page's own handling of the mouse does the moving there.
pub fn drag_regions(view: &WebView) {
    let settings = unsafe { view.webview().Settings() };
    if let Ok(settings) = settings.and_then(|s| s.cast::<ICoreWebView2Settings9>()) {
        let _ = unsafe { settings.SetIsNonClientRegionSupportEnabled(true) };
    }
}

/// The window that holds the view moved.
pub fn moved(view: &WebView) {
    // Only where a dropped list opens depends on it.
    let _ = unsafe { view.controller().NotifyParentWindowPositionChanged() };
}

fn message(text: &str, style: MESSAGEBOX_STYLE) -> MESSAGEBOX_RESULT {
    unsafe { MessageBoxW(None, &HSTRING::from(text), w!("Featherfall"), style) }
}

pub fn tell(text: &str) {
    message(text, MB_OK | MB_ICONERROR);
}

/// A yes or no question.
pub fn ask(text: &str) -> bool {
    message(text, MB_YESNO | MB_ICONWARNING) == IDYES
}

/// Shows one of the icons build.rs packed on the window and the taskbar, and puts it on the
/// shortcuts the installer made.
pub fn app_icon(window: &Window, resource: u16) {
    if let Ok(icon) = Icon::from_resource(resource, None) {
        window.set_window_icon(Some(icon.clone()));
        window.set_taskbar_icon(Some(icon));
    }
    if let Err(e) = shortcut_icons(resource) {
        eprintln!("featherfall: shortcut icons: {e}");
    }
}

/// The desktop and Start menu shortcuts, where they lead to this program.
fn shortcut_icons(resource: u16) -> Result<(), Box<dyn std::error::Error>> {
    let program = std::env::current_exe()?;
    let wide = |text: &std::ffi::OsStr| -> Vec<u16> { text.encode_wide().chain([0]).collect() };
    let mut changed = false;
    for folder in [&FOLDERID_Desktop, &FOLDERID_Programs] {
        let path = unsafe {
            let found = SHGetKnownFolderPath(folder, KF_FLAG_DEFAULT, None)?;
            let path = found.to_string();
            CoTaskMemFree(Some(found.0 as *const _));
            std::path::PathBuf::from(path?).join("Featherfall.lnk")
        };
        if !path.is_file() {
            continue;
        }
        unsafe {
            let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
            let file: IPersistFile = link.cast()?;
            file.Load(PCWSTR(wide(path.as_os_str()).as_ptr()), STGM_READWRITE)?;
            let mut target = [0u16; 1024];
            link.GetPath(&mut target, std::ptr::null_mut(), 0)?;
            let end = target.iter().position(|&c| c == 0).unwrap_or(0);
            let target = String::from_utf16_lossy(&target[..end]);
            // Another copy of the program keeps its own shortcuts as they are.
            if !target.eq_ignore_ascii_case(&program.to_string_lossy()) {
                continue;
            }
            // A negative number asks for the resource of that number.
            link.SetIconLocation(
                PCWSTR(wide(program.as_os_str()).as_ptr()),
                -i32::from(resource),
            )?;
            file.Save(PCWSTR(wide(path.as_os_str()).as_ptr()), true)?;
            changed = true;
        }
    }
    if changed {
        unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) };
    }
    Ok(())
}
