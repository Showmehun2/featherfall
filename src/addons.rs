//! Small extras that need no window: tab groups, the newer-version check, QR codes and the
//! scripts for reader view and video speed.

use qrcode::{Color, QrCode};

/// The colours a tab group can have.
pub const GROUPS: [&str; 6] = ["blue", "green", "yellow", "red", "pink", "purple"];

/// Where new versions are published. The only address ever opened for an update.
pub const RELEASES: &str = "https://github.com/Showmehun2/featherfall/releases/latest";
const LATEST: &str = "https://api.github.com/repos/Showmehun2/featherfall/releases/latest";

fn numbers(version: &str) -> Option<[u32; 3]> {
    let mut parts = version.trim().trim_start_matches('v').split('.');
    let out = [
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
    ];
    parts.next().is_none().then_some(out)
}

/// The version a release's JSON names, if it is newer than `current`.
pub fn newer(release: &str, current: &str) -> Option<String> {
    let release: serde_json::Value = serde_json::from_str(release).ok()?;
    let found = numbers(release["tag_name"].as_str()?)?;
    (found > numbers(current)?).then(|| format!("{}.{}.{}", found[0], found[1], found[2]))
}

/// Asks GitHub for the newest release, through the proxy the pages use. Nothing about the
/// person is sent, and nothing is downloaded or run.
pub fn check_for_update(proxy: Option<&str>) -> Option<String> {
    let text = crate::blocker::agent(proxy)?
        .get(LATEST)
        .header("User-Agent", "Featherfall")
        .call()
        .ok()?
        .body_mut()
        .with_config()
        .limit(1_000_000)
        .read_to_string()
        .ok()?;
    newer(&text, env!("CARGO_PKG_VERSION"))
}

/// An address as a QR code: the width in squares and an SVG path of the dark ones. Made
/// here; the address goes nowhere. `None` if it is too long for a code.
pub fn qr(url: &str) -> Option<(usize, String)> {
    use std::fmt::Write;
    let code = QrCode::new(url.as_bytes()).ok()?;
    let width = code.width();
    let mut path = String::new();
    for (i, colour) in code.to_colors().into_iter().enumerate() {
        if colour == Color::Dark {
            let _ = write!(path, "M{} {}h1v1h-1z", i % width, i / width);
        }
    }
    Some((width, path))
}

/// Shows only the text of an article over the page, or takes that away again. The text is
/// copied as text, never as the page's markup.
pub const READER: &str = "(()=>{const old=document.getElementById('ff-reader');if(old){old.remove();return}\
const text=e=>[...e.querySelectorAll('p')].reduce((n,p)=>n+p.innerText.length,0);\
const best=[...document.querySelectorAll('article,main,[role=main],body')].filter(e=>text(e)>200).sort((a,b)=>(a.tagName==='BODY')-(b.tagName==='BODY')||text(b)-text(a))[0];\
if(!best)return;\
const box=document.createElement('div');box.id='ff-reader';box.style.cssText='position:fixed;inset:0;z-index:2147483647;overflow:auto;background:#f6f1e7;color:#222;padding:40px 24px';\
const page=document.createElement('div');page.style.cssText='max-width:680px;margin:0 auto;font:19px/1.65 Georgia,serif';\
const add=(tag,words)=>{if(!words)return;const e=document.createElement(tag);e.textContent=words;e.style.cssText='margin:0 0 1em;color:#222;font-family:Georgia,serif;white-space:pre-wrap';page.append(e)};\
add('h1',(document.querySelector('h1')||{}).innerText||document.title);\
for(const e of best.querySelectorAll('h2,h3,p,li,blockquote,pre')){if(e.closest('nav,aside,footer,header')||e.parentElement.closest('li,blockquote'))continue;add(e.tagName==='H2'||e.tagName==='H3'?'h2':e.tagName==='PRE'?'pre':'p',e.innerText.trim())}\
box.append(page);document.documentElement.append(box)})()";

/// Makes the page's videos and sounds faster or slower by `by`, or normal when `by` is 0.
pub fn speed_script(by: f64) -> String {
    format!(
        "(()=>{{for(const m of document.querySelectorAll('video,audio')){{const r={by}===0?1:Math.min(4,Math.max(0.25,m.playbackRate+({by})));m.defaultPlaybackRate=r;m.playbackRate=r}}}})()"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_higher_version_is_newer() {
        let release = |tag: &str| format!("{{\"tag_name\":\"{tag}\"}}");
        assert_eq!(newer(&release("v0.3.0"), "0.2.9").as_deref(), Some("0.3.0"));
        assert_eq!(
            newer(&release("v0.10.0"), "0.9.0").as_deref(),
            Some("0.10.0")
        );
        for tag in [
            "v0.2.0",
            "v0.1.9",
            "nightly",
            "v1.0",
            "v1.0.0.1",
            "v1.0.0<b>",
        ] {
            assert_eq!(newer(&release(tag), "0.2.0"), None, "{tag}");
        }
        assert_eq!(newer("not json", "0.2.0"), None);
    }

    #[test]
    fn an_address_becomes_a_code() {
        let (width, path) = qr("https://example.com/").unwrap();
        assert_eq!(width, 25);
        assert!(path.starts_with("M0 0h1v1h-1z"));
        assert!(qr(&"a".repeat(5000)).is_none());
    }
}
