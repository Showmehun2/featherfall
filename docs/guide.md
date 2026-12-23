# How to use Featherfall

The pictures come from the browser's screens running in a test stand-in, so sizes, numbers and
addresses in them are examples. Featherfall is young: much of it has had little testing on a
real PC.

## The home sky

![The home sky](img/home.jpg)

- **The cloud** (“Where to?”): type an address or some words, then press Enter. Words are sent
  to your search engine. A shooting star flies through, then the page opens.
- **Planets** are your shortcuts. Click one to open the site. Up to 9.
- **Add** (the small planet with +): type a site, like `reddit.com`, and press Enter.
- **Delete a shortcut:** move the mouse over its planet and click the ×.
- **Bottom bar:** back, reload, forward, the shield (how many things were blocked on the page),
  the memory in use, and ••• (the menu).

## On a web page

![The bar above a page](img/page.jpg)

(The page itself is empty in this picture.)

- **Tabs** are at the top. Click a tab to show it, × or the middle mouse button to close it,
  + for a new one. Up to 12.
- A **moon** on a tab means it is asleep to save memory. Click it to wake it.
- 🕶 means a private tab. 🔊 means the tab plays sound: click it to mute or unmute.
- **Back, Reload, Forward**, and **Home** (back to the sky).
- **Address bar:** type an address or a search. While you type, matching bookmarks and history
  are offered. Use the arrow keys and Enter, or click one. Nothing you type is sent anywhere to
  make these offers.
- **☆** bookmarks the page. ★ means it is bookmarked; click again to remove it.
- The **shield** counts blocked requests. The number beside the chip is memory in use.

## The menu (•••)

![The menu](img/menu.jpg)

| Row | What it does |
|---|---|
| New private tab | Opens a tab that keeps no history and is not reopened later |
| Ad and tracker blocker | Turns blocking on or off everywhere |
| Theme | Picks the sky |
| Privacy | Privacy switches |
| Settings | Search engine, sleeping, looks, memory, proxy |
| Extensions | Runs your own unpacked extensions |
| Background picture | Uses a picture of yours |
| Bookmarks, History, Downloads | Your lists |
| Memory | Memory in use now |

Press Esc or click outside to close the menu.

### Theme

![Themes](img/theme.jpg)

Starry night, Aurora, Moonlit sea, Sunset, Fireflies and Cherry blossom.

### Privacy

![Privacy](img/privacy.jpg)

| Switch | What it does |
|---|---|
| Ad and tracker blocker | Blocks ads and trackers |
| Block on this site | Shown on a page. Turn **Off** if a site breaks; the page reloads |
| Hide cookie pop-ups | Hides many cookie boxes |
| Say "do not track me" | Asks sites not to track you. They may ignore it |
| Refuse camera, microphone, location, notices | Says no to these requests |
| Cut tracking off links | Removes things like `utm_…` and `fbclid` |
| Forget everything on close | Wipes cookies, cache and history when you close. Bookmarks stay |
| Clear browsing data now | Wipes them now |

No browser setting makes you invisible. Sites still see your internet address unless you use a
proxy.

### Settings

![Settings](img/settings.jpg)

| Setting | What it does |
|---|---|
| Search with | DuckDuckGo, Brave Search, Startpage, Google or Bing |
| Sleep unused tabs | After 30 seconds, 1 minute, 5 minutes, or never |
| Round buttons | Off makes corners square |
| Animations | Off stops the moving things |
| Use less memory | Lets pages share fewer processes |
| Reopen tabs next time | Opens your tabs again at the next start (not private ones) |
| Proxy | Sends traffic through the proxy you type below, as `host:port` or `socks5://host:port` |

**Use less memory** and the proxy settings work after you close and start the browser again.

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

## Where your things are kept

In `%LOCALAPPDATA%\Featherfall` on your PC. Close the browser and delete that folder to start
over. Downloads go to your normal Downloads folder.
