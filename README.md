# <img src="assets/featherfall.svg" width="40" alt=""> Featherfall

A light, private web browser for Windows with a calm home screen: your sites are planets, the
search bar is a cloud. Pages are shown by Microsoft's
[WebView2](https://learn.microsoft.com/en-us/microsoft-edge/webview2/), the Chromium-based engine
of Edge. The browser is written in Rust, its own screens in HTML and CSS.

Featherfall is young. Parts are still being built, and it has had little testing on a real PC.

## Get it

**Download:** open the **Actions** tab, pick the newest successful "Windows build" and take
`featherfall-windows` under **Artifacts** (you need to be signed in to GitHub). It is not signed,
so Windows may warn you before the first start.

**Or build it yourself** (Windows, a recent
[Rust](https://rustup.rs) and the Visual Studio C++ build tools):

```
cargo build --release
```

It needs the WebView2 Runtime, which Windows 11 includes and most Windows 10 PCs already have.
If yours does not,
[get it from Microsoft](https://developer.microsoft.com/en-us/microsoft-edge/webview2/).

## What it does

- A home sky with up to nine shortcut planets. Add your own, or remove one. Planets show each
  website's own icon, asked from that site only.
- H.264 video and AAC sound play, as in Edge.
- The engine is Microsoft's WebView2 Runtime, which Microsoft keeps updated.
- The blocker can be turned off for one site (menu, Privacy).
- Tabs, private tabs, back and forward. Tabs you do not look at go to sleep.
- An ad and tracker blocker using Brave's [adblock-rust](https://github.com/brave/adblock-rust),
  and hiding of many cookie pop-ups.
- Camera, microphone, location and notification requests are refused unless you turn that off.
- Tracking additions such as `utm_…` and `fbclid` are cut off links.
- A downloads list with progress, pause, cancel and "show in folder". It is never written to disk,
  nothing opens by itself, and Edge's own warnings about dangerous files stay.
- Six themes, or your own picture as the background.
- A choice of search engine (DuckDuckGo to start with), a proxy setting, and "forget everything
  on close".
- A live memory number in the bar.

## What it cannot do

- **It is not tiny in memory.** A heavy site needs about as much memory as in other Chromium
  browsers. Blocking and sleeping tabs help; they do not change that.
- **Extensions** are limited. There is no store, only unpacked folders, and they get no toolbar
  button or popup. See [docs/extensions.md](docs/extensions.md).
- **Protected video** (Netflix and similar) is untested.
- **Featherfall does not update itself.** The engine is updated by Microsoft; Featherfall's own
  code, and any extension you added, you update by hand.
- Windows only.

## Keys

| Keys | Does |
|---|---|
| Ctrl+T | New tab |
| Ctrl+W | Close tab |
| Ctrl+L | Type an address |
| Ctrl+D | Bookmark the page |
| Ctrl+H | History |
| Ctrl+Shift+P | New private tab |
| Ctrl+Shift+T | Bring back a closed tab (never a private one) |
| Ctrl+Tab, Ctrl+Shift+Tab | Next or previous tab |
| Ctrl+1 to Ctrl+8, Ctrl+9 | That tab, or the last one |
| Ctrl+M | Mute or unmute the tab |
| Ctrl+Shift+U | Video in a small window of its own (also in the menu) |
| Ctrl+Shift+S | Save a picture of the visible page to Downloads (also in the menu) |
| Ctrl+R, F5 | Reload |
| Ctrl +, Ctrl -, Ctrl 0 | Zoom, remembered for each site |
| F11 | Full screen |
| Ctrl+F | Find in the page (click the page first) |
| Esc | Close the menu |

Drag a tab to move it. Right-click a tab, or use the menu, to pin it: pinned tabs come back at
the next start and load when you open them.

## Where your data lives

Everything is in `%LOCALAPPDATA%\Featherfall` on your own PC: settings and shortcuts
(`saved.json`), bookmarks and history (`library.json`; private tabs are never written there), your background picture, the downloaded filter lists (`lists`), extensions you
put there (`extensions`) and what websites store, such as cookies and cache. Close the browser
and delete the folder to start over. Downloads go where Windows keeps your downloads.

## Privacy

- No account, no sync, and Featherfall itself sends no usage reports.
- The engine is Microsoft's. SmartScreen stays on and asks Microsoft about pages and downloads to
  warn of dangerous ones. The WebView2 Runtime updates itself from Microsoft and may send
  Microsoft diagnostic data according to your Windows settings. We do not claim that nothing
  reaches Microsoft.
- It fetches filter lists from `easylist.to` and `secure.fanboy.co.nz` every few days. Those
  servers see your internet address, like any site you visit.
- What you type as a search goes to the search engine you chose.
- Saved cookies are encrypted on disk by the engine, tied to your Windows account. That does not
  protect them from programs running as you. Settings, shortcuts and other data are not
  encrypted by Featherfall.
- Blocking stops many trackers, not all. Sites still see your internet address unless you use a
  proxy, and can still recognise your browser by fingerprinting. Featherfall does not make you
  anonymous.
- Private tabs are meant to keep nothing after they close. They do not hide you from websites or
  your network.

## Licence

Featherfall is under the [MIT](LICENSE-MIT) or the [Apache 2.0](LICENSE-APACHE) licence, as you
like. What it uses has its own licences: see [NOTICE.md](NOTICE.md).
