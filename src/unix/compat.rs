//! What the app asks of WebView2 that the other engines have no word for: here it does
//! nothing, so that the window's code reads the same everywhere.

use std::path::PathBuf;

use tao::window::{Icon, WindowBuilder};
use wry::{Theme, WebView, WebViewBuilder};

#[derive(Clone, Copy)]
pub enum MemoryUsageLevel {
    Normal,
    Low,
}

/// WebView2 gives a page's own window the environment of its opener. There is none here.
pub struct Environment;

pub trait ViewExt {
    fn set_memory_usage_level(&self, level: MemoryUsageLevel) -> wry::Result<()>;
    fn set_theme(&self, theme: Theme) -> wry::Result<()>;
    fn environment(&self) -> Environment;
}

impl ViewExt for WebView {
    fn set_memory_usage_level(&self, _: MemoryUsageLevel) -> wry::Result<()> {
        Ok(())
    }
    fn set_theme(&self, _: Theme) -> wry::Result<()> {
        Ok(())
    }
    fn environment(&self) -> Environment {
        Environment
    }
}

pub trait BuilderExt: Sized {
    fn with_additional_browser_args(self, _: String) -> Self {
        self
    }
    fn with_browser_extensions_enabled(self, _: bool) -> Self {
        self
    }
    fn with_theme(self, _: Theme) -> Self {
        self
    }
    fn with_environment(self, _: Environment) -> Self {
        self
    }
    fn with_extensions_path(self, _: PathBuf) -> Self {
        self
    }
}

impl BuilderExt for WebViewBuilder<'_> {}

/// The same for the window.
pub trait WindowExt: Sized {
    fn with_undecorated_shadow(self, _: bool) -> Self {
        self
    }
    fn with_taskbar_icon(self, _: Option<Icon>) -> Self {
        self
    }
}

impl WindowExt for WindowBuilder {}
