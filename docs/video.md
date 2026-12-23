# Video: H.264, AAC and DRM in CEF

Checked 2026-12-23. This is not legal advice. Nothing here was play-tested.

## Today

The official CEF builds do **not** include H.264 or AAC; Chromium limits those to
Google Chrome or builds that enable them
([Chromium](https://www.chromium.org/audio-video/),
[CEF #3559](https://github.com/chromiumembedded/cef/issues/3559)).
VP8, VP9, AV1 and Opus work. So YouTube should play; sites or videos that only
offer H.264/AAC (likely much of Twitch, TikTok, Instagram and many embedded
players) will not.

## Options

| Option | Cost and effort | Catch |
|---|---|---|
| Ship the official build | Free, none | Those videos do not play |
| Build CEF with `proprietary_codecs=true ffmpeg_branding=Chrome` | Hours on a large machine, repeated for **every** security update | Patent licences are your responsibility |
| Build so that only the operating system decodes (Windows Media Foundation) | Same build burden | Possible per [CEF #3559](https://github.com/chromiumembedded/cef/issues/3559); not verified by us. Whether it removes the licence duty is a legal question |
| "Open in Edge/another player" button for pages that fail | Small | Not inside Featherfall |

## Licensing, honestly

Google's licences for Chrome do not cover your own Chromium build. The fact that
CEF is free and open source does not license the patents.

- **H.264 (AVC), Via LA:** the published schedule charges $0 per unit for the first
  100,000 units a year per legal entity, then $0.20, then $0.10 above 5 million
  ([Via LA](https://via-la.com/licensing-programs/avc-h-264/)). A $0 rate is still
  a licence you have to sign.
- **AAC, Via LA (separate):** per-unit fees start at $0.98 with no free tier shown,
  plus an initial fee of $15,000, or $1,000 for companies with at most 15 staff and
  under $1M revenue ([Via LA](https://via-la.com/licensing-programs/aac/)).
- **OpenH264:** Cisco's patent cover applies to Cisco's own binary, not to a copy
  compiled inside your CEF build. It does nothing for AAC.

A public download of a codec-enabled Featherfall without these licences is a patent
risk for whoever publishes it. **Recommendation:** ship the official build and say
in the README which videos will not play. Ask a lawyer before shipping codecs.

## DRM (Netflix, Disney+, Spotify and similar)

These need Google's Widevine module. CEF's Chrome style can download it through
Chromium's component updater, so do not pass `--disable-component-update`
([CEF #3149](https://github.com/chromiumembedded/cef/issues/3149); untested here).

Having the module is not enough. On Windows and macOS most services also require
**VMP signing**, which proves the app is approved. castLabs' free signing service
is built for [its own Electron builds](https://castlabs.com/security/widevine-certification/);
for a custom CEF app expect to need a Widevine licence agreement or a paid
[castLabs partner](https://castlabs.com/partners/google-widevine/) engagement.
We found no public price. They also normally require H.264/AAC.

**Recommendation:** treat Netflix-class streaming as unsupported.
