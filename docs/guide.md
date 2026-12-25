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
- **Planets** are your shortcuts. Click one to open the site. Up to 9.
- **Add** (the small planet with +): type a site, like `reddit.com`, and press Enter.
- **Delete a shortcut:** move the mouse over its planet and click the ×.
- **Move a shortcut:** drag its planet onto another one's place. **Right-click** a planet to
  rename or reorder.
- **Bottom bar:** back, reload, forward, the shield (how many things were blocked on the page),
  the memory in use, and the menu button (three lines).

## On a web page

![The bar above a page](img/page.jpg)

(The page itself is empty in this picture. The web page floats in the sky below the bar; the
**Corners** choice under Customise sets how round it is.)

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
  are offered. Use the arrow keys and Enter, or click one. Nothing you type is sent anywhere to
  make these offers.
- **☆** bookmarks the page. ★ means it is bookmarked; click again to remove it.
- The **shield** counts blocked requests. Click it to turn the blocker off or on for this site;
  it turns red and dashed when off.
- The number beside the chip is memory in use.

## The menu (☰)

![The menu](img/menu.jpg)

| Row | What it does |
|---|---|
| New private tab | Opens a tab that keeps no history and is not reopened later |
| Ad and tracker blocker | Turns blocking on or off everywhere |
| Theme | Picks the sky |
| Customise | Colours, corners, planet size, stars, clock |
| Privacy | Privacy switches |
| Settings | Search engine, sleeping, looks, memory, proxy |
| Extensions | Runs your own unpacked extensions |
| Background picture | Uses a picture of yours |
| Bookmarks, History, Downloads | Your lists |
| Memory | Memory in use now |

Press Esc or click outside to close the menu.

### Theme

![Themes](img/theme.jpg)

Starry night, Aurora, Moonlit sea, Sunset, Fireflies and Cherry blossom. **Your own colours**
lets you pick the sky and bar colours; very light ones are darkened so text stays readable.

### Customise

![Customise](img/customise.jpg) ![Arrange shortcuts](img/shortcuts.jpg)

| Row | What it does |
|---|---|
| Highlight colour | Your own accent colour; **Use the theme's colour** takes it back |
| Corners | From square to fully round |
| Planet size | 70% to 130% |
| Stars, Shooting star | Turn them off or on. Without the shooting star pages open at once |
| Clock | A clock on the home sky (off to start with) |
| Arrange shortcuts | Rename a planet (leave empty for the usual name) or move it earlier or later |

### Privacy

![Privacy](img/privacy.jpg)

| Switch | What it does |
|---|---|
| Ad and tracker blocker | Blocks ads and trackers |
| Block on this site | Shown on a page. Turn **Off** if a site breaks; the page reloads |
| Hide cookie pop-ups | Hides many cookie boxes |
| Ask sites not to track me | Asks sites not to track you. They may ignore it |
| Refuse camera, microphone, location, notifications | Says no to these requests |
| Strict tracking protection | The engine's own tracker blocking, even with the blocker off. Turn it off if a site breaks |
| Cut tracking off links | Removes things like `utm_…` and `fbclid` |
| Forget everything on close | Wipes cookies, cache, history, site icons and zoom when you close. Bookmarks stay |
| Clear browsing data now | Wipes them now |

No browser setting makes you invisible. Sites still see your internet address unless you use a
proxy.

### Settings

![Settings](img/settings.jpg)

| Setting | What it does |
|---|---|
| Search with | DuckDuckGo, Brave Search, Startpage, Google or Bing |
| Sleep unused tabs | After 30 seconds, 1 minute, 5 minutes, or never |
| Close sleeping tabs | After 1, 5 or 20 minutes, 1 hour, or never |
| Animations | Off stops the moving things |
| Dark mode on websites | On to start with: websites that have a dark look show it, the others stay as they are. A dark page can take more memory (YouTube about 40 MB). Darken bright websites (below) forces the rest |
| Tabs share processes | Off to start with. On, tabs of one site share a few processes: less memory while many tabs are awake, more once they sleep |
| Reopen tabs next time | Opens your tabs again at the next start (not private ones) |
| Proxy | Sends traffic through the proxy you type below, as `host:port` or `socks5://host:port`. It cannot be turned on without an address |
| Import and export | See below |

**Tabs share processes** and the proxy settings work after you close and start the browser again.

### Import and export

![Import and export](img/move.jpg)

- **Import bookmarks:** first export bookmarks to an HTML file from your other browser, then
  pick that file. Folders are not kept, and there is room for 1000 bookmarks.
- **Save my settings to a file:** writes `featherfall-settings.json` to your Downloads folder.
- **Load settings from a file:** reads such a file. Proxy and extensions are never saved or
  loaded this way. A file can switch protections off, so load only your own.

### Extensions

![Extensions](img/extensions.jpg)

Press **Open extensions folder**, put each unpacked extension in its own folder there, turn on
**Run extensions**, and restart. There is no store. Extensions that need a toolbar button may not
work. Only add extensions you trust: they can read the pages you visit.

### Background picture

![Background picture](img/picture.jpg)

**Choose a picture** sets it behind the sky. **Remove picture** brings the sky back.

### Bookmarks and History

![Bookmarks](img/bookmarks.jpg) ![History](img/history.jpg)

Type to search. Click a line to open it, or × to remove it. History also has **Clear history**.
Private tabs are never written to history.

### Downloads

![Downloads](img/downloads.jpg)

Lists what you downloaded since the browser started. You can pause, resume, cancel, open a file,
show it in its folder, clear the list, or open your Downloads folder. Nothing opens by itself.
Closing the whole browser stops downloads that are still running.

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

Nothing is installed unless you choose it. **Check for new versions** under Settings turns the
check off.

## Groups, split screen and other extras

All of these are in the menu (☰).

| Entry | What it does |
|---|---|
| Tab group | Gives the current tab a colour and a name. Tabs of one colour stand together. Groups are forgotten when the browser closes |
| Split screen | Shows another open tab beside this one. "Close split screen" ends it |
| Reader view | Only the article's text. Choose it again to leave |
| Video speed | Faster, slower or normal. Videos embedded from other sites are not reached |
| QR code for this page | Point a phone camera at it |

Under **Settings**: tabs down the side, darken bright websites (after a restart), check for new
versions, and language (English or Hungarian).

