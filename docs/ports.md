# macOS and Linux

Featherfall runs on Windows only. This is what a port would take. It comes from reading the
sources of wry 0.58.2 and its WebKit bindings and Apple's and WebKitGTK's documentation.
**Nothing here has been built or tried.**

On the other systems the engine is WebKit (Safari's), not Chromium. A port is a second engine,
not a recompile: some sites will behave differently, and each needs testing.

## What carries over

- The browser's own page (`ui/index.html`), settings, shortcuts and the other parts that need
  no window. They already build and test on Linux.
- wry and tao run on both: child web views, private (incognito) views, navigation, new-window
  and download handlers.

What must be written again: everything in `src/win*.rs`, and the Windows-only calls in
`src/app.rs` (browser switches, extensions, window icon, data folder, opening folders).

## What is lost or weaker

| Feature | macOS (WKWebView) | Linux (WebKitGTK) |
|---|---|---|
| Ad and tracker blocking | Rule lists only | Rule lists only |
| Blocked count on the shield | No | Probably no |
| H.264 video, AAC sound | Yes | Depends on the PC's GStreamer plugins |
| Sleeping tabs | macOS 14+ can suspend | No suspend found; close the view instead |
| Memory number | Hard | Possible |
| Proxy | macOS 14+, HTTP or SOCKS5 | HTTP or SOCKS5 |
| Our extensions folder | No | No |

- **Blocking.** There is no hook that shows each request, as on Windows. Both take a
  [JSON list of rules](https://webkit.org/blog/3476/content-blockers-first-look/) that WebKit
  applies itself (`WKContentRuleList`,
  [`UserContentFilterStore`](https://webkitgtk.org/reference/webkit2gtk/stable/class.UserContentFilterStore.html)).
  adblock-rust can write that format (its `content-blocking` feature, on a filter set made in
  debug mode). Not every filter can be expressed: expect no redirect stand-ins and no removal of
  tracking parameters from requests. WebKit also limits the size of a list, so big lists may
  need splitting.
- **Request headers.** `DNT` and `Sec-GPC` cannot be added to every request. The page script
  that says the same still works.
- **Sleeping.** Apple's
  [`inactiveSchedulingPolicy`](https://developer.apple.com/documentation/webkit/wkpreferences/inactiveschedulingpolicy-swift.property)
  suspends only a view that is not in a window, so a sleeping tab must be taken out of it, not
  just hidden. On Linux, dropping the view frees memory but the page loads again, and typed
  text is lost.
- **Memory number.** Linux can add up the browser's child processes from `/proc`. On macOS the
  web processes are not our children; finding them may need private Apple calls.
- **Extensions.** On Linux, wry's extensions folder takes native WebKit plug-ins, not browser
  extensions. wry offers none on macOS.
- **Linux windows.** Child views work on X11 only. For Wayland the window must instead be built
  from GTK containers (`build_gtk`), with the page views placed over our own page by GTK.

Not checked: whether each keyboard shortcut, find, zoom, mute, icons and permission refusal
have an equal on both. Plan for each to need its own code.

## Steps

1. Put everything engine-specific behind one small interface (`src/engine/windows.rs` first).
   Windows must behave exactly as before.
2. **Linux first**, X11 only: window, our page, tabs, navigation, private tabs, downloads. It
   can be tried in CI under a virtual screen.
3. Blocking: turn the lists into rule lists, cache the compiled result, test on real pages.
   Show "on" instead of a count.
4. Sleeping (close and reload), memory number, keys, proxy. Then Wayland.
5. **macOS** on the same interface, macOS 14 or newer. A download others can open without
   warnings needs an Apple developer account (paid) for signing and notarising.
6. Add manual build workflows for both, and say in the README what each system lacks.

Linux is the cheaper start; macOS also needs a Mac to try it on.
