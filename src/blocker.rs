//! The ad and tracker blocker: Brave's `adblock` engine with public filter lists.
//!
//! The lists are downloaded to the data folder and refreshed every few days; they are not
//! part of this repository. A few well known trackers are built in, so the blocker does
//! something before the first download.
//!
//! The compiled engine is saved next to the lists. Later starts load that file instead of
//! parsing the lists again, which is much faster and leaves far less memory in use.

use std::collections::HashSet;
use std::hash::Hasher;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Sender, channel};
use std::time::{Duration, SystemTime};

use adblock::Engine;
use adblock::lists::{FilterSet, ParseOptions};
use adblock::request::Request;
use adblock::resources::{MimeType, Resource, ResourceType};

/// Which of the three are switched on.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct On {
    pub ads: bool,
    pub trackers: bool,
    pub cookies: bool,
}

impl On {
    /// Whether requests are stopped at all. The list for cookie pop-ups alone stops none, so
    /// that switching both blockers off holds at once, before its engine is built.
    pub fn stops(self) -> bool {
        self.ads || self.trackers
    }
}

/// One switch's filters: a public list and a few rules of our own.
struct Part {
    file: &'static str,
    url: &'static str,
    built_in: &'static str,
}

/// Ads, trackers, cookie pop-ups, in the order of [`On`].
const PARTS: [Part; 3] = [
    Part {
        file: "easylist.txt",
        url: "https://easylist.to/easylist/easylist.txt",
        built_in: ADS_RULES,
    },
    Part {
        file: "easyprivacy.txt",
        url: "https://easylist.to/easylist/easyprivacy.txt",
        built_in: TRACKER_RULES,
    },
    Part {
        file: "cookies.txt",
        url: "https://secure.fanboy.co.nz/fanboy-cookiemonster.txt",
        built_in: "",
    },
];
const CACHE: &str = "engine.bin";
const REFRESH: Duration = Duration::from_secs(4 * 24 * 60 * 60);
/// A download outside these sizes is not one of the lists.
const SMALLEST_LIST: usize = 10_000;
const LARGEST_LIST: u64 = 20 * 1024 * 1024;
/// How many class names and ids of one page are looked up.
const MOST_NAMES: usize = 20_000;
/// The lists switched on, each in the form WebKit reads, for the engines that do their own
/// blocking. One each: an exception only reaches the rules of its own list.
#[cfg(not(windows))]
pub fn content_rules(folder: &Path, on: On) -> Vec<(&'static str, String)> {
    parts(on)
        .filter_map(|part| {
            // Only a set that keeps its text can be turned into WebKit's form.
            let mut set = FilterSet::new(true);
            set.add_filter_list(part.built_in.into(), ParseOptions::default());
            if let Ok(text) = std::fs::read_to_string(folder.join(part.file)) {
                set.add_filter_list(text, ParseOptions::default());
            }
            let (rules, _) = set.into_content_blocking().ok()?;
            // WebKit takes a list with no rules for a broken one.
            if rules.is_empty() {
                return None;
            }
            let name = part.file.strip_suffix(".txt").unwrap_or(part.file);
            let name = if name == "easylist" {
                "ads"
            } else if name == "easyprivacy" {
                "trackers"
            } else {
                name
            };
            Some((name, serde_json::to_string(&rules).ok()?))
        })
        .collect()
}

const ADS_RULES: &str = "\
||doubleclick.net^
||googlesyndication.com^
||googleadservices.com^
||adnxs.com^
||criteo.com^$third-party
||taboola.com^$third-party
||outbrain.com^$third-party
";
const TRACKER_RULES: &str = "\
||google-analytics.com^
||googletagmanager.com^$third-party
||connect.facebook.net^$third-party
||analytics.tiktok.com^
||scorecardresearch.com^
||hotjar.com^$third-party
*$removeparam=utm_source
*$removeparam=utm_medium
*$removeparam=utm_campaign
*$removeparam=utm_term
*$removeparam=utm_content
*$removeparam=fbclid
*$removeparam=gclid
*$removeparam=dclid
*$removeparam=msclkid
*$removeparam=mc_eid
*$removeparam=igshid
*$removeparam=yclid
*$removeparam=_hsenc
*$removeparam=_hsmi
";

