# <img src="assets/featherfall.svg" width="40" alt=""> Featherfall

A light, private web browser for Windows with a calm home screen: your sites are planets, the
search bar is a cloud. Pages are shown by Microsoft's
[WebView2](https://learn.microsoft.com/en-us/microsoft-edge/webview2/), the Chromium-based engine
of Edge. The browser is written in Rust, its own screens in HTML and CSS.

Featherfall is young. It is tried automatically on a Windows build machine, but has had little use
on a real PC.

## Get it

**Download:** open the **Actions** tab of this repository (you need to be signed in to GitHub),
pick a workflow, open its newest successful run and take the file under **Artifacts**:

| Workflow | Artifact | What you get |
|---|---|---|
| Windows installer | `featherfall-setup` | `FeatherfallSetup.exe`, installs for your user only, no administrator rights |
| Windows build | `featherfall-windows` | `featherfall.exe`, runs without installing |

The workflows are run by hand, so the newest build may be older than the newest code. Nothing is
signed, so Windows may warn you before the first start.

The installer adds Start menu and desktop shortcuts (the desktop one can be left out) and an
uninstaller, which asks before deleting your data. It lists Featherfall as a browser in Windows
but never makes it the default: you choose that in Windows' settings.

**Or build it yourself** (Windows, a recent
[Rust](https://rustup.rs) and the Visual Studio C++ build tools):

```
cargo build --release
```

It needs the WebView2 Runtime, which Windows 11 includes and most Windows 10 PCs already have.
If yours does not,
[get it from Microsoft](https://developer.microsoft.com/en-us/microsoft-edge/webview2/).

## What it does

- A home sky with up to nine shortcut planets. Add, remove, rename or drag them. Planets show
  each website's own icon, asked from that site only.
- H.264 video and AAC sound play, as in Edge.
- The engine is Microsoft's WebView2 Runtime, which Microsoft keeps updated.
- The blocker can be turned off for one site: click the shield above the page.
- Tabs, private tabs, back and forward. Tabs you do not look at go to sleep, and after five
  minutes are closed until you click them again. A tab where you typed something is kept.
- A minimized window gives memory back.
- An ad and tracker blocker using Brave's [adblock-rust](https://github.com/brave/adblock-rust),
  and hiding of many cookie pop-ups.
- Camera, microphone, location and notification requests are refused unless you turn that off.
- The engine's own strict tracking protection is on too, and works even with the blocker off.
  If a site breaks, turn it off under Privacy.
- Tracking additions such as `utm_…` and `fbclid` are cut off links.
- A downloads list with progress, pause, cancel and "show in folder". It is never written to disk,
  nothing opens by itself, and Edge's own warnings about dangerous files stay.
- A night that reaches the whole window: a moon, a title bar in the sky's colour, and web pages
  floating in the sky with round corners. Websites that have a dark look are asked for it.
- Six themes, your own colours, or your own picture as the background.
- Customise: highlight colour, corner roundness, planet size, stars, shooting star, a clock.
- Bookmarks and history, searchable and kept only on your PC, offered as you type an address.
- Import bookmarks from another browser's exported HTML file; save and load your settings.
- Find in page, zoom per site, mute a tab, reopen a closed tab, full screen.
- Can open links and `.html` files as your default browser. A second start opens them in the
  window already running.
- A choice of search engine (DuckDuckGo to start with), a proxy setting, and "forget everything
  on close".
- A live memory number in the bar.

## What it cannot do

- **It is not tiny in memory.** A heavy site needs about as much memory as in other Chromium
  browsers. Blocking and sleeping tabs help; they do not change that.
- **Extensions** are limited. There is no store, only unpacked folders, and they get no toolbar
  button or popup. See [docs/extensions.md](docs/extensions.md).
- **Protected video** (Netflix and similar) is untested.
- **Updates are not signed.** A downloaded update is checked against what the GitHub release
  says about it (size and SHA-256). That catches a broken or swapped file, not a release put out
  by someone who got into the project's GitHub account. Extensions you added you update by hand.
- Windows only.

## Memory

Measured on a Windows build machine (private memory of all processes; your PC will differ):
about 85 MB on the home screen, 160 MB with one Wikipedia page, 325 MB with the YouTube front
page (280 MB before websites were asked for their dark look; Settings has the switch). Five Wikipedia tabs, four of them hidden, took about 225 MB just after opening (about
470 MB before 0.4.0), 210 MB with four asleep and 115 MB with the window minimized. The lower
first number is memory moved out of RAM, mostly into Windows' compressed store, not given up:
see [docs/ram.md](docs/ram.md).

## More

- Tabs along the top or down the left side, coloured tab groups, and two pages side by side.
- Reader view, faster or slower video, and a QR code to open a page on a phone (made on your
  PC; the address is sent nowhere).
- Bright websites can be darkened (after a restart).
- English or Hungarian.
- It asks GitHub at start, and every six hours, whether a newer version has been released. The
  menu then offers it: one click downloads the installer from the release, checks it, installs
  it and opens Featherfall again with your tabs. Nothing is downloaded or installed before that.
  You can turn the check off under Settings.

## Keys

| Keys | Does |
|---|---|
| Ctrl+T | New tab |
| Ctrl+W | Close tab |
| Ctrl+L | Type an address |
| Ctrl+D | Bookmark the page |
| Ctrl+H | History |
| Ctrl+Shift+P | New private tab |
| Ctrl+Shift+R | Reader view |
| Ctrl+Shift+. and Ctrl+Shift+, | Video faster and slower |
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
(`saved.json` and a backup), bookmarks and history (`library.json`; private tabs are never
written there), site icons, zoom and per-site blocker choices, your background picture, the
downloaded filter lists (`lists`), extensions you put there (`extensions`) and what websites
store, such as cookies and cache. Close the browser and delete the folder to start over.
Downloads go where Windows keeps your downloads, and so does a saved settings file.

## Privacy

- No account, no sync, and Featherfall itself sends no usage reports.
- The engine is Microsoft's. SmartScreen stays on and asks Microsoft about pages and downloads to
  warn of dangerous ones. The WebView2 Runtime updates itself from Microsoft and may send
  Microsoft diagnostic data according to your Windows settings. We do not claim that nothing
  reaches Microsoft.
- It fetches filter lists from `easylist.to` and `secure.fanboy.co.nz` every few days, asks
  GitHub about new versions, and downloads an update from there when you ask. Those servers see
  your internet address, like any site you visit.
- What you type as a search goes to the search engine you chose. Address suggestions come only
  from your own bookmarks and history.
- At start, each shortcut site without a saved icon is asked for it, so those sites see your
  internet address (or your proxy's) even before you open them.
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
