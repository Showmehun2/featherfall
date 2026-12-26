# How to use Featherfall

The pictures come from the browser's screens running in a test stand-in: sizes and numbers in
them are examples, web pages are blank, and planets show letters where the real program shows
site icons. Featherfall is young and has had little use on a real PC.

## Installing

Run `FeatherfallSetup.exe` (no administrator rights needed) or just start `featherfall.exe`.
[The README](../README.md#get-it) says where to get them. The installer never changes your
default browser; tick the box on its last page, or use Windows' **Default apps** settings, to
choose Featherfall yourself.

## The home sky

![The home sky](img/home.jpg)

- **The cloud** (“Where to?”): type an address or some words, then press Enter. Words are sent
  to your search engine. A shooting star flies through, then the page opens.
- **Planets** are your shortcuts. There are none at first. Click one to open the site: a shooting
  star flies through it. Up to 9.
- **Add** (the small planet with +): type a site, like `reddit.com`, and press Enter.
- **Delete a shortcut:** move the mouse over its planet and click the ×.
- **Move a shortcut:** drag its planet onto another one's place. **Right-click** a planet to
  rename or reorder.
- **Bottom bar:** back, reload, forward, the shield (how many things were blocked on the page),
  the memory in use, and the menu button (three lines).

## On a web page

![The bar above a page](img/page.jpg)

(The page itself is empty in this picture. The web page floats in the sky below the bar.)

- **Tabs** are at the top. Click a tab to show it. Point at it to get its ×, or use the middle mouse button, to close it,
  + for a new one. Up to 12.
- A **moon** on a tab means it is asleep to save memory. Click it to wake it. After five
  minutes asleep a tab is closed to free its memory: it stays in the row, loads again when you
  click it, and **Back** starts over. Tabs where you typed something, or stopped a long video
  part of the way, are not closed. Private tabs are never closed. When your computer is nearly
  out of memory, sleeping tabs are closed at once.
- 🕶 means a private tab. 🔊 means the tab plays sound: click it to mute or unmute.
- **Back, Reload, Forward**, and **Home** (back to the sky).
- **Address bar:** shows the site the short way (without `https://`); click it for the whole
  address. Type an address or a search. While you type, matching bookmarks and history
  are offered, and suggestions from your search engine. To get those, what you type is sent to
  the search engine; turn it off under Settings, Search. Private tabs never ask.
- **☆** bookmarks the page. ★ means it is bookmarked; click again to remove it.
- The **shield** counts blocked requests. Click it to turn the blocker off or on for this site;
  it turns red and dashed when off.
- The **translate** button shows the page in your language through Google Translate, which
  gets the page's address. Press it again for the original.
- The **key** button (on secure pages, once you have saved passwords) opens your passwords.
- The number beside the chip is memory in use.

## The menu (☰)

| Row | What it does |
|---|---|
| New private tab | Opens a tab that keeps no history and is not reopened later |
| Bookmarks, History, Downloads | Your lists |
| Ad blocker | Turns ad blocking on or off everywhere |
| Tracker blocker | Turns tracker blocking on or off everywhere |
| Settings | Opens the settings page |

Press Esc or click outside to close the menu.

## Right-click a tab

Pin, mute, tab group, split screen, reader view, translate, video speed, picture in picture,
QR code for this page, screenshot and close.

- **Tab group** gives the tab a colour and a name, and lists your other open tabs so you can add
  them, or open a new tab in the group. Groups are forgotten when the browser closes.
- **Split screen** shows another open tab beside this one.

## Settings

Settings has a tab of its own (Ctrl+,), and is black while **Dark mode** is on.

| Section | What is there |
|---|---|
| Look | Theme, the original skies and planets of before, layout, app icon, colourblind mode, the original planets, highlight colour, dark mode, tabs down the side, corners, planet size, stars, shooting star, clock, background picture, language (English or Hungarian) |
| Search | Google (to start with), DuckDuckGo, Brave Search, Startpage or Bing; suggestions; translation language |
| Privacy | Ad blocker, tracker blocker, cookie pop-ups, permissions, strict tracking protection, proxy, forget everything on close, clear data now |
| Passwords | Set up, unlock, add, import and delete saved passwords |
| Tabs | When unseen tabs sleep and close, reopening tabs next time |
| Shortcuts | Rename and reorder planets |
| Extensions and downloads | Your own unpacked extensions; the downloads list |
| About | Version, updates, import bookmarks, save and load settings |

No browser setting makes you invisible. Sites still see your internet address unless you use a
proxy.

### YouTube ads

YouTube sends its ads from the same servers as its videos, so the block lists alone cannot stop
them. While **ads** are blocked, Featherfall also takes them out of what the video player is told
to play, and skips one that still appears. The shield switches this off for youtube.com like the
rest. YouTube changes often, so an ad may get through until an update.

### Passwords

Choose a master password of at least 8 characters. Your logins are then kept encrypted in one
file on your PC.

After setting it up, press **Make a recovery key** and write the key down. With it you can set a
new master password if you forget the old one. Anyone who has both the key and your password file
can read your passwords, so keep the key away from the computer. **Without a recovery key, a
forgotten master password cannot be recovered.**

- On a secure (https) page, Ctrl+Shift+L or the key button fills the sign-in form. A login is
  only ever filled on its own site.
- **Import** takes a `.csv` file exported by Chrome, Edge or Firefox, or an unencrypted
  Bitwarden `.json`. Delete that file afterwards: anyone can read it.
- The list locks itself after 10 minutes. A copied password leaves the clipboard after 30
  seconds.

It protects the file on disk. It cannot protect you from a harmful program already running on
your PC.

### Import and export

- **Import bookmarks:** first export bookmarks to an HTML file from your other browser, then
  pick that file. Folders are not kept, and there is room for 1000 bookmarks.
- **Save my settings to a file:** writes `featherfall-settings.json` to your Downloads folder.
- **Load settings from a file:** reads such a file. Proxy, extensions and passwords are never
  saved or loaded this way. A file can switch protections off, so load only your own.

## Keys

| Keys | Does |
|---|---|
| Ctrl+T | New tab |
| Ctrl+W | Close tab |
| Ctrl+Shift+T | Reopen a closed tab (never a private one) |
| Ctrl+Shift+P | New private tab |
| Ctrl+Tab, Ctrl+Shift+Tab | Next tab, previous tab |
| Ctrl+1 to Ctrl+8 | Go to that tab |
| Ctrl+9 | Go to the last tab |
| Ctrl+L | Type an address |
| Ctrl+R or F5 | Reload |
| Ctrl+D | Bookmark this page |
| Ctrl+H | History |
| Ctrl+, | Settings |
| Ctrl+Shift+L | Fill in the saved login, or open your passwords |
| Ctrl+F | Find on the page (click the page first) |
| Ctrl and +, −, 0 | Zoom in, zoom out, normal size. Remembered for each site |
| Ctrl+M | Mute or unmute the tab |
| Ctrl+Shift+U | Video in a small window of its own (also in the menu) |
| Ctrl+Shift+S | Save a picture of the visible page to Downloads (also in the menu) |
| F11 | Full screen |
| Esc | Close the menu |

## If something goes wrong

A page that crashes shows **This page stopped working** with a Reload button. If the WebView2
Runtime is missing, a message offers Microsoft's download page. Starting Featherfall a second
time brings up the window already open.

## Where your things are kept

In `%LOCALAPPDATA%\Featherfall` on your PC. Close the browser and delete that folder to start
over. Downloads go to your normal Downloads folder.

## Updates

When a newer version has been released on GitHub, the menu button gets an orange dot and the
menu starts with **Update to …**. Choose it, then **Download and install**. Featherfall fetches
the installer, checks that it is the file the release names, closes, installs it and opens again
with your tabs. Private tabs are not opened again, and downloads have to finish first.

If you run `featherfall.exe` without having installed it, updating installs Featherfall (for
you only, no administrator rights needed) and starts that copy. It has the same settings and
bookmarks. Delete the old `featherfall.exe` yourself.

Nothing is installed unless you choose it. **Check for new versions** under Settings, About turns
the check off.
