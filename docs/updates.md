# Keeping the bundled Chromium up to date

Checked 2026-12-23.

Featherfall ships its own Chromium, so **Windows Update and Chrome do not patch
it**. If we do not release, users keep the holes.

## The pace

- Chrome ships a new version every
  [two weeks](https://developer.chrome.com/blog/chrome-two-week-release) since
  September 2026, plus security refreshes in between.
- CEF makes branches for even-numbered versions and supports a few at a time
  ([branches](https://chromiumembedded.github.io/cef/branches_and_building)).
- CEF lags. On the date above Chrome stable was 159 (159.0.8154.113), while the
  newest CEF stable builds were 158.0.8127.108 (3 December) and, on the
  longer-supported "extended" line, 156.0.8078.149 (Chrome extended: 156.0.8078.159).

A higher version number does not always mean more fixes. Once Chrome moves past
158, the extended line keeps getting backported fixes. Look at the build dates and
Chrome's [release notes](https://chromereleases.googleblog.com/).

## Manual workflow

Run weekly, and whenever Chrome announces a fix for an exploited bug:

```
python3 tools/cef_version.py
```

Exit code 0: up to date. 1: newer CEF available (or none pinned yet). 2: check failed.
It reads the CEF version from `Cargo.lock`
(the part after `+`, e.g. `cef 158.1.1+158.0.7`); `--current 158.0.7` overrides it,
`--platform` picks another platform than `windows64`.

If something newer exists:

1. Set the matching [`cef` crate](https://crates.io/crates/cef) version in
   `Cargo.toml`, then `cargo update -p cef`. The crate can lag CEF by some days.
2. Build, then test: start, browse, ad blocker, private window, extensions, video.
3. Release the whole CEF file set together (never mix files from two versions).
4. Say the new Chromium version in the release notes.

## Still missing

Featherfall has no auto-updater, so a new release only helps people who download
it. At minimum it should check the latest GitHub release and tell the user. A real
updater must verify a signature before installing anything.
