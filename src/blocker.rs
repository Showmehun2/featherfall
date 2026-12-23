//! The ad and tracker blocker: Brave's `adblock` engine with public filter lists.
//!
//! The lists are downloaded to the data folder and refreshed every few days; they are not
//! part of this repository. A few well known trackers are built in, so the blocker does
//! something before the first download.

use std::path::Path;
use std::time::{Duration, SystemTime};

use adblock::Engine;
use adblock::lists::{FilterSet, ParseOptions};
use adblock::request::Request;

const LISTS: [(&str, &str); 3] = [
    ("easylist.txt", "https://easylist.to/easylist/easylist.txt"),
    (
        "easyprivacy.txt",
        "https://easylist.to/easylist/easyprivacy.txt",
    ),
    (
        "cookies.txt",
        "https://secure.fanboy.co.nz/fanboy-cookiemonster.txt",
    ),
];
const REFRESH: Duration = Duration::from_secs(4 * 24 * 60 * 60);
const BUILT_IN: &str = "\
||doubleclick.net^
||googlesyndication.com^
||googleadservices.com^
||google-analytics.com^
||googletagmanager.com^$third-party
||connect.facebook.net^$third-party
||analytics.tiktok.com^
||scorecardresearch.com^
||hotjar.com^$third-party
||adnxs.com^
||criteo.com^$third-party
||taboola.com^$third-party
||outbrain.com^$third-party
";

pub fn build(folder: &Path) -> Engine {
    let mut set = FilterSet::new(false);
    set.add_filter_list(BUILT_IN.into(), ParseOptions::default());
    for (file, _) in LISTS {
        if let Ok(text) = std::fs::read_to_string(folder.join(file)) {
            set.add_filter_list(text, ParseOptions::default());
        }
    }
    Engine::new_with_filter_set(set)
}

/// Downloads the lists that are missing or old. True if any changed.
pub fn refresh(folder: &Path) -> bool {
    let _ = std::fs::create_dir_all(folder);
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .tls_config(
            ureq::tls::TlsConfig::builder()
                .provider(ureq::tls::TlsProvider::NativeTls)
                .root_certs(ureq::tls::RootCerts::PlatformVerifier)
                .build(),
        )
        .timeout_global(Some(Duration::from_secs(60)))
        .build()
        .into();
    let mut changed = false;
    for (file, url) in LISTS {
        let path = folder.join(file);
        let fresh = std::fs::metadata(&path)
            .and_then(|m| m.modified())
            .is_ok_and(|t| {
                SystemTime::now()
                    .duration_since(t)
                    .is_ok_and(|age| age < REFRESH)
            });
        if fresh {
            continue;
        }
        let text = agent
            .get(url)
            .call()
            .and_then(|mut r| r.body_mut().read_to_string());
        match text {
            // A real list starts with its header; an error page does not.
            Ok(text) if text.starts_with('[') || text.starts_with('!') => {
                changed |= std::fs::write(&path, text).is_ok();
            }
            _ => {}
        }
    }
    changed
}

/// Whether a request of a page should be stopped. `kind` is as filter lists name it.
pub fn blocks(engine: &Engine, url: &str, page: &str, kind: &str) -> bool {
    let Ok(request) = Request::new(url, page, kind, "GET") else {
        return false;
    };
    let result = engine.check_network_request(&request);
    result.should_block()
}

/// A script that hides what the lists name on this page (cookie pop-ups, empty ad frames).
pub fn hiding_script(engine: &Engine, page: &str) -> Option<String> {
    let found = engine.url_cosmetic_resources(page);
    if found.hide_selectors.is_empty() {
        return None;
    }
    // One rule each: a selector the browser does not understand then spoils only itself.
    let css: String = found
        .hide_selectors
        .iter()
        .map(|s| format!("{s}{{display:none!important}}\n"))
        .collect();
    let css = serde_json::to_string(&css).ok()?;
    Some(format!(
        "(()=>{{let s=document.getElementById('ff-hide');if(!s){{s=document.createElement('style');s.id='ff-hide';(document.head||document.documentElement).append(s)}}s.textContent={css}}})()"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn built_in_rules_block_trackers_and_leave_pages() {
        let engine = build(Path::new("/nonexistent"));
        let page = "https://example.com/";
        assert!(blocks(
            &engine,
            "https://stats.g.doubleclick.net/x.js",
            page,
            "script"
        ));
        assert!(!blocks(
            &engine,
            "https://example.com/app.js",
            page,
            "script"
        ));
        assert!(!blocks(&engine, "not an address", page, "script"));
    }
}
