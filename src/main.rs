//! Featherfall: a light, private browser. Web pages are shown by the system's engine
//! (WebView2 on Windows, WebKit elsewhere); the tabs, the bars and the home sky are one HTML
//! page that lies underneath them.
#![windows_subsystem = "windows"]
// Some of what Windows uses has no use elsewhere yet.
#![cfg_attr(not(windows), allow(dead_code))]

mod addons;
mod blocker;
mod browsers;
mod chromekeys;
mod downloads;
mod extras;
mod files;
mod firefox;
mod icons;
mod import;
mod lang;
mod library;
mod look;
mod model;
mod privacy;
mod recover;
mod rest;
mod suggest;
mod translate;

mod app;
#[cfg(not(windows))]
#[path = "unix/compat.rs"]
mod compat;
mod platform;
mod update;
mod vault;
#[cfg(windows)]
mod win;
#[cfg(not(windows))]
#[path = "unix/engine.rs"]
mod win;
#[cfg(windows)]
mod win_extras;
#[cfg(not(windows))]
#[path = "unix/extras.rs"]
mod win_extras;

fn main() {
    app::run();
}
