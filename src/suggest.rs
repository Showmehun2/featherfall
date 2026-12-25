//! What the search engine thinks is being typed. Asked only when the person lets it, never
//! from a private tab, and never for what is an address.

use std::sync::mpsc::{Sender, channel};
use std::time::Duration;

use serde_json::Value;

use crate::blocker;
use crate::model::{encode, search_base, to_url};

const MOST: usize = 6;
/// Typing that goes on is not asked about: only what stands still this long.
const PAUSE: Duration = Duration::from_millis(120);
/// Some engines answer only what says it is a browser.
const BROWSER: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/141.0.0.0 Safari/537.36";

/// Where the engine is asked.
pub fn url(engine: &str, typed: &str) -> String {
    let place = match engine {
        "brave" => "https://search.brave.com/api/suggest?",
        "startpage" => "https://www.startpage.com/osuggestions?",
        "bing" => "https://api.bing.com/qsonhs.aspx?type=cb&",
        "duckduckgo" => "https://duckduckgo.com/ac/?type=list&",
        _ => "https://suggestqueries.google.com/complete/search?client=firefox&ie=utf-8&oe=utf-8&",
    };
    format!("{place}q={}", encode(typed.trim()))
}

/// The suggestions of an engine's answer, at most six.
pub fn parse(engine: &str, body: &str) -> Vec<String> {
    let answer: Value = serde_json::from_str(body).unwrap_or_default();
    let found: Vec<&Value> = if engine == "bing" {
        let groups = answer["AS"]["Results"].as_array().into_iter().flatten();
        groups
            .flat_map(|g| g["Suggests"].as_array().into_iter().flatten())
            .map(|s| &s["Txt"])
            .collect()
    } else {
        answer[1].as_array().into_iter().flatten().collect()
    };
    let mut out: Vec<String> = Vec::new();
    for text in found.into_iter().filter_map(Value::as_str) {
        let text = text.replace(char::is_control, " ").trim().to_string();
        if !text.is_empty() && text.chars().count() <= 100 && !out.contains(&text) {
            out.push(text);
        }
        if out.len() == MOST {
            break;
        }
    }
    out
}

/// Whether what is typed is a search, which the engine may be asked about.
pub fn wanted(typed: &str, engine: &str) -> bool {
    let typed = typed.trim();
    !typed.is_empty()
        && typed.chars().count() <= 200
        && to_url(typed, engine).starts_with(search_base(engine))
}

/// Starts the thread that asks: send it the engine and what is typed.
pub fn start(
    proxy: Option<String>,
    answer: impl Fn(String, Vec<String>) + Send + 'static,
) -> Sender<(String, String)> {
    let (sender, asked) = channel::<(String, String)>();
    std::thread::spawn(move || {
        // Through the proxy the pages use, or not at all.
        let Some(agent) = blocker::agent(proxy.as_deref()) else {
            return;
        };
        while let Ok(mut ask) = asked.recv() {
            while let Ok(newer) = asked.recv_timeout(PAUSE) {
                ask = newer;
            }
            let (engine, typed) = ask;
            let body = agent
                .get(url(&engine, &typed))
                .header("User-Agent", BROWSER)
                .config()
                .timeout_global(Some(Duration::from_secs(4)))
                .build()
                .call()
                .and_then(|mut r| r.body_mut().with_config().limit(100_000).read_to_string());
            if let Ok(body) = body {
                answer(typed, parse(&engine, &body));
            }
        }
    });
    sender
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_engine_is_asked_at_its_own_place_only() {
        for (engine, start) in [
            ("duckduckgo", "https://duckduckgo.com/ac/?"),
            ("brave", "https://search.brave.com/api/suggest?"),
            ("startpage", "https://www.startpage.com/osuggestions?"),
            (
                "google",
                "https://suggestqueries.google.com/complete/search?",
            ),
            ("bing", "https://api.bing.com/qsonhs.aspx?"),
            (
                "unknown",
                "https://suggestqueries.google.com/complete/search?",
            ),
        ] {
            let asked = url(engine, "a b&c");
            assert!(asked.starts_with(start), "{asked}");
            assert!(asked.ends_with("q=a+b%26c"), "{asked}");
        }
    }

    #[test]
    fn answers_are_read() {
        let open = r#"["fea",["feather","feather fall"," feather ","","a\u0007b",17,"f3","f4","f5","f6","f7"],[],{}]"#;
        assert_eq!(
            parse("duckduckgo", open),
            ["feather", "feather fall", "a b", "f3", "f4", "f5"]
        );
        let bing = r#"{"AS":{"Query":"fea","Results":[{"Type":"AS","Suggests":[{"Txt":"feather"},{"Txt":"feast"}]}]}}"#;
        assert_eq!(parse("bing", bing), ["feather", "feast"]);
        let long = format!(r#"["q",["{}"]]"#, "x".repeat(101));
        for body in ["", "<html>", "{}", "[1,2]", &long] {
            assert!(parse("google", body).is_empty(), "{body}");
        }
    }

    #[test]
    fn only_searches_are_sent() {
        for typed in ["weather", "how to fly", "ünnep", "what is a.b"] {
            assert!(wanted(typed, "google"), "{typed}");
        }
        for typed in [
            "",
            "  ",
            "youtube.com",
            "https://x.test/?q=secret",
            "localhost:8080",
            "my.bank/account",
            &"x".repeat(201),
        ] {
            assert!(!wanted(typed, "google"), "{typed}");
        }
    }
}
