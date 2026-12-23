//! Answers, for check.js, what the browser's blocker would do. One JSON question per line on
//! standard input, one JSON answer per line. The blocker is the browser's own source file.

// Only part of the blocker is asked about here.
#[allow(dead_code)]
#[path = "../../../src/blocker.rs"]
mod blocker;

use std::io::{BufRead, Write};

fn main() {
    let folder = std::env::args().nth(1).expect("the folder with the lists");
    let engine = blocker::build(folder.as_ref());
    let mut out = std::io::stdout().lock();
    for line in std::io::stdin().lock().lines().map_while(Result::ok) {
        let ask: serde_json::Value = serde_json::from_str(&line).unwrap_or_default();
        let text = |name: &str| ask[name].as_str().unwrap_or_default();
        let answer = match text("ask") {
            "request" => serde_json::json!(blocker::blocks(
                &engine,
                text("url"),
                text("page"),
                text("kind")
            )),
            "hide" => serde_json::json!(blocker::hiding_script(&engine, text("page"))),
            "generic" => serde_json::json!(blocker::generic_hiding_script(
                &engine,
                text("page"),
                text("names")
            )),
            _ => serde_json::json!(blocker::COLLECT_NAMES),
        };
        if writeln!(out, "{answer}").and_then(|()| out.flush()).is_err() {
            break;
        }
    }
}
