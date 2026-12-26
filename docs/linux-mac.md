# Featherfall on Linux and macOS

A first version. Windows is the main one; these two use WebKit, which offers less.

**Works:** the home screen and themes, tabs, private tabs, bookmarks, history, the password
manager, downloads, settings and languages.

**Ad and tracker blocking** is a short built-in list of hosts, given to the engine. The big
filter lists are not applied to requests. On Linux their rules for hiding parts of a page are.

**Missing on both:** extensions, tabs that sleep, updating itself, screenshots, a find bar (a
small box asks instead) and do-not-track headers.

**Missing on macOS too:** the built-in blocking, browser shortcut keys while a website has the
keyboard, and hiding parts of pages.

**Downloads** are never opened from the browser, only shown in their folder.

## Building

Linux (Ubuntu 24.04 or like it):

    sudo apt-get install libwebkit2gtk-4.1-dev libgtk-3-dev
    cargo build --release
    ./target/release/featherfall

macOS:

    cargo build --release
    ./target/release/featherfall

The Mac program is not signed, so macOS refuses it on a double click the first time: open it
with a right click, then **Open**.

## How well each was tried

Linux was run on a virtual screen: browsing, tabs, back, a download. macOS was only built and
its unit tests run, by GitHub. Nobody has used it on a real Mac.
