# Notices

Featherfall's own code is under MIT or Apache-2.0 (see `LICENSE-MIT` and `LICENSE-APACHE`).
It builds on the work of others.

## Microsoft Edge WebView2

Pages are shown by the [WebView2 Runtime](https://developer.microsoft.com/en-us/microsoft-edge/webview2/).
It is Microsoft software under Microsoft's own terms, is not part of this repository and is not
covered by Featherfall's licence. It contains Chromium and other components; their credits are
shown by the runtime itself. The WebView2 SDK loader that the program is built with is
Microsoft's, under the licence that comes with the
[Microsoft.Web.WebView2 package](https://www.nuget.org/packages/Microsoft.Web.WebView2).

Featherfall reaches it through the [wry](https://github.com/tauri-apps/wry) and
[tao](https://github.com/tauri-apps/tao) libraries (see `Cargo.lock`).

## Outfit

The browser's own screens are written in the [Outfit](https://github.com/Outfitio/Outfit-Fonts)
typeface, built into the program, under the SIL Open Font License (`ui/fonts/OFL.txt`).

## adblock-rust

The blocker is Brave's [adblock-rust](https://github.com/brave/adblock-rust), under the
[Mozilla Public License 2.0](https://www.mozilla.org/MPL/2.0/). It is used unchanged; its
source is at that address and on [crates.io](https://crates.io/crates/adblock).

## Filter lists

These are not part of this repository or of the program. Featherfall downloads them on your PC.

- [EasyList and EasyPrivacy](https://easylist.to/), by the EasyList authors, offered under the
  GNU GPL 3 (or later) or Creative Commons BY-SA 3.0 (or later):
  <https://easylist.to/pages/licence.html>
- [Fanboy's Cookie List](https://secure.fanboy.co.nz/), under the licence named at the top of
  the list itself.

## Other Rust libraries

The other libraries are listed in `Cargo.lock`, each under its own licence, mostly MIT or
Apache-2.0.
