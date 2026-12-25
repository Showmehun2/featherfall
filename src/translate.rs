//! Google's page translator: the address that shows a page translated, and the way back.

use crate::model::{encode, is_web};

/// The languages a page can be put into: code and own name.
pub const LANGUAGES: [(&str, &str); 19] = [
    ("en", "English"),
    ("hu", "Magyar"),
    ("de", "Deutsch"),
    ("fr", "Français"),
    ("es", "Español"),
    ("it", "Italiano"),
    ("pt", "Português"),
    ("nl", "Nederlands"),
    ("ro", "Română"),
    ("cs", "Čeština"),
    ("sk", "Slovenčina"),
    ("pl", "Polski"),
    ("uk", "Українська"),
    ("ru", "Русский"),
    ("tr", "Türkçe"),
    ("id", "Bahasa Indonesia"),
    ("zh-CN", "中文"),
    ("ja", "日本語"),
    ("ko", "한국어"),
];

/// The address that shows `url` in the language `to`. `None` for what cannot be translated.
pub fn translated(url: &str, to: &str) -> Option<String> {
    let source = original(url).unwrap_or_else(|| url.into());
    (is_web(&source) && LANGUAGES.iter().any(|l| l.0 == to)).then(|| {
        format!(
            "https://translate.google.com/translate?sl=auto&tl={to}&u={}",
            encode(&source)
        )
    })
}

/// The page that a translated address shows, if it is one.
pub fn original(url: &str) -> Option<String> {
    let rest = url.strip_prefix("https://")?;
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let name = rest[..end].strip_suffix(".translate.goog")?;
    // Long and international names are written another way, which is left alone.
    if name.contains('.') || ["0-", "1-", "h-"].iter().any(|p| name.starts_with(p)) {
        return None;
    }
    // A "-" stands for a ".", and "--" for a "-".
    let host: Vec<String> = name
        .split("--")
        .map(|part| part.replace('-', "."))
        .collect();
    let tail = &rest[end..];
    let (tail, fragment) = tail.split_at(tail.find('#').unwrap_or(tail.len()));
    let (path, query) = tail.split_once('?').unwrap_or((tail, ""));
    let plain = query.split('&').any(|p| p == "_x_tr_sch=http");
    let kept: Vec<&str> = query
        .split('&')
        .filter(|p| !p.is_empty() && !p.starts_with("_x_tr_"))
        .collect();
    let mut out = format!(
        "{}://{}{path}",
        if plain { "http" } else { "https" },
        host.join("-")
    );
    if !kept.is_empty() {
        out.push('?');
        out.push_str(&kept.join("&"));
    }
    out.push_str(fragment);
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_web_page_is_sent_through_the_translator() {
        assert_eq!(
            translated("https://example.com/a?b=1&c=2+3", "hu").as_deref(),
            Some(
                "https://translate.google.com/translate?sl=auto&tl=hu&u=https%3A%2F%2Fexample.com%2Fa%3Fb%3D1%26c%3D2%2B3"
            )
        );
        for (url, to) in [
            ("about:blank", "hu"),
            ("", "hu"),
            ("https://a.test/", "xx"),
            ("https://a.test/", "hu&u=x"),
        ] {
            assert_eq!(translated(url, to), None, "{url} {to}");
        }
        // Translated again into another language, from the page itself.
        assert_eq!(
            translated("https://a-test.translate.goog/x?_x_tr_tl=hu", "de"),
            translated("https://a.test/x", "de")
        );
    }

    #[test]
    fn the_way_back_from_a_translated_page() {
        let back = |url| original(url);
        assert_eq!(
            back("https://en-wikipedia-org.translate.goog/wiki/Feather?_x_tr_sl=auto&_x_tr_tl=hu&_x_tr_hl=en-US").as_deref(),
            Some("https://en.wikipedia.org/wiki/Feather")
        );
        assert_eq!(
            back(
                "https://my--site-example-co-uk.translate.goog/a?x=1&_x_tr_sch=http&_x_tr_tl=de#top"
            )
            .as_deref(),
            Some("http://my-site.example.co.uk/a?x=1#top")
        );
        for url in [
            "https://example.com/",
            "https://a-test.translate.goog.example.com/",
            // International and very long names are written another way: left alone.
            "https://0-abc.translate.goog/",
        ] {
            assert_eq!(back(url), None, "{url}");
        }
    }
}