/// Empty stand-ins of our own, for filters that ask for one instead of a plain block (a page
/// that waits for a script or a picture then does not break). Name, other names, type, base64.
const STAND_INS: [(&str, &[&str], MimeType, &str); 6] = [
    (
        "noop.js",
        &["noopjs", "blank-js", "abp-resource:blank-js"],
        MimeType::ApplicationJavascript,
        "KGZ1bmN0aW9uKCl7fSkoKTs=",
    ),
    ("noop.txt", &["nooptext"], MimeType::TextPlain, ""),
    (
        "noop.json",
        &["noopjson"],
        MimeType::ApplicationJson,
        "e30=",
    ),
    ("noop.html", &["noopframe"], MimeType::TextHtml, ""),
    (
        "1x1.gif",
        &["1x1-transparent.gif"],
        MimeType::ImageGif,
        "R0lGODlhAQABAIAAAAAAAAAAACH5BAEAAAAALAAAAAABAAEAAAICRAEAOw==",
    ),
    (
        "2x2.png",
        &["2x2-transparent.png"],
        MimeType::ImagePng,
        "iVBORw0KGgoAAAANSUhEUgAAAAIAAAACCAYAAABytg0kAAAAC0lEQVR42mNgQAcAABIAAeRVjecAAAAASUVORK5CYII=",
    ),
];

fn parts(on: On) -> impl Iterator<Item = &'static Part> {
    PARTS
        .iter()
        .zip([on.ads, on.trackers, on.cookies])
        .filter_map(|(part, wanted)| wanted.then_some(part))
}

/// Builds engines on a thread of its own: for `on` at once, then for whatever switches are
/// sent, and again (sent `None`) once the lists have been downloaded anew.
pub fn start(
    folder: PathBuf,
    proxy: Option<String>,
    mut on: On,
    built: impl Fn(Engine, On) + Send + 'static,
) -> Sender<Option<On>> {
    let (ask, asked) = channel::<Option<On>>();
    let again = ask.clone();
    std::thread::spawn(move || {
        built(build(&folder, on), on);
        let lists = folder.clone();
        std::thread::spawn(move || {
            if refresh(&lists, proxy.as_deref()) {
                let _ = again.send(None);
            }
        });
        while let Ok(first) = asked.recv() {
            // Only what was asked for last is built.
            let waiting = std::iter::once(first).chain(asked.try_iter());
            on = waiting.flatten().last().unwrap_or(on);
            built(build(&folder, on), on);
        }
    });
    ask
}

/// The engine for what is switched on: loaded from the saved file if that was made of the
/// same, else built from the lists in `folder` and saved.
pub fn build(folder: &Path, on: On) -> Engine {
    let stamp = stamp(folder, on);
    let mut engine = load(folder, &stamp).unwrap_or_else(|| {
        let engine = compile(folder, on);
        let mut saved = stamp.to_vec();
        saved.extend(engine.serialize());
        if replace(&folder.join(CACHE), &saved).is_err() {
            return engine;
        }
        // A freshly built engine leaves the heap full of what building it needed. The saved
        // one is compact, so it takes the built one's place.
        drop((engine, saved));
        load(folder, &stamp).unwrap_or_else(|| compile(folder, on))
    });
    // The stand-ins are not part of the saved file.
    engine.use_resources(STAND_INS.map(|(name, others, kind, content)| Resource {
        name: name.into(),
        aliases: others.iter().map(|&o| o.into()).collect(),
        kind: ResourceType::Mime(kind),
        content: content.into(),
        dependencies: Vec::new(),
        permission: Default::default(),
    }));
    engine
}

fn compile(folder: &Path, on: On) -> Engine {
    let mut set = FilterSet::new(false);
    for part in parts(on) {
        set.add_filter_list(part.built_in.into(), ParseOptions::default());
        if let Ok(text) = std::fs::read_to_string(folder.join(part.file)) {
            set.add_filter_list(text, ParseOptions::default());
        }
    }
    Engine::new_with_filter_set(set)
}

