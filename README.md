# <img src="assets/featherfall.svg" width="40" alt=""> Featherfall

A light, private web browser for Windows with a calm home screen: your sites are planets, the
search bar is a cloud. Pages are shown by Chromium, built into the program with
[CEF](https://github.com/chromiumembedded/cef). The browser is written in Rust, its own screens
in HTML and CSS.

Featherfall is young. Parts are still being built and much of it has had little testing.

## Get it

**Download:** open the **Actions** tab of this repository, pick the newest successful Windows
build and download its file under **Artifacts** (you need to be signed in to GitHub). Unpack
the whole folder somewhere and start `featherfall.exe`. Keep the files next to each other: the
program needs them. It is not signed, so Windows may warn you before the first start.

**Build it yourself** (Windows, a recent [Rust](https://rustup.rs)):

```
cargo build --release
```

The first build downloads Chromium (CEF), a few hundred megabytes, and may need further tools
for CEF (CMake, Ninja and the Visual Studio C++ build tools).

## What it does

- A home sky with up to nine shortcut planets. Add your own, or remove one.
- Tabs, private tabs, back and forward. Tabs you do not look at go to sleep.
- An ad and tracker blocker using Brave's [adblock-rust](https://github.com/brave/adblock-rust),
  and hiding of many cookie pop-ups.
- Camera, microphone, location and notification requests are refused unless you turn that off.
- Tracking additions such as `utm_…` and `fbclid` are cut off links.
- Six themes, or your own picture as the background.
- A choice of search engine (DuckDuckGo to start with), a proxy setting, and "forget everything
  on close".
- A live memory number in the bar.

## What it cannot do

- **Some video and sound will not play.** The free builds of CEF leave out H.264 and AAC. Many
  sites (much of TikTok, Instagram and Twitch) use them. YouTube mostly works.
- **No protected video** (Netflix and similar): there is no Widevine.
- **It is not small.** It carries its own Chromium, so it takes a few hundred megabytes on disk,
  and a heavy site needs about as much memory as in other Chromium browsers. Blocking and
  sleeping tabs help; they do not change that.
- **Extensions** are limited. There is no store, and many will not work, above all those that
  need a button in the toolbar.
- **Updates are by hand.** Chromium gets security fixes often and Featherfall does not update
  itself: download a new build now and then, and do not rely on an old one.
- Windows only.

## Keys

| Keys | Does |
|---|---|
| Ctrl+T | New tab |
| Ctrl+W | Close tab |
| Ctrl+L | Type an address |
| Ctrl+Shift+P | New private tab |
| Esc | Close the menu |

## Where your data lives

Everything is in `%LOCALAPPDATA%\Featherfall` on your own PC: settings and shortcuts
(`saved.json`), your background picture, the downloaded filter lists (`lists`), extensions you
put there (`extensions`) and what websites store, such as cookies and cache. Close the browser
and delete the folder to start over. Downloads go where Windows keeps your downloads.

## Privacy

- No account, no sync, and Featherfall itself sends no usage reports.
- It fetches filter lists from `easylist.to` and `secure.fanboy.co.nz` every few days. Those
  servers see your internet address, like any site you visit.
- What you type as a search goes to the search engine you chose.
- Chromium inside has its own background services. Featherfall switches several off; we do not
  claim that nothing at all reaches anyone else.
- Blocking stops many trackers, not all. Sites still see your internet address unless you use a
  proxy, and can still recognise a browser in other ways. Featherfall does not make you
  anonymous.
- Private tabs are meant to keep nothing after they close. They do not hide you from websites or
  your network.

## Licence

Featherfall is under the [MIT](LICENSE-MIT) or the [Apache 2.0](LICENSE-APACHE) licence, as you
like. What it uses has its own licences: see [NOTICE.md](NOTICE.md).
