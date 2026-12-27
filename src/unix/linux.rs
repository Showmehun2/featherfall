//! The parts that reach into WebKitGTK.

use std::cell::RefCell;
use std::ffi::{CString, c_void};
use std::rc::Rc;

use gtk::glib;
use gtk::glib::translate::ToGlibPtr;
use gtk::prelude::*;
use tao::event_loop::EventLoopProxy;
use webkit2gtk::{
    CookieAcceptPolicy, CookieManagerExt, PermissionRequestExt, SnapshotOptions, SnapshotRegion,
    WebContextExt, WebViewExt, WebsiteDataManagerExt,
};
use webkit2gtk_sys as sys;
use wry::{WebView, WebViewExtUnix};

use super::Rules;
use crate::app::Told;
use crate::blocker;
use crate::extras;

pub fn guard(
    view: &WebView,
    id: usize,
    private: bool,
    rules: Rc<RefCell<Rules>>,
    proxy: EventLoopProxy<Told>,
) {
    let web = view.webview();
    downloads::follow(&web, id, &rules, &proxy);
    let p = proxy.clone();
    web.connect_uri_notify(move |web| {
        if let Some(url) = web.uri() {
            let _ = p.send_event(Told::Address(id, url.into()));
        }
    });
    let r = rules.clone();
    web.connect_permission_request(move |_, request| {
        let refuse = r.borrow().refuse_permissions;
        if refuse {
            request.deny();
        }
        refuse
    });
    let p = proxy.clone();
    web.connect_is_playing_audio_notify(move |web| {
        let _ = p.send_event(Told::Sound(id, web.is_playing_audio()));
    });
    let p = proxy.clone();
    web.connect_enter_fullscreen(move |_| {
        let _ = p.send_event(Told::FullScreen(id, true));
        false
    });
    let p = proxy.clone();
    web.connect_leave_fullscreen(move |_| {
        let _ = p.send_event(Told::FullScreen(id, false));
        false
    });
    let p = proxy.clone();
    web.connect_close(move |_| {
        let _ = p.send_event(Told::Close(id));
    });
    let p = proxy.clone();
    web.connect_load_failed_with_tls_errors(move |_, url, _, _| {
        let _ = p.send_event(Told::BadCertificate(url.to_string()));
        false
    });
    web.connect_load_changed(move |web, event| {
        if event != webkit2gtk::LoadEvent::Finished {
            return;
        }
        let page = web.uri().map(String::from).unwrap_or_default();
        let held = rules.borrow();
        if let (true, false, Some(engine)) = (held.hide, held.is_off(&page, private), &held.engine)
            && let Some(script) = blocker::hiding_script(engine, &page)
        {
            #[allow(deprecated)]
            web.run_javascript(&script, gtk::gio::Cancellable::NONE, |_| {});
        }
    });
    shortcuts(view, proxy);
}

/// A list that WebKit compiled, held for as long as this is.
pub struct Filter(*mut sys::WebKitUserContentFilter);

impl Drop for Filter {
    fn drop(&mut self) {
        // SAFETY: the one hold taken when it was made.
        unsafe { sys::webkit_user_content_filter_unref(self.0) };
    }
}

pub fn filter(view: &WebView, filters: &[Filter]) {
    let Some(manager) = view.webview().user_content_manager() else {
        return;
    };
    // SAFETY: the manager and each filter are alive; the manager takes its own hold.
    unsafe {
        sys::webkit_user_content_manager_remove_all_filters(manager.to_glib_none().0);
        for filter in filters {
            sys::webkit_user_content_manager_add_filter(manager.to_glib_none().0, filter.0);
        }
    }
}

/// What a compile in progress needs when it ends.
struct Wanted {
    rules: Rc<RefCell<Rules>>,
    proxy: EventLoopProxy<Told>,
    asked: u32,
    name: &'static str,
}