/// Stands for everything the engine is made of. A new value means the saved file is stale.
fn stamp(folder: &Path, on: On) -> [u8; 8] {
    let mut hash = std::hash::DefaultHasher::new();
    hash.write(env!("CARGO_PKG_VERSION").as_bytes());
    let mut chunk = vec![0; 64 * 1024];
    for part in parts(on) {
        hash.write(part.file.as_bytes());
        hash.write(part.built_in.as_bytes());
        let Ok(mut list) = std::fs::File::open(folder.join(part.file)) else {
            continue;
        };
        while let Ok(n @ 1..) = list.read(&mut chunk) {
            hash.write(&chunk[..n]);
        }
    }
    hash.finish().to_le_bytes()
}

/// The saved engine, if it is there, whole and made from the same lists.
fn load(folder: &Path, stamp: &[u8]) -> Option<Engine> {
    let saved = std::fs::read(folder.join(CACHE)).ok()?;
    let mut engine = Engine::default();
    engine.deserialize(saved.strip_prefix(stamp)?).ok()?;
    Some(engine)
}

/// Writes beside the file and renames, so a reader never sees half of it.
fn replace(path: &Path, content: &[u8]) -> std::io::Result<()> {
    let part = path.with_extension("part");
    std::fs::write(&part, content)?;
    std::fs::rename(&part, path)
}

/// Saves a downloaded list if it looks like one. True if the file is now different.
fn keep(path: &Path, text: &str) -> bool {
    // A real list starts with its header; an error page does not. One that is suddenly under
    // half its old size was most likely cut off.
    let old = std::fs::read(path).unwrap_or_default();
    let looks_right = (text.starts_with("[Adblock") || text.starts_with('!'))
        && text.len() >= SMALLEST_LIST
        && text.len() >= old.len() / 2;
    // Written even when equal: the file's time says when it was last checked.
    looks_right && replace(path, text.as_bytes()).is_ok() && old != text.as_bytes()
}

/// Downloads over the system's own TLS, checked against the system's certificates.
/// `proxy` is the one the pages use, as given to Chromium. `None` if it cannot be used here:
/// then nothing must be fetched, rather than going around it.
pub fn agent(proxy: Option<&str>) -> Option<ureq::Agent> {
    let mut config = ureq::Agent::config_builder()
        .tls_config(
            ureq::tls::TlsConfig::builder()
                .provider(ureq::tls::TlsProvider::NativeTls)
                .root_certs(ureq::tls::RootCerts::PlatformVerifier)
                .build(),
        )
        .timeout_global(Some(Duration::from_secs(60)));
    if let Some(proxy) = proxy {
        // socks5h: the proxy looks up names too, as Chromium has it do.
        let proxy = proxy.replacen("socks5://", "socks5h://", 1);
        config = config.proxy(Some(ureq::Proxy::new(&proxy).ok()?));
    }
    Some(config.build().into())
}

/// Downloads the lists that are missing or old. True if any changed.
pub fn refresh(folder: &Path, proxy: Option<&str>) -> bool {
    let _ = std::fs::create_dir_all(folder);
    let Some(agent) = agent(proxy) else {
        return false;
    };
    let mut changed = false;
    for Part { file, url, .. } in PARTS {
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
        let text = agent.get(url).call().and_then(|mut r| {
            r.body_mut()
                .with_config()
                .limit(LARGEST_LIST)
                .read_to_string()
        });
        if let Ok(text) = text {
            changed |= keep(&path, &text);
        }
    }
    changed
}

/// What to do with a request.
#[derive(Debug, PartialEq)]
pub enum Verdict {
    Allow,
    Block,
    /// Answer with this `data:` address instead of going to the network.
    Redirect(String),
    /// Load this address instead: the same one without its tracking parameters.
    Rewrite(String),
}

