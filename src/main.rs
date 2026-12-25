//! Featherfall: a light, private browser. Web pages are shown by WebView2; the tabs, the
//! bars and the home sky are one HTML page that lies underneath them.
#![windows_subsystem = "windows"]
// What only the window uses is unused where there is no window.
#![cfg_attr(not(windows), allow(dead_code))]

mod addons;
mod blocker;
mod downloads;
mod extras;
mod files;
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

#[cfg(windows)]
mod app;
mod update;
mod vault;
#[cfg(windows)]
mod win;
#[cfg(windows)]
mod win_extras;

#[cfg(windows)]
fn main() {
    app::run();
}

#[cfg(not(windows))]
fn main() {
    eprintln!("Featherfall needs Windows (WebView2).");
}
