//! The languages of the browser's own screens. The words of each are in `ui/lang/<code>.json`,
//! compiled into the program; the browser's page is given only the chosen one.

use std::sync::OnceLock;

use serde_json::Value;

macro_rules! languages {
    ($($code:literal),*) => {
        /// Each language's code and dictionary. The page has the languages' own names.
        pub const LANGUAGES: &[(&str, &str)] =
            &[$(($code, include_str!(concat!("../ui/lang/", $code, ".json")))),*];
    };
}
languages!(
    "en", "de", "es", "fr", "it", "pt-BR", "nl", "pl", "ro", "cs", "sk", "hu", "tr", "ru", "uk",
    "id", "zh-CN", "ja", "ko"
);

static SYSTEM: OnceLock<&str> = OnceLock::new();

pub fn is(code: &str) -> bool {
    LANGUAGES.iter().any(|l| l.0 == code)
}

/// The dictionary of a language, as JSON; English for one there is none of.
pub fn words(code: &str) -> &'static str {
    let found = LANGUAGES.iter().find(|l| l.0 == code);
    found.unwrap_or(&LANGUAGES[0]).1
}

/// What the program itself says outside its page, in a language. `key` is the English text.
pub fn tr(code: &str, key: &str) -> String {
    serde_json::from_str::<Value>(words(code))
        .ok()
        .and_then(|words| words[key].as_str().map(String::from))
        .unwrap_or_else(|| key.into())
}

/// The language for a name Windows gives its display language, such as "de-AT".
pub fn of_windows(name: &str) -> Option<&'static str> {
    let mut parts = name.split(['-', '_']);
    let first = parts.next()?.to_ascii_lowercase();
    let code = match first.as_str() {
        // Only Portuguese of Brazil is here, which readers of the other also understand.
        "pt" => "pt-BR",
        // Only the simplified writing is here.
        "zh" => {
            let traditional = parts.any(|p| {
                ["hant", "tw", "hk", "mo"]
                    .iter()
                    .any(|t| p.eq_ignore_ascii_case(t))
            });
            if traditional {
                return None;
            }
            "zh-CN"
        }
        other => other,
    };
    LANGUAGES.iter().map(|l| l.0).find(|&known| known == code)
}

/// Notes the display language of Windows, the one a first start takes. Said once, at start.
pub fn detect(name: Option<&str>) {
    let _ = SYSTEM.set(name.and_then(of_windows).unwrap_or("en"));
}

/// The language of Windows if it is one of these, else English.
pub fn system() -> &'static str {
    SYSTEM.get().copied().unwrap_or("en")
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet};

    use super::*;

    fn dictionary(code: &str) -> BTreeMap<String, Value> {
        serde_json::from_str(words(code)).expect(code)
    }

    /// The `{…}` a text has.
    fn gaps(text: &str) -> BTreeSet<&str> {
        text.split('{')
            .skip(1)
            .filter_map(|part| part.split_once('}').map(|p| p.0))
            .collect()
    }

    /// The plural forms a language needs for whole numbers.
    fn forms(code: &str) -> &'static [&'static str] {
        match code {
            "pl" | "ru" | "uk" => &["one", "few", "many", "other"],
            "cs" | "sk" => &["one", "few", "many", "other"],
            "ro" => &["one", "few", "other"],
            "tr" | "hu" | "id" | "zh-CN" | "ja" | "ko" => &["other"],
            _ => &["one", "other"],
        }
    }

    #[test]
    fn every_language_has_the_same_words_with_the_same_gaps() {
        let english = dictionary("en");
        for (code, _) in LANGUAGES {
            let words = dictionary(code);
            let missing: Vec<_> = english.keys().filter(|k| !words.contains_key(*k)).collect();
            assert!(missing.is_empty(), "{code} misses {missing:?}");
            let unknown: Vec<_> = words.keys().filter(|k| !english.contains_key(*k)).collect();
            assert!(unknown.is_empty(), "{code} has unknown {unknown:?}");
            for (key, value) in &words {
                let wanted = gaps(key);
                let texts: Vec<&str> = match (&english[key], value) {
                    (Value::String(_), Value::String(text)) => vec![text],
                    (Value::Object(_), Value::Object(plural)) => {
                        for form in forms(code) {
                            assert!(plural.contains_key(*form), "{code} {key}: no {form}");
                        }
                        plural.values().filter_map(Value::as_str).collect()
                    }
                    _ => panic!("{code} {key}: a count in one and not the other"),
                };
                for text in texts {
                    assert!(!text.trim().is_empty(), "{code} {key}");
                    assert_eq!(gaps(text), wanted, "{code} {key}: {text}");
                }
            }
        }
    }

    #[test]
    fn what_the_page_and_the_program_say_is_in_the_dictionaries() {
        let english = dictionary("en");
        let page = include_str!("../ui/index.html");
        let said = page.split("T('").skip(1).filter_map(|part| {
            let end = part.find('\'')?;
            // `T('…')` or `T('…',{…})`: not the end of another word.
            part[end + 1..]
                .starts_with([')', ','])
                .then(|| &part[..end])
        });
        for key in said {
            assert!(english.contains_key(key), "the page says {key:?}");
        }
        // Whole sentences in the parts of the program that speak to the person.
        for source in [
            include_str!("app/commands.rs"),
            include_str!("app/passwords.rs"),
            include_str!("vault.rs"),
            include_str!("vault/session.rs"),
        ] {
            let source = source.split("#[cfg(test)]").next().unwrap_or_default();
            for text in source.split('"').skip(1).step_by(2) {
                let sentence = text.starts_with(char::is_uppercase) && text.ends_with('.');
                if sentence && !text.contains('{') {
                    assert!(english.contains_key(text), "the program says {text:?}");
                }
            }
        }
    }

    #[test]
    fn the_page_offers_the_same_languages() {
        let page = include_str!("../ui/index.html");
        let list = &page[page.find("const LANGUAGES={").expect("the list")..];
        let list = &list[list.find('{').unwrap() + 1..list.find('}').unwrap()];
        let offered: BTreeSet<&str> = list
            .split(',')
            .filter_map(|entry| entry.split_once(':'))
            .map(|(code, _)| code.trim_matches('\''))
            .collect();
        assert_eq!(offered, LANGUAGES.iter().map(|l| l.0).collect());
    }

    #[test]
    fn a_first_start_follows_windows() {
        for (name, code) in [
            ("en-GB", Some("en")),
            ("de-AT", Some("de")),
            ("es-419", Some("es")),
            ("pt-PT", Some("pt-BR")),
            ("hu-HU", Some("hu")),
            ("zh-CN", Some("zh-CN")),
            ("zh-Hans-SG", Some("zh-CN")),
            ("zh-TW", None),
            ("zh-Hant-HK", None),
            ("sv-SE", None),
            ("", None),
        ] {
            assert_eq!(of_windows(name), code, "{name}");
        }
    }

    #[test]
    fn the_program_speaks_the_language_outside_the_page() {
        assert_eq!(tr("hu", "Page stopped"), "Az oldal leállt");
        assert_eq!(tr("en", "Page stopped"), "Page stopped");
        assert_eq!(tr("xx", "Page stopped"), "Page stopped");
    }
}