/// Compiles each list in WebKit's own form. WebKit then stops and hides what it names by
/// itself. The old ones are dropped at once; `Told::Filtered` says when a new one is ready.
pub fn compile(
    lists: Vec<(&'static str, String)>,
    rules: &Rc<RefCell<Rules>>,
    proxy: &EventLoopProxy<Told>,
) {
    let asked = {
        let mut held = rules.borrow_mut();
        held.asked += 1;
        held.filters.clear();
        held.asked
    };
    let _ = proxy.send_event(Told::Filtered);
    let Some(folder) = crate::platform::data_home() else {
        return;
    };
    let folder = folder.join("Featherfall/filters");
    let Ok(path) = CString::new(folder.to_string_lossy().into_owned()) else {
        return;
    };

    unsafe extern "C" fn saved(
        store: *mut glib::gobject_ffi::GObject,
        result: *mut gtk::gio::ffi::GAsyncResult,
        data: *mut c_void,
    ) {
        // SAFETY: `data` is the box made below, taken back exactly once, here.
        let wanted = unsafe { Box::from_raw(data.cast::<Wanted>()) };
        let mut error = std::ptr::null_mut();
        // SAFETY: WebKit hands this callback the store it was called on and its result.
        let filter = unsafe {
            sys::webkit_user_content_filter_store_save_finish(store.cast(), result, &mut error)
        };
        if filter.is_null() {
            if !error.is_null() {
                // SAFETY: an error that WebKit made, with its text, is ours to read and free.
                unsafe {
                    let text = std::ffi::CStr::from_ptr((*error).message).to_string_lossy();
                    eprintln!("featherfall: the {} filter: {text}", wanted.name);
                    glib::ffi::g_error_free(error);
                }
            }
            return;
        }
        let filter = Filter(filter);
        let mut rules = wanted.rules.borrow_mut();
        if rules.asked == wanted.asked {
            rules.filters.push(filter);
            let _ = wanted.proxy.send_event(Told::Filtered);
        }
    }

    for (name, list) in lists {
        let Ok(id) = CString::new(name) else {
            continue;
        };
        let source = glib::Bytes::from_owned(list.into_bytes());
        let data = Box::into_raw(Box::new(Wanted {
            rules: rules.clone(),
            proxy: proxy.clone(),
            asked,
            name,
        }));
        // SAFETY: the path and the name end in a zero and are copied by WebKit, the source is
        // held by it; the callback takes the box back.
        unsafe {
            let store = sys::webkit_user_content_filter_store_new(path.as_ptr());
            sys::webkit_user_content_filter_store_save(
                store,
                id.as_ptr(),
                source.to_glib_none().0,
                std::ptr::null_mut(),
                Some(saved),
                data.cast(),
            );
            glib::gobject_ffi::g_object_unref(store.cast());
        }
    }
}

pub fn set_tracking(view: &WebView, strict: bool) {
    let Some(context) = view.webview().context() else {
        return;
    };
    if let Some(data) = context.website_data_manager() {
        data.set_itp_enabled(strict);
    }
    if let Some(cookies) = context.cookie_manager() {
        cookies.set_accept_policy(CookieAcceptPolicy::NoThirdParty);
    }
}

pub fn screenshot(view: &WebView, path: std::path::PathBuf, done: impl FnOnce() + 'static) {
    view.webview().snapshot(
        SnapshotRegion::Visible,
        SnapshotOptions::NONE,
        gtk::gio::Cancellable::NONE,
        move |taken| {
            let written = taken
                .map_err(|e| e.to_string())
                .and_then(|surface| {
                    gtk::cairo::ImageSurface::try_from(surface)
                        .map_err(|_| "not a picture".to_string())
                })
                .and_then(|picture| {
                    let mut file = std::fs::File::create(&path).map_err(|e| e.to_string())?;
                    picture.write_to_png(&mut file).map_err(|e| e.to_string())
                });
            match written {
                Ok(()) => done(),
                Err(e) => eprintln!("featherfall: {e}"),
            }
        },
    );
}

pub fn playing(view: &WebView) -> bool {
    view.webview().is_playing_audio()
}

/// The key codes Windows would give, which is what `extras::key` reads.
fn code(key: gtk::gdk::keys::Key) -> Option<u32> {
    use gtk::gdk::keys::constants as k;
    Some(match key {
        k::F5 => 0x74,
        k::F11 => 0x7A,
        k::Tab | k::ISO_Left_Tab => 0x09,
        k::period | k::greater => 0xBE,
        k::comma | k::less => 0xBC,
        k::plus | k::equal => 0xBB,
        k::minus | k::underscore => 0xBD,
        k::KP_Add => 0x6B,
        k::KP_Subtract => 0x6D,
        k::KP_0 => 0x60,
        _ => {
            let c = key.to_unicode()?.to_ascii_uppercase();
            if !c.is_ascii_alphanumeric() {
                return None;
            }
            u32::from(c)
        }
    })
}

pub fn shortcuts(view: &WebView, proxy: EventLoopProxy<Told>) {
    view.webview().connect_key_press_event(move |_, event| {
        let held = event.state();
        let ctrl = held.contains(gtk::gdk::ModifierType::CONTROL_MASK);
        let shift = held.contains(gtk::gdk::ModifierType::SHIFT_MASK);
        let alt = held.contains(gtk::gdk::ModifierType::MOD1_MASK);
        let code = code(event.keyval());
        // Windows' engine opens its find bar by itself; this one has to be asked.
        let find = (ctrl && !shift && !alt && code == Some(u32::from(b'F'))).then_some("find");
        match find.or_else(|| code.and_then(|c| extras::key(c, ctrl, shift, alt))) {
            Some(command) => {
                let _ = proxy.send_event(Told::Key(command));
                glib::Propagation::Stop
            }
            None => glib::Propagation::Proceed,
        }
    });
}

pub fn focus_told(view: &WebView, own: bool, proxy: EventLoopProxy<Told>) {
    view.webview().connect_focus_in_event(move |_, _| {
        let _ = proxy.send_event(Told::Focused(own));
        glib::Propagation::Proceed
    });
}

pub fn tell(text: &str) {
    if gtk::init().is_err() {
        eprintln!("featherfall: {text}");
        return;
    }
    let dialog = gtk::MessageDialog::new(
        None::<&gtk::Window>,
        gtk::DialogFlags::MODAL,
        gtk::MessageType::Info,
        gtk::ButtonsType::Ok,
        text,
    );
    dialog.run();
    dialog.close();
}

/// Downloads, as WebKit itself tells of them.
pub mod downloads {
    use std::cell::{Cell, RefCell};
    use std::collections::HashMap;
    use std::rc::Rc;

    use gtk::glib::translate::ToGlibPtr;
    use tao::event_loop::EventLoopProxy;
    use webkit2gtk::{DownloadExt, URIResponseExt, WebContext, WebContextExt, WebViewExt};

    use crate::app::Told;
    use crate::downloads::{Progress, State};
    use crate::win::Rules;

    #[derive(Clone)]
    pub struct Handle {
        download: webkit2gtk::Download,
        ended: Rc<Cell<Option<State>>>,
    }

    type Tab = (usize, Rc<RefCell<Rules>>, EventLoopProxy<Told>);

    thread_local! {
        /// Which tab each view is, and the engine contexts already listened to: private
        /// tabs have their own, and others share one.
        static VIEWS: RefCell<HashMap<usize, Tab>> = RefCell::default();
        static HEARD: RefCell<Vec<WebContext>> = RefCell::default();
    }

    fn key(web: &webkit2gtk::WebView) -> usize {
        let ptr: *mut webkit2gtk_sys::WebKitWebView = web.to_glib_none().0;
        ptr as usize
    }

    pub fn follow(
        web: &webkit2gtk::WebView,
        id: usize,
        rules: &Rc<RefCell<Rules>>,
        proxy: &EventLoopProxy<Told>,
    ) {
        VIEWS.with(|v| {
            v.borrow_mut()
                .insert(key(web), (id, rules.clone(), proxy.clone()));
        });
        let Some(context) = web.context() else {
            return;
        };
        if HEARD.with(|h| h.borrow().contains(&context)) {
            return;
        }
        HEARD.with(|h| h.borrow_mut().push(context.clone()));
        context.connect_download_started(|_, download| {
            let Some(tab) = download
                .web_view()
                .and_then(|web| VIEWS.with(|v| v.borrow().get(&key(&web)).cloned()))
            else {
                return;
            };
            began(download, tab);
        });
    }

    fn began(download: &webkit2gtk::Download, (id, rules, proxy): Tab) {
        let handle = Handle {
            download: download.clone(),
            ended: Rc::default(),
        };
        rules
            .borrow()
            .started
            .borrow_mut()
            .push((id, handle.clone()));
        let _ = proxy.send_event(Told::Download);
        let ended = handle.ended.clone();
        download.connect_failed(move |_, _| {
            if ended.get().is_none() {
                ended.set(Some(State::Failed { resume: false }));
            }
        });
        let ended = handle.ended.clone();
        download.connect_finished(move |_| {
            if ended.get().is_none() {
                ended.set(Some(State::Done));
            }
        });
    }

    pub fn progress(handle: &Handle) -> Progress {
        let path = handle
            .download
            .destination()
            .map(String::from)
            .unwrap_or_default();
        Progress {
            path,
            received: handle.download.received_data_length(),
            total: handle.download.response().map_or(0, |r| r.content_length()),
            state: handle.ended.get().unwrap_or(State::Running),
        }
    }

    /// WebKit can stop a download, not pause one.
    pub fn act(handle: &Handle, action: &str) {
        if action == "cancel" && handle.ended.get().is_none() {
            handle.ended.set(Some(State::Cancelled));
            handle.download.cancel();
        }
    }
}
