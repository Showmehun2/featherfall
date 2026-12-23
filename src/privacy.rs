//! What makes a Chromium (CEF) browser private: the command line switches and preferences
//! that turn off Google services (most of those Brave removes) and tighten privacy. Nothing
//! here depends on the engine's library; the window hands these to CEF.
//!
//! Names were checked against the Chromium source at tag 158.0.8127.108.
//!
//! Left alone on purpose, because turning them off would weaken security: Safe Browsing
//! (only its extra reporting is off), component updates (they bring the list of revoked
//! certificates) and `--disable-background-networking` (it also stops Safe Browsing
//! updates).

// Nothing calls this until the CEF window does.
#![allow(dead_code)]

/// What of the user's settings changes the switches and preferences.
#[derive(Clone, Copy, Default)]
pub struct Options {
    pub do_not_track: bool,
    pub proxy_on: bool,
}

/// A preference's value.
#[derive(Debug, PartialEq)]
pub enum Pref {
    Bool(bool),
    Int(i32),
    Text(&'static str),
}

/// Chromium features that are turned off. Chromium heeds only the last `--disable-features`
/// it is given, so a window with features of its own must join them to these.
pub const OFF_FEATURES: [&str; 6] = [
    // Ad topics worked out from the history.
    "BrowsingTopics",
    // Downloads hints about pages from Google.
    "OptimizationHints",
    // Sends the shapes of forms to Google.
    "AutofillServerCommunication",
    // Looks for cast devices on the network.
    "MediaRouter",
    // Sends screenshots to Google Lens.
    "LensOverlay",
    // Gemini in the browser.
    "Glic",
];

/// Which of its addresses a page may learn through WebRTC. With a proxy, nothing may go
/// around it (calls then need a server in the middle); without one, local and VPN-hidden
/// addresses stay hidden.
fn webrtc_policy(options: Options) -> &'static str {
    if options.proxy_on {
        "disable_non_proxied_udp"
    } else {
        "default_public_interface_only"
    }
}

/// Switches for the command line, named without the leading dashes, as CEF takes them.
pub fn switches(options: Options) -> Vec<(&'static str, Option<String>)> {
    vec![
        ("disable-sync", None),
        ("disable-domain-reliability", None),
        ("no-pings", None),
        ("no-first-run", None),
        ("no-default-browser-check", None),
        (
            "force-webrtc-ip-handling-policy",
            Some(webrtc_policy(options).into()),
        ),
        ("disable-features", Some(OFF_FEATURES.join(","))),
    ]
}

/// Preferences to set on every request context, private ones too.
pub fn preferences(options: Options) -> Vec<(&'static str, Pref)> {
    use Pref::{Bool, Int, Text};
    vec![
        // 1: block third-party cookies.
        ("profile.cookie_controls_mode", Int(1)),
        ("enable_do_not_track", Bool(options.do_not_track)),
        ("webrtc.ip_handling_policy", Text(webrtc_policy(options))),
        // 2: no preloading of pages the user has not asked for.
        ("net.network_prediction_options", Int(2)),
        ("search.suggest_enabled", Bool(false)),
        ("alternate_error_pages.enabled", Bool(false)),
        ("spellcheck.use_spelling_service", Bool(false)),
        ("translate.enabled", Bool(false)),
        ("safebrowsing.enhanced", Bool(false)),
        ("safebrowsing.scout_reporting_enabled", Bool(false)),
        ("safebrowsing.surveys_enabled", Bool(false)),
        ("url_keyed_anonymized_data_collection.enabled", Bool(false)),
        ("privacy_sandbox.m1.topics_enabled", Bool(false)),
        ("privacy_sandbox.m1.fledge_enabled", Bool(false)),
        ("privacy_sandbox.m1.ad_measurement_enabled", Bool(false)),
        ("privacy_sandbox.first_party_sets_enabled", Bool(false)),
        ("signin.allowed", Bool(false)),
        ("signin.allowed_on_next_startup", Bool(false)),
    ]
}

/// Scheme and host (with port) of a web address, without any name and password.
fn origin(url: &str) -> Option<(&str, &str)> {
    let (scheme, rest) = url.split_once("://")?;
    if !scheme.eq_ignore_ascii_case("http") && !scheme.eq_ignore_ascii_case("https") {
        return None;
    }
    let host = rest.split(['/', '?', '#', '\\']).next()?;
    let host = host.rsplit('@').next()?;
    (!host.is_empty()).then_some((scheme, host))
}

/// The referrer to send with a request for `target` made by the page `from`: the whole
/// address within one origin, only the origin to another, nothing from https to http.
pub fn referrer(from: &str, target: &str) -> Option<String> {
    let (from_scheme, from_host) = origin(from)?;
    let (scheme, host) = origin(target)?;
    let secure = |s: &str| s.eq_ignore_ascii_case("https");
    if secure(from_scheme) && !secure(scheme) {
        return None;
    }
    let same = from_scheme.eq_ignore_ascii_case(scheme) && from_host.eq_ignore_ascii_case(host);
    if !same {
        return Some(format!("{from_scheme}://{from_host}/"));
    }
    let after = &from[from_scheme.len() + 3..];
    let path = after
        .find(['/', '?', '#', '\\'])
        .map_or("/", |i| &after[i..]);
    let path = path.split('#').next().unwrap_or("/");
    Some(format!("{from_scheme}://{from_host}{path}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn value<'a>(list: &'a [(&str, Option<String>)], name: &str) -> Option<&'a str> {
        list.iter().find(|(n, _)| *n == name)?.1.as_deref()
    }

    #[test]
    fn a_proxy_keeps_webrtc_behind_it() {
        for (proxy_on, policy) in [
            (false, "default_public_interface_only"),
            (true, "disable_non_proxied_udp"),
        ] {
            let options = Options {
                proxy_on,
                ..Default::default()
            };
            let switches = switches(options);
            assert_eq!(
                value(&switches, "force-webrtc-ip-handling-policy"),
                Some(policy)
            );
            assert!(
                preferences(options).contains(&("webrtc.ip_handling_policy", Pref::Text(policy)))
            );
        }
    }

    #[test]
    fn nothing_that_weakens_security() {
        let options = Options::default();
        for (name, _) in switches(options) {
            assert!(!name.starts_with('-'));
            for bad in [
                "disable-background-networking",
                "disable-component-update",
                "disable-web-security",
                "no-sandbox",
                "ignore-certificate-errors",
                "disable-client-side-phishing-detection",
            ] {
                assert_ne!(name, bad);
            }
        }
        let prefs = preferences(options);
        assert!(
            prefs
                .iter()
                .all(|(name, _)| *name != "safebrowsing.enabled")
        );
        assert!(prefs.contains(&("profile.cookie_controls_mode", Pref::Int(1))));
        assert!(prefs.contains(&("enable_do_not_track", Pref::Bool(false))));
    }

    #[test]
    fn referrers_are_trimmed() {
        let page = "https://me:secret@a.test:8443/path?q=1#part";
        assert_eq!(
            referrer(page, "https://a.test:8443/x").as_deref(),
            Some("https://a.test:8443/path?q=1")
        );
        assert_eq!(
            referrer(page, "https://b.test/x").as_deref(),
            Some("https://a.test:8443/")
        );
        assert_eq!(referrer(page, "http://a.test:8443/x"), None);
        assert_eq!(referrer("file:///c:/me.html", "https://b.test/"), None);
        assert_eq!(
            referrer("https://a.test", "https://a.test/x").as_deref(),
            Some("https://a.test/")
        );
    }
}
