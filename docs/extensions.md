# Chrome extensions (including Bitwarden) in CEF

Checked 2026-12-23. **Nothing here has been run in Featherfall yet.** Bitwarden in
CEF is untested by us, and we found no first-hand report either way.

## What is true

- Extensions need CEF's **Chrome style**. The old Alloy extension API
  (`LoadExtension`) is gone, and Alloy style gets no new extension APIs
  ([CEF #1947](https://github.com/chromiumembedded/cef/issues/1947),
  [CEF #3859](https://github.com/chromiumembedded/cef/issues/3859)).
- The `--load-extension=DIR1,DIR2` switch loads unpacked extensions. Google Chrome
  ignores it since version 137, but the Chromium source blocks it only in
  Google-branded builds
  ([source](https://chromium.googlesource.com/chromium/src/+/refs/heads/main/chrome/browser/extensions/extension_service.cc),
  [announcement](https://groups.google.com/a/chromium.org/g/chromium-extensions/c/1-g8EFx2BBY/m/S0ET5wPjCAAJ)).
  CEF is not Google-branded, so it should work. Google could remove the switch later.
- `chrome://extensions` with Developer mode > Load unpacked is the manual route.

## Plan for Featherfall

1. Keep one folder per extension in the profile, e.g. `extensions/bitwarden/`.
2. At startup add `--load-extension=<folders, comma separated>`
   (CEF's `on_before_command_line_processing`). Changes need a restart.
3. Featherfall draws its own toolbar, so there is no Chrome extension button. Open
   the extension's popup page (`chrome-extension://<id>/...`, path taken from its
   `manifest.json`) in a tab or small window.

## Bitwarden

Get the Chrome build from [bitwarden/clients releases](https://github.com/bitwarden/clients/releases)
or [build it](https://contributing.bitwarden.com/getting-started/clients/browser)
(Manifest V3), unzip it, and load the folder.

To test, in this order: popup opens; login works; vault is still there after a
restart; autofill on a real login page; inline menu; keyboard shortcut; lock timeout.

Expected risks (our inference, not tested):

- **No automatic updates.** An unpacked extension stays at the version you
  downloaded. For a password manager this matters: Featherfall must check for and
  install new releases, or tell the user to.
- Biometric unlock through the desktop app will probably not work (native
  messaging is registered per browser).
- The extension ID of an unpacked folder can depend on its path, so do not
  hard-code it or move the folder.
- Popup and toolbar behaviour in CEF has rough edges, e.g. a
  [popup delay](https://github.com/chromiumembedded/cef/issues/4350).

Until the test list passes, do not tell users Bitwarden is supported.
