# Using less RAM

## On Windows, with WebView2

Measured on 25 December 2026 on a GitHub Windows build machine with
`tools/ram/windows.js` (run it from the Actions tab, "Memory"): five Wikipedia tabs, four of
them asleep, three runs each, private working set.

The size of the page in front varies a lot between runs (100 to 200 MB), so for switches the
table gives the steady part: every process that is not showing a web page.

| switch | steady part | verdict |
|---|---|---|
| what Featherfall used already | 75 MB | |
| network service inside the browser process | 71 MB | not used: 4 MB, and a fault there would then end the browser |
| graphics inside the browser process | 72 MB | not used: the graphics driver would sit in the main process |
| no spare renderer | 76 MB | nothing to remove: the process limit already leaves none |
| one raster thread | 76 MB | nothing |
| smaller script heap | 75 MB | nothing |
| low-end device mode | 75 MB | nothing |
| one renderer for all pages | total +20% | worse: sleeping tabs share the shown tab's process and keep their memory |
| one process per site | total +20% | worse, for the same reason (all five tabs were one site) |

**No new switch is used.** What saves memory is what the browser does with tabs and windows
nobody looks at.

### Version 0.2.0 against 0.3.0

Same machine, same five tabs, medians of three runs. "Held" is everything the processes have
asked Windows to keep, wherever it is now (memory, compressed or disk).

| five tabs | 0.2.0 | 0.3.0 | 0.2.0 held | 0.3.0 held |
|---|---|---|---|---|
| just opened, all awake | 402 MB | 473 MB | 483 MB | 581 MB |
| four asleep | 253 MB | 215 MB | 435 MB | 496 MB |
| four asleep for 5 minutes (0.3.0 has closed them) | 253 MB | 206 MB | 435 MB | 258 MB |
| window minimized | 230 MB | 113 MB | 429 MB | 490 MB |

The five minute row of 0.3.0 was measured with the wait set to 40 seconds. 0.2.0 closed
sleeping tabs after 20 minutes.

What changed:

- **Tabs no longer share processes.** A sleeping tab that shares one with the page in front
  cannot give its memory back. The price is more memory while tabs are still awake, and more
  held while they sleep. The old behaviour is under Settings, "Tabs share processes": with it,
  four asleep took 271 MB.
- **A sleeping tab is closed after 5 minutes**, or at once when the computer is nearly out of
  memory. It loads again when picked, and its Back history is gone. Tabs with typed text or a
  long video part of the way are kept.
- **A minimized window** hands memory back, and after 30 seconds the page in front and the
  browser's own page sleep too. Windows fetches it again on return.

### Tabs just left (0.4.0)

Tabs out of sight were already told to use little memory as they were hidden, yet five
just-opened tabs took 482 MB: a page still loading fills its memory again. Tried with
`ram.yml` on 25 December, five tabs with four hidden, medians of three runs, measured at 25
seconds (awake) and 75 seconds (asleep):

| way | Wikipedia | busy sites | Wikipedia asleep | busy asleep |
|---|---|---|---|---|
| as 0.3.0 | 482 MB | 737 MB | 214 MB | 213 MB |
| say "low" anew after 5 s | 256 MB | 670 MB | 219 MB | 219 MB |
| suspend and resume after 5 s | 418 MB | 760 MB | 210 MB | 214 MB |
| sleep after 5 s instead of 30 | 412 MB | 520 MB | 321 MB | 366 MB |

"Busy sites" are the front pages of YouTube, Instagram, TikTok and Roblox and one Wikipedia
article. A build machine may be shown other pages than your PC (sign-in walls, checks), so
read those as "heavy pages", not as exact figures.

0.4.0 says "low" anew after 5 and after 15 seconds. The tab in front is left alone: taking its
memory would only make the number smaller while you look, and make scrolling stutter. What a
hidden tab gives back is moved out of memory, mostly into Windows' compressed store: what the
tabs *hold* stays much the same until they sleep or are closed.

### Version 0.3.0 against 0.4.0

Same machine, five tabs with four hidden, medians of three runs, private working set (held in
brackets):

| when | five Wikipedia tabs 0.3.0 | 0.4.0 | five heavy pages 0.3.0 | 0.4.0 |
|---|---|---|---|---|
| just opened (25 s) | 468 MB (579) | 225 MB (574) | 773 MB (900) | 444 MB (940) |
| asleep (75 s) | 212 MB (495) | 212 MB (491) | 219 MB (735) | 236 MB (764) |
| window minimized | 110 MB (490) | 113 MB (485) | 118 MB (731) | 123 MB (759) |
| just brought back | 144 MB (498) | 148 MB (494) | 149 MB (740) | 151 MB (759) |

Only the first row got better, which is what was changed. The held numbers did not go down;
on the heavy pages they read 30 to 40 MB higher. The heavy pages also differ a lot from run to
run (397 to 521 MB for 0.4.0 in the first row).

### What the night look costs (0.4.0)

Same machine, five tabs with four hidden, medians of three runs, each run starting with another
of the three programs. Private working set (held in brackets).

