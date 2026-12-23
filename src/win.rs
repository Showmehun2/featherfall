//! What needs WebView2 itself: stopping requests, refusing permissions, hiding, sleeping,
//! and counting memory.

use std::cell::RefCell;
use std::rc::Rc;

use adblock::Engine;
use tao::event_loop::EventLoopProxy;
use webview2_com::Microsoft::Web::WebView2::Win32::*;
use webview2_com::{
    AcceleratorKeyPressedEventHandler, ClearBrowsingDataCompletedHandler,
    ContainsFullScreenElementChangedEventHandler, DOMContentLoadedEventHandler,
    ExecuteScriptCompletedHandler, FaviconChangedEventHandler, GetFaviconCompletedHandler,
    HistoryChangedEventHandler, PermissionRequestedEventHandler, SourceChangedEventHandler,
    TrySuspendCompletedHandler, WebResourceRequestedEventHandler, take_pwstr,
};
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::Com::IStream;
use windows::Win32::System::ProcessStatus::{
    GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX,
    PROCESS_MEMORY_COUNTERS_EX2,
};
use windows::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_CONTROL, VK_SHIFT};
use windows_core::{HSTRING, Interface, PWSTR, w};
use wry::{WebView, WebViewExtWindows};

use crate::app::Told;
use crate::blocker;
use crate::icons;

/// What every page view goes by. Changed by the settings while pages are open.
#[derive(Default)]
pub struct Rules {
    pub engine: Option<Engine>,
    pub block: bool,
    pub cookie_popups: bool,
    pub refuse_permissions: bool,
    pub do_not_track: bool,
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
    rules: Rc<RefCell<Rules>>,
    proxy: EventLoopProxy<Told>,
) -> windows_core::Result<()> {
    let web = view.webview();
    let environment = view.environment();
    let mut token = 0;
    unsafe {
        // The older filter misses what frames of other sites and service workers ask for.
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
                let own = url.split('#').next() == page.split('#').next();
                if rules.block
                    && !own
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
                }
                Ok(())
            })),
            &mut token,
        )?;

        let r = rules.clone();
        web.cast::<ICoreWebView2_2>()?.add_DOMContentLoaded(
            &DOMContentLoadedEventHandler::create(Box::new(move |sender, _| match sender {
                Some(sender) => hide(&sender, &r),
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
                    let _ = p.send_event(Told::FullScreen(full.as_bool()));
                }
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

        if let Ok(profile) = web
            .cast::<ICoreWebView2_13>()
            .and_then(|w| w.Profile())
            .and_then(|p| p.cast::<ICoreWebView2Profile3>())
        {
            profile.SetPreferredTrackingPreventionLevel(
                COREWEBVIEW2_TRACKING_PREVENTION_LEVEL_STRICT,
            )?;
        }
    }
    shortcuts(view, proxy)
}

/// Hides what the lists name for this page: first the rules for the site, then the rules
/// for any site, for the class names and ids the page really has.
fn hide(web: &ICoreWebView2, rules: &Rc<RefCell<Rules>>) -> windows_core::Result<()> {
    let page = text(|s| unsafe { web.Source(s) });
    {
        let held = rules.borrow();
        let (true, Some(engine)) = (held.cookie_popups, &held.engine) else {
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
                if event != COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN
                    || GetKeyState(i32::from(VK_CONTROL.0)) >= 0
                {
                    return Ok(());
                }
                let shift = GetKeyState(i32::from(VK_SHIFT.0)) < 0;
                let command = match (key as u8, shift) {
                    (b'T', false) => "new",
                    (b'W', false) => "close",
                    (b'L', false) => "address",
                    (b'P', true) => "private",
                    _ => return Ok(()),
                };
                args.SetHandled(true)?;
                let _ = proxy.send_event(Told::Key(command));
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

pub fn go_back(view: &WebView) {
    // Nothing to do if there is no earlier page.
    let _ = unsafe { view.webview().GoBack() };
}

pub fn go_forward(view: &WebView) {
    let _ = unsafe { view.webview().GoForward() };
}

/// Stops a hidden page's scripts and lets Windows take its memory back. A page that plays
/// sound is left alone; returns false for it.
pub fn sleep(view: &WebView) -> bool {
    let web = view.webview();
    unsafe {
        let mut playing = Default::default();
        if let Ok(audio) = web.cast::<ICoreWebView2_8>()
            && audio.IsDocumentPlayingAudio(&mut playing).is_ok()
            && playing.as_bool()
        {
            return false;
        }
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

/// The private memory of one process that is really in RAM (what Task Manager shows), or 0
/// if Windows will not say.
fn process_memory(pid: u32) -> u64 {
    unsafe {
        let Ok(process) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return 0;
        };
        let mut new = PROCESS_MEMORY_COUNTERS_EX2::default();
        let mut bytes = 0;
        if GetProcessMemoryInfo(
            process,
            (&raw mut new).cast::<PROCESS_MEMORY_COUNTERS>(),
            size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32,
        )
        .is_ok()
        {
            bytes = new.PrivateWorkingSetSize;
        } else {
            // Older Windows 10: count what is set aside, which reads higher.
            let mut old = PROCESS_MEMORY_COUNTERS_EX::default();
            if GetProcessMemoryInfo(
                process,
                (&raw mut old).cast::<PROCESS_MEMORY_COUNTERS>(),
                size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32,
            )
            .is_ok()
            {
                bytes = old.PrivateUsage;
            }
        }
        let _ = CloseHandle(process);
        bytes as u64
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