/// Judges a request of a page. `kind` is as filter lists name it.
pub fn decide(engine: &Engine, url: &str, page: &str, kind: &str) -> Verdict {
    let Ok(request) = Request::new(url, page, kind, "GET") else {
        return Verdict::Allow;
    };
    let result = engine.check_network_request(&request);
    if result.should_block() {
        result.redirect.map_or(Verdict::Block, Verdict::Redirect)
    } else {
        result
            .rewritten_url
            .map_or(Verdict::Allow, Verdict::Rewrite)
    }
}

/// Whether a request of a page should be stopped.
pub fn blocks(engine: &Engine, url: &str, page: &str, kind: &str) -> bool {
    matches!(
        decide(engine, url, page, kind),
        Verdict::Block | Verdict::Redirect(_)
    )
}

/// A script that puts rules hiding `selectors` into the style element `id`.
fn style_script(id: &str, selectors: impl IntoIterator<Item = String>) -> Option<String> {
    // One rule each: a selector the browser does not understand then spoils only itself.
    // A brace would let a list write other CSS than hiding.
    let css: String = selectors
        .into_iter()
        .filter(|s| !s.contains(['{', '}']))
        .map(|s| format!("{s}{{display:none!important}}\n"))
        .collect();
    if css.is_empty() {
        return None;
    }
    let css = serde_json::to_string(&css).ok()?;
    Some(format!(
        "(()=>{{let s=document.getElementById('{id}');if(!s){{s=document.createElement('style');s.id='{id}';(document.head||document.documentElement).append(s)}}s.textContent={css}}})()"
    ))
}

/// A script that hides what the lists name for this page (cookie pop-ups, empty ad frames).
pub fn hiding_script(engine: &Engine, page: &str) -> Option<String> {
    style_script(
        "ff-hide",
        engine.url_cosmetic_resources(page).hide_selectors,
    )
}

/// Run in a page, this gives the text that [`generic_hiding_script`] takes.
pub const COLLECT_NAMES: &str = "(()=>{const c=new Set(),i=new Set();for(const e of document.querySelectorAll('[class],[id]')){e.classList.forEach(n=>c.add(n));const d=e.getAttribute('id');if(d)i.add(d)}return JSON.stringify({classes:[...c],ids:[...i]})})()";

