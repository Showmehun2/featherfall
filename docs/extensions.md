# Extensions (including Bitwarden) in WebView2

Checked 2026-12-23. **Nothing here has been run in Featherfall yet.** Bitwarden is untested.

## How to add one

1. Get the extension **unpacked**: a folder with `manifest.json` directly inside it.
2. Put that folder in `%LOCALAPPDATA%\Featherfall\extensions`, one folder per extension. Folder
   names must not start with `_`.
3. Turn on **Run extensions** in the settings (it is off to start with) and restart Featherfall.

There is no store and no installing from a `.crx` file. Add only extensions you trust: an
extension can read what you do on the pages it is allowed on.

## Limits

From Microsoft's reference for
[`ICoreWebView2Profile7`](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2profile7):

- **No toolbar icon, badge or popup.** Extensions that have them "can be loaded and used but
  will have missing UI entry points", because WebView2 has no browser toolbar.
- Only unpacked extensions from a folder on your PC can be added.
- An installed extension is remembered in the browser profile. Its files are not copied, and
  changing them makes the engine remove it (adding it again at the next start reinstalls it).

Also:

- **No automatic updates.** A folder stays at the version you downloaded.
- WebView2 leaves extensions off unless the program asks for them
  ([Microsoft](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/browser-features));
  Featherfall asks only when **Run extensions** is on.
- Featherfall loads them through [wry](https://github.com/tauri-apps/wry), which does not report
  a failed load. If one does nothing, check that `manifest.json` is where step 1 says.

## Bitwarden

Because there is no popup, do not count on it: the popup is where you normally sign in and reach
your vault. Whether sign-in can be done by opening the extension's page in a tab, and whether
filling works, is untested. Biometric unlock through the desktop app will probably not work (our
inference). Until it has been tested, use the Bitwarden desktop app or web vault and copy what
you need.