| five heavy pages | before the look | with it | with it, dark websites off |
|---|---|---|---|
| just opened | 444 MB (946) | 495 MB (983) | 511 MB (919) |
| asleep | 237 MB (769) | 220 MB (816) | 228 MB (758) |
| window minimized | 121 MB (761) | 118 MB (810) | 119 MB (752) |
| just brought back | 152 MB (767) | 149 MB (819) | 151 MB (760) |

- The five Wikipedia tabs showed no difference beyond the usual spread between runs.
- The look itself costs nothing measurable.
- Asking websites for their dark look added 50 to 60 MB of held memory on the heavy pages.
- With the YouTube front page in front, the Windows build read 322 and 329 MB with the look
  and 279 and 282 MB before it: dark YouTube seems to take about 40 MB more. These are single
  readings, not a controlled comparison.

## Research for a CEF browser

> Research from when a CEF engine was being considered. Featherfall uses WebView2.

Measured on 23 December 2026. Short version:

1. **Keep the ad blocker on.** 43% less memory with six ordinary pages open.
2. **Throw away tabs nobody looks at** (close the CEF browser, keep the address).
   Closing five of six tabs gave back 43% (62% with the blocker off).
3. **Switches matter little** once the blocker is on: at most about 7%.
4. **Do not turn Site Isolation off.** With the blocker on it saved 2%.
5. Freezing a tab, or telling Chromium memory is short, saves almost nothing.

## How it was measured

`tools/ram/measure.js` starts Chromium (159, headless, the one in this Playwright
image, not CEF), opens two Wikipedia articles, Hacker News, BBC News, The Verge
and MDN, scrolls each, waits 15 s and adds up the PSS of every process (shared
memory is counted once). Variants take turns, a fresh profile each time.
`tools/ram/lifecycle.js` does the tab tests. Raw numbers: `tools/ram/results/`.

    node tools/ram/measure.js --runs 5 --block
    node tools/ram/lifecycle.js --runs 4 --block

Limits of these numbers:

- Linux, headless, graphics done in software. Windows with a real GPU and a
  window will show other totals. Check again on the real app.
