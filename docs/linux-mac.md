# Featherfall on Linux and macOS

A first version. Windows is the main one; these two use WebKit, which offers less.

**Works:** the home screen and themes, tabs, private tabs, bookmarks, history, the password
manager, downloads, settings and languages.

**Ad, tracker and cookie pop-up blocking** uses the same lists as on Windows, turned into the
form WebKit reads: WebKit itself then stops the requests and hides the boxes. A few kinds of
rule have no such form and are left out, so a little more gets through than on Windows. The
shield does not count what was stopped, and a page opened in the first seconds after starting
may be loaded before the lists are ready.

**Missing on both:** extensions, updating itself and do-not-track headers. A tab cannot be put
to sleep, but one left long enough is still closed to free memory. Find on page is a small box:
ask again with the same word for the next place. A newer version is only told of, and only once
a release has a file for this system; getting it is by hand.

**Import from other browsers** works the same as on Windows, with one Linux caveat: a
Chrome-built browser's cookies are sealed with a key from the desktop's secret service (GNOME
Keyring or KWallet); where none is running, Chrome itself falls back to a fixed key, which is
what is tried here too. Where a real keyring holds the key and this cannot ask it (not tried on
a real desktop), those cookies are left out; history and bookmarks still come over.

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

The Mac build GitHub makes runs on Intel Macs and on Apple chips. The memory number on macOS counts too little, as WebKit's page processes
are not the program's own.

## How well each was tried

Linux was run on a virtual screen: browsing, tabs, back, a download. macOS was built, its unit
tests run and the program started, by GitHub: the home screen showed. Nobody has browsed with
it on a Mac.
