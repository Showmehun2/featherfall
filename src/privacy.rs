//! Command line switches that turn off Google's services in Chromium and tighten privacy,
//! as WebView2 takes them. Names were checked against the Chromium source.
//!
//! Left alone on purpose, because turning them off would weaken security: SmartScreen,
//! component updates (they bring the list of revoked certificates) and
//! `--disable-background-networking`.

/// What of the user's settings changes the switches and preferences.
#[derive(Clone, Copy, Default)]
pub struct Options {
    pub proxy_on: bool,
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

/// Switches for the command line, named without the leading dashes, for the caller to add the dashes.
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_list_of_features_and_no_leak_around_a_proxy() {
        let on = switches(Options { proxy_on: true });
        assert_eq!(on.iter().filter(|s| s.0 == "disable-features").count(), 1);
        assert!(on.contains(&(
            "force-webrtc-ip-handling-policy",
            Some("disable_non_proxied_udp".into())
        )));
        assert!(!on.iter().any(|s| s.0 == "disable-background-networking"));
    }
}