- The blocker here is a stand-in: a small proxy refusing the plain `||domain^`
  rules of EasyList and EasyPrivacy. The real engine blocks more, and its own
  memory (it lives in the app's process) is not in these totals.
- Live pages and ads change from run to run. With the blocker on, the same
  setup varied by about 6% either way, so smaller differences mean nothing.

## Six pages, blocker on (5 runs each)

| variant | median MB | range | against baseline | renderers |
|---|---|---|---|---|
| baseline | 1008 | 937–1066 | | 14 |
| `--js-flags=--lite-mode` | 935 | 932–953 | -7% | 14 |
| `--enable-low-end-device-mode` | 939 | 892–951 | -7% | 12 |
| combined (below) | 940 | 928–953 | -7% | 12 |
| `--renderer-process-limit=1` | 942 | 934–1000 | -7% | 11 |
| `--js-flags=--optimize-for-size` | 969 | 954–974 | -4% | 14 |
| `--process-per-site` | 969 | 961–1005 | -4% | 13 |
| Site Isolation off | 984 | 932–1016 | -2% | 8 |
| `--in-process-gpu` | 991 | 929–1016 | -2% | 14 |
| `--js-flags=--max-semi-space-size=1` | 995 | 976–1043 | -1% | 14 |
| no back/forward cache, spare renderer, prerender | 997 | 938–1010 | -1% | 12 |
| `--renderer-process-limit=4` | 1001 | 997–1024 | -1% | 12 |
| background networking, sync etc. off | 1027 | 992–1059 | +2% | 14 |

"combined" = `--renderer-process-limit=4`, `--js-flags=--optimize-for-size` and
`--disable-features=SpareRendererForSitePerProcess`.

## Six pages, blocker off (3 runs each)

| variant | median MB | range | against baseline | renderers |
|---|---|---|---|---|
| baseline | 1825 | 1777–1840 | | 51 |
| **blocker on** | 1033 | 994–1049 | **-43%** | 14 |
| Site Isolation off | 1386 | 1365–1421 | -24% | 8 |
| `--js-flags=--lite-mode` | 1599 | 1558–1606 | -12% | 50 |
| combined | 1669 | 1476–1704 | -9% | 49 |
| `--js-flags=--optimize-for-size` | 1690 | 1625–1771 | -7% | 51 |
| `--renderer-process-limit=1` | 1719 | 1632–1775 | -6% | 47 |
| `--process-per-site` | 1773 | 1701–1835 | -3% | 49 |
| `--renderer-process-limit=4` | 1833 | 1725–1843 | 0% | 47 |

The ads are what make 51 renderer processes out of 6 pages: every ad frame from
another site gets its own process. Block them and Site Isolation costs little.

## Tabs you are not looking at

Six tabs open, then something done to the five hidden ones, measured 60 s later.

| done to 5 hidden tabs | blocker on (4 runs) | blocker off (3 runs) |
|---|---|---|
| freeze (`Page.setWebLifecycleState`) | -3% | -1% |
| memory pressure (`Memory.simulatePressureNotification`) | -6% | -4% |
| close them (discard) | **-43%** (1035 → 591 MB) | **-62%** (1841 → 722 MB) |

Memory does not come back at once: 15 s after closing, the saving with the
blocker on was only 16%, because renderer processes linger. Do not show the user
a "saved" number right after discarding.

A frozen tab stops running scripts (good for CPU and battery) but keeps its
memory. So "sleep after 30 seconds" saves CPU; only discarding saves RAM.

## What to do in Featherfall

**Blocker.** Cancel blocked requests in
`CefResourceRequestHandler::OnBeforeResourceLoad`. Build the engine once and
share it between tabs. Use a current `adblock` crate: Brave reports its move to
FlatBuffers cut the engine's memory by 75%, about 45 MB
([Brave](https://brave.com/privacy-updates/36-adblock-memory-reduction)).

**Discarding.** CEF's browser header has no discard call, so discard means
`CloseBrowser(true)` and making a new browser from the saved address when the
tab is picked again. That is stronger than hiding it and simple. The cost: the
page reloads, and typed form text, scroll position and in-page state are lost.
Skip tabs that play sound, record, download or have unsent form text. 20 minutes
is already much sooner than Chromium's Memory Saver, which waits 2, 4 or 6 hours
by strength
([source](https://github.com/chromium/chromium/blob/main/chrome/browser/performance_manager/policies/memory_saver_mode_policy.cc)).
Brave's Memory Saver is that Chromium feature
([Brave help](https://support.brave.app/hc/en-us/articles/13383683902733-How-do-I-use-the-Memory-and-Energy-Saver-features-in-Brave)).
A "use less memory" setting can shorten the wait to 5 minutes.

**Cache.** Give normal windows a `cache_path`. CEF keeps the cache in memory
when it is empty
([cef_types.h](https://github.com/chromiumembedded/cef/blob/master/include/internal/cef_types.h)),
which is right for private windows and wasteful elsewhere. Not measured.
`--disk-cache-size` limits disk space; do not expect it to save RAM.

**Switches**, added in `CefApp::OnBeforeCommandLineProcessing` when
`process_type` is empty.

Default: **no memory switches.** Chromium's defaults are within a few percent of
the best safe setup.

With "Use less memory" on:

    --js-flags=--optimize-for-size
    --renderer-process-limit=4

Expect about 4–7%, partly inside the noise, and somewhat slower JavaScript in
exchange (not measured). The process limit alone did next to nothing here; it
only makes tabs of the same site share processes, so one hung tab can then take
others with it. The limit is soft: Site Isolation still gets a new process for
each new site
([process model](https://chromium.googlesource.com/chromium/src/+/main/docs/process_model_and_site_isolation.md)).

The Edge-only names in the old list (`msWebOOUI`, `msPdfOOUI`) do nothing in CEF.
`--no-pings` and `--disable-domain-reliability` are privacy switches, not memory
ones (Brave also sets the second one itself).

## What not to do

| idea | saves | why not |
|---|---|---|
| Site Isolation off (`--disable-site-isolation-trials`, `--disable-features=IsolateOrigins,site-per-process`) | 2% with blocker, 24% without | One bad page can then read other sites' data from the shared process, through Spectre or a renderer bug. |
| `--js-flags=--lite-mode` or `--jitless` | 7–12% | **Removes WebAssembly** (checked: `typeof WebAssembly` becomes `undefined`) and made a test loop 7 times slower. Sites break. |
| `--single-process` | not measured | No sandbox, any crash kills the browser; Chromium calls it unsafe. |
| `--in-process-gpu` | nothing | Puts the graphics driver inside the main, unsandboxed process. |
| `--enable-low-end-device-mode` | 7% with blocker | Changes many things at once for weak phones; its effect on desktop quality was not checked. |
| `--disable-component-update` | not worth it | Stops security lists and parts from updating. |
| `--disable-background-networking` | nothing measurable | Keep only for privacy, and check that certificate and safety updates still arrive. |
| Turning off SmartScreen or Safe Browsing | not measured | Loses phishing protection. |

Google put Site Isolation's cost at 10–13% more memory in 2018
([Google](https://security.googleblog.com/2018/07/mitigating-spectre-with-site-isolation.html)).
It was higher here without a blocker, because of the many ad frames.

`--lite-mode` turns on `--jitless`
([V8 flags](https://github.com/v8/v8/blob/main/src/flags/flag-definitions.h),
[V8 on JIT-less](https://v8.dev/blog/jitless)).

## Not checked

CEF itself, Windows, real GPU, video pages (YouTube), games (Roblox), long
sessions, speed cost of `--optimize-for-size`, the real adblock engine's own
memory.

## Added after 0.6.0

Both were taken from reading Madify's public source (MIT), where the same is done:

- Five seconds after a page loads, its script memory is swept (`HeapProfiler.collectGarbage`).
- At most 60 MB of fetched video and 6 MB of sound are kept in memory, instead of 150 MB and more.

Neither has been measured here.
