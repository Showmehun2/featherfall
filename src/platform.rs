//! The few places where Windows, Linux and macOS differ and the engine has no part.

use std::path::PathBuf;

use tao::window::Window;
use wry::{WebView, WebViewBuilder};

/// Whether the system draws the title bar. Only on Windows does the page draw the window's
/// buttons itself.
pub const NATIVE_FRAME: bool = cfg!(not(windows));

fn var(name: &str) -> Option<PathBuf> {
    std::env::var_os(name)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

/// Where programs keep their data.
pub fn data_home() -> Option<PathBuf> {
    if cfg!(windows) {
        var("LOCALAPPDATA")
    } else if cfg!(target_os = "macos") {
        Some(var("HOME")?.join("Library/Application Support"))
    } else {
        var("XDG_DATA_HOME").or_else(|| Some(var("HOME")?.join(".local/share")))
    }
}

/// The person's own folder.
pub fn home() -> Option<PathBuf> {
    var(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
}

#[cfg(not(target_os = "linux"))]
mod place {
    use super::*;

    pub fn prepare(_: &Window) {}

    /// A view that lies in the window, where its bounds say.
    pub fn build(builder: WebViewBuilder<'_>, window: &Window) -> wry::Result<WebView> {
        builder.build_as_child(window)
    }
}

#[cfg(target_os = "linux")]
mod place {
    use std::cell::RefCell;

    use gtk::prelude::*;
    use tao::platform::unix::WindowExtUnix;
    use wry::WebViewBuilderExtUnix;

    use super::*;

    thread_local! {
        static VIEWS: RefCell<Option<gtk::Fixed>> = const { RefCell::new(None) };
    }

    /// GTK has no child windows to put views in: they go into one sheet that places each.
    /// The sheet is inside a scroller that never shows its bars, or the views' sizes would
    /// keep the window from being made smaller.
    pub fn prepare(window: &Window) {
        let fixed = gtk::Fixed::new();
        let sheet = gtk::ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
        sheet.set_policy(gtk::PolicyType::External, gtk::PolicyType::External);
        sheet.add(&fixed);
        if let Some(vbox) = window.default_vbox() {
            vbox.pack_start(&sheet, true, true, 0);
        }
        sheet.show_all();
        VIEWS.with(|v| *v.borrow_mut() = Some(fixed));
    }

    pub fn build(builder: WebViewBuilder<'_>, _: &Window) -> wry::Result<WebView> {
        // The engine's library has a default of its own, which saves into whatever folder
        // the program was started in. The first view's say counts, so every view says.
        let builder = builder.with_download_started_handler(|url, path| {
            *path = crate::win::free_name(&url, path);
            true
        });
        VIEWS.with(|v| match v.borrow().as_ref() {
            Some(fixed) => builder.build_gtk(fixed),
            None => Err(wry::Error::InitScriptError),
        })
    }
}

pub use place::{build, prepare};