/// The rules that apply to any site, for the class names and ids this page really has.
pub fn generic_hiding_script(engine: &Engine, page: &str, names: &str) -> Option<String> {
    #[derive(serde::Deserialize)]
    struct Names {
        classes: HashSet<String>,
        ids: HashSet<String>,
    }
    let names: Names = serde_json::from_str(names).ok()?;
    let found = engine.url_cosmetic_resources(page);
    if found.generichide {
        return None;
    }
    let selectors = engine.hidden_class_id_selectors(
        names.classes.iter().take(MOST_NAMES),
        names.ids.iter().take(MOST_NAMES),
        &found.exceptions,
    );
    style_script("ff-hide-more", selectors)
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: &str = "https://example.com/";

    /// An empty folder of this test's own, with one list in it.
    fn folder(name: &str, list: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("ff-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("easylist.txt"), list).unwrap();
        dir
    }

    const ADS: On = On {
        ads: true,
        trackers: false,
        cookies: false,
    };
    const TRACKERS: On = On {
        ads: false,
        trackers: true,
        cookies: false,
    };
    const COOKIES: On = On {
        ads: false,
        trackers: false,
        cookies: true,
    };
    const ALL: On = On {
        ads: true,
        trackers: true,
        cookies: true,
    };

    #[test]
    fn with_both_blockers_off_nothing_is_stopped_at_once() {
        // The engine of before stays until the new one is built.
        assert!(!COOKIES.stops());
        assert!(ADS.stops() && TRACKERS.stops() && ALL.stops());
    }

    #[test]
    fn ads_and_trackers_each_have_their_own_switch() {
        let dir = folder("switches", "||ad.test^\n");
        std::fs::write(dir.join("easyprivacy.txt"), "||tracker.test^\n").unwrap();
        std::fs::write(dir.join("cookies.txt"), "||banner.test^\n").unwrap();
        for (on, wanted) in [
            (ADS, [true, false, false]),
            (TRACKERS, [false, true, false]),
            (COOKIES, [false, false, true]),
            (ALL, [true, true, true]),
            (On::default(), [false, false, false]),
        ] {
            let engine = build(&dir, on);
            let blocked = |url: &str| blocks(&engine, url, PAGE, "script");
            let listed = ["ad.test", "tracker.test", "banner.test"];
            let found = listed.map(|host| blocked(&format!("https://{host}/a.js")));
            assert_eq!(found, wanted, "{on:?}");
            // Our own rules go with their switch too.
            assert_eq!(blocked("https://stats.g.doubleclick.net/x.js"), on.ads);
            assert_eq!(
                blocked("https://www.google-analytics.com/a.js"),
                on.trackers
            );
            assert!(!blocked("https://example.com/app.js"));
            assert!(!blocked("not an address"));
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn tracking_parameters_are_removed() {
        let engine = build(Path::new("/nonexistent"), TRACKERS);
        let url = "https://example.com/a?id=1&utm_source=x&fbclid=y";
        assert_eq!(
            decide(&engine, url, PAGE, "xmlhttprequest"),
            Verdict::Rewrite("https://example.com/a?id=1".into())
        );
        assert!(!blocks(&engine, url, PAGE, "xmlhttprequest"));
    }

    #[test]
    fn a_redirect_filter_gives_an_empty_stand_in() {
        let dir = folder(
            "redirect",
            "||ads.test^$script,redirect=noopjs\n\
             ||ads.test/v^$rewrite=abp-resource:blank-js\n\
             ||only.test^$redirect-rule=noopjs\n",
        );
        let engine = build(&dir, ALL);
        let stand_in =
            Verdict::Redirect("data:application/javascript;base64,KGZ1bmN0aW9uKCl7fSkoKTs=".into());
        for url in ["https://ads.test/a.js", "https://ads.test/v"] {
            assert_eq!(decide(&engine, url, PAGE, "script"), stand_in);
        }
        // `redirect-rule` alone blocks nothing.
        let url = "https://only.test/a.js";
        assert_eq!(decide(&engine, url, PAGE, "script"), Verdict::Allow);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn hides_by_site_and_by_the_names_on_the_page() {
        let dir = folder(
            "cosmetic",
            "example.com##.site-ad\n##.any-ad\n###any-box\n##.other\n##.a{color:red}\n",
        );
        let engine = build(&dir, ALL);
        let script = hiding_script(&engine, PAGE).unwrap();
        assert!(script.contains(".site-ad") && !script.contains(".any-ad"));
        let names = r#"{"classes":["any-ad","plain","a"],"ids":["any-box"]}"#;
        let script = generic_hiding_script(&engine, PAGE, names).unwrap();
        assert!(script.contains(".any-ad") && script.contains("#any-box"));
        assert!(!script.contains(".other") && !script.contains("color:red"));
        assert!(generic_hiding_script(&engine, PAGE, "nonsense").is_none());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_saved_engine_is_used_until_a_list_changes() {
        let dir = folder("cache", "||first.test^\n");
        let blocked = |engine: &Engine, host: &str| {
            blocks(engine, &format!("https://{host}/a.js"), PAGE, "script")
        };
        build(&dir, ALL);
        assert!(load(&dir, &stamp(&dir, ALL)).is_some());
        assert!(blocked(&build(&dir, ALL), "first.test"));
        // Other switches make another engine.
        assert!(load(&dir, &stamp(&dir, ADS)).is_none());
        std::fs::write(dir.join("easylist.txt"), "||second.test^\n").unwrap();
        assert!(load(&dir, &stamp(&dir, ALL)).is_none());
        assert!(blocked(&build(&dir, ALL), "second.test"));
        // A damaged file is built again.
        let mut saved = std::fs::read(dir.join(CACHE)).unwrap();
        saved.truncate(saved.len() / 2);
        std::fs::write(dir.join(CACHE), saved).unwrap();
        assert!(load(&dir, &stamp(&dir, ALL)).is_none());
        assert!(blocked(&build(&dir, ALL), "second.test"));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn engines_are_built_for_what_is_asked_last() {
        let dir = folder("worker", "||ad.test^\n");
        let (built, made) = std::sync::mpsc::channel();
        // A proxy that cannot be used: nothing is downloaded.
        assert!(agent(Some("nonsense://")).is_none());
        let ask = start(
            dir.clone(),
            Some("nonsense://".into()),
            ADS,
            move |engine, _| {
                let _ = built.send(blocks(&engine, "https://ad.test/a.js", PAGE, "script"));
            },
        );
        let wait = Duration::from_secs(20);
        assert_eq!(made.recv_timeout(wait), Ok(true));
        ask.send(Some(TRACKERS)).unwrap();
        assert_eq!(made.recv_timeout(wait), Ok(false));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn only_something_like_a_list_is_kept() {
        let dir = folder("keep", "");
        let path = dir.join("easylist.txt");
        let list = format!("[Adblock Plus 2.0]\n{}", "||a.test^\n".repeat(2000));
        assert!(!keep(&path, "<html>not found</html>"));
        assert!(keep(&path, &list));
        assert!(!keep(&path, &list), "unchanged");
        assert!(!keep(&path, &list[..SMALLEST_LIST]), "cut off");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), list);
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// Speed and memory with real lists. Run it twice: the first run parses the lists,
    /// the second loads the saved engine.
    /// `FF_LISTS=folder cargo test --release measure -- --ignored --nocapture`
    #[test]
    #[ignore = "needs downloaded lists"]
    fn measure() {
        let dir = std::path::PathBuf::from(std::env::var("FF_LISTS").unwrap());
        let memory = || {
            let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
            status
                .lines()
                .filter(|l| l.starts_with("VmRSS") || l.starts_with("VmHWM"))
                .collect::<Vec<_>>()
                .join(", ")
        };
        let saved = dir.join(CACHE).exists();
        println!("before: {}", memory());
        let start = std::time::Instant::now();
        let engine = build(&dir, ALL);
        println!("saved engine: {saved}, ready in {:?}", start.elapsed());
        println!("after: {}", memory());
        println!(
            "file: {} bytes",
            std::fs::metadata(dir.join(CACHE)).unwrap().len()
        );
        let urls = [
            "https://stats.g.doubleclick.net/x.js",
            "https://www.roblox.com/js/app.bundle.js?v=1",
            "https://i.ytimg.com/vi/abc/hqdefault.jpg",
            "https://example.com/pagead/ads.js?utm_source=a",
        ];
        let start = std::time::Instant::now();
        for i in 0..40_000 {
            std::hint::black_box(decide(&engine, urls[i % 4], PAGE, "script"));
        }
        println!("one request: {:?}", start.elapsed() / 40_000);
        println!("in use after matching: {}", memory());
    }

    #[cfg(not(windows))]
    #[test]
    fn webkit_is_given_the_whole_of_each_list_switched_on() {
        let folder = std::env::temp_dir().join(format!("ff-webkit-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(
            folder.join("easylist.txt"),
            "/ff-banner.js\n@@||good.example^\n##.ff-ad\n",
        )
        .unwrap();
        let on = super::On {
            ads: true,
            trackers: false,
            cookies: false,
        };
        let lists = super::content_rules(&folder, on);
        std::fs::remove_dir_all(&folder).unwrap();
        assert_eq!(lists.len(), 1);
        assert_eq!(lists[0].0, "ads");
        let rules: Vec<serde_json::Value> = serde_json::from_str(&lists[0].1).unwrap();
        let has = |kind: &str, part: &str| {
            rules
                .iter()
                .any(|r| r["action"]["type"] == kind && r.to_string().contains(part))
        };
        assert!(has("block", "ff-banner"));
        assert!(has("block", "doubleclick"), "the built-in rules too");
        assert!(has("ignore-previous-rules", "good"));
        assert!(has("css-display-none", ".ff-ad"));
    }
}
