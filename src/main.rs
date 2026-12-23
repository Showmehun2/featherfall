//! Featherfall: a light, private browser. Web pages are shown by WebView2; the tabs, the
//! bars and the home sky are one HTML page that lies underneath them.
#![windows_subsystem = "windows"]
// What only the window uses is unused where there is no window.
#![cfg_attr(not(windows), allow(dead_code))]

mod blocker;
mod files;
mod icons;
mod model;
mod privacy;

#[cfg(windows)]
mod app;
#[cfg(windows)]
mod win;

#[cfg(windows)]
fn main() {
    app::run();
}

#[cfg(not(windows))]
fn main() {
    eprintln!("Featherfall needs Windows (WebView2).");
}
