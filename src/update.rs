//! Updates from the project's GitHub releases: what is out, and fetching its setup file so
//! that only exactly the named file is ever kept. Nothing is run from here.

use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use sha2::{Digest, Sha256};

/// The page of the newest release, for a person to look at.
pub const RELEASES: &str = "https://github.com/Showmehun2/featherfall/releases/latest";
/// What GitHub says about it.
pub const LATEST: &str = "https://api.github.com/repos/Showmehun2/featherfall/releases/latest";
/// Where the releases' files are.
pub const FILES: &str = "https://github.com/Showmehun2/featherfall/releases/download";
const SETUP: &str = "FeatherfallSetup.exe";
/// The file of a release that is for this system, where there is no setup to run: a newer
/// version is only told of there, and only if the release has something to get.
pub const OWN_FILE: Option<&str> = if cfg!(windows) {
    None
} else if cfg!(target_os = "macos") {
    Some("featherfall-mac.zip")
} else {
    Some("featherfall-linux-x86_64.tar.gz")
};
/// More than a setup file will ever need.
const LARGEST: u64 = 100_000_000;

/// What a release says about its setup file.
#[derive(Debug, Clone, PartialEq)]
pub struct Setup {
    pub url: String,
    pub size: u64,
    /// The SHA-256 of the file, in small hex.
    pub sha256: String,
}

/// A newer version.
#[derive(Debug, Clone, PartialEq)]
pub struct Release {
    pub version: String,
    /// Its setup file, if the release has one that can be checked.
    pub setup: Option<Setup>,
}

/// What of a newer release is for a system that gets `own` and installs it by hand.
pub fn for_system(answer: &str, mut release: Release, own: Option<&str>) -> Option<Release> {
    let Some(own) = own else {
        return Some(release);
    };
    let found: serde_json::Value = serde_json::from_str(answer).ok()?;
    found["assets"]
        .as_array()?
        .iter()
        .any(|file| file["name"] == own)
        .then(|| {
            release.setup = None;
            release
        })
}

fn numbers(version: &str) -> Option<[u32; 3]> {
    let mut parts = version.trim().trim_start_matches('v').split('.');
    let out = [
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
    ];
    parts.next().is_none().then_some(out)
}

/// The release a GitHub answer describes, if it is newer than `current`. The setup file is
/// looked for under `files`, whatever address the answer gives.
pub fn newer(answer: &str, current: &str, files: &str) -> Option<Release> {
    let release: serde_json::Value = serde_json::from_str(answer).ok()?;
    let tag = release["tag_name"].as_str()?;
    let found = numbers(tag)?;
    if found <= numbers(current)? {
        return None;
    }
    let version = format!("{}.{}.{}", found[0], found[1], found[2]);
    // Only a tag that is exactly the version goes into an address.
    let exact = tag.strip_prefix('v').unwrap_or(tag) == version;
    let setup = release["assets"]
        .as_array()
        .and_then(|all| all.iter().find(|a| a["name"] == SETUP))
        .filter(|_| exact)
        .and_then(|file| {
            let size = file["size"]
                .as_u64()
                .filter(|s| (1..=LARGEST).contains(s))?;
            let sha256 = file["digest"]
                .as_str()?
                .strip_prefix("sha256:")?
                .to_ascii_lowercase();
            (sha256.len() == 64 && sha256.bytes().all(|b| b.is_ascii_hexdigit())).then(|| Setup {
                url: format!("{files}/{tag}/{SETUP}"),
                size,
                sha256,
            })
        });
    Some(Release { version, setup })
}

/// Writes what `from` gives to `to`, only if it is exactly what the release named.
pub fn save(from: impl Read, setup: &Setup, to: &Path) -> io::Result<()> {
    let part = to.with_extension("part");
    let kept = write(from, setup, &part).and_then(|()| std::fs::rename(&part, to));
    if kept.is_err() {
        let _ = std::fs::remove_file(&part);
    }
    kept
}

fn write(from: impl Read, setup: &Setup, part: &Path) -> io::Result<()> {
    let mut file = std::fs::File::create(part)?;
    let mut hash = Sha256::new();
    let mut length = 0;
    // One byte more than the size is enough to know it is too long.
    let mut from = from.take(setup.size + 1);
    let mut block = [0; 65536];
    loop {
        let read = from.read(&mut block)?;
        if read == 0 {
            break;
        }
        length += read as u64;
        hash.update(&block[..read]);
        file.write_all(&block[..read])?;
    }
    let found: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
    if length != setup.size || found != setup.sha256 {
        return Err(io::Error::other("not the file the release named"));
    }
    file.sync_all()
}

/// Asks GitHub for the newest release, through the proxy the pages use. Nothing about the
/// person is sent.
pub fn check(proxy: Option<&str>, latest: &str, files: &str) -> Option<Release> {
    let text = crate::blocker::agent(proxy)?
        .get(latest)
        .header("User-Agent", "Featherfall")
        .call()
        .ok()?
        .body_mut()
        .with_config()
        .limit(1_000_000)
        .read_to_string()
        .ok()?;
    let release = newer(&text, env!("CARGO_PKG_VERSION"), files)?;
    for_system(&text, release, OWN_FILE)
}

/// Fetches the setup file into `folder` and checks it against what the release said.
pub fn download(setup: &Setup, proxy: Option<&str>, folder: &Path) -> io::Result<PathBuf> {
    std::fs::create_dir_all(folder)?;
    let to = folder.join(SETUP);
    let agent = crate::blocker::agent(proxy).ok_or_else(|| io::Error::other("bad proxy"))?;
    let mut answer = agent
        .get(&setup.url)
        .header("User-Agent", "Featherfall")
        .config()
        // A redirect must not leave HTTPS. Only the tests' own server is not HTTPS.
        .https_only(setup.url.starts_with("https://"))
        .timeout_global(Some(Duration::from_secs(600)))
        .build()
        .call()
        .map_err(io::Error::other)?;
    save(answer.body_mut().as_reader(), setup, &to)?;
    Ok(to)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILES: &str = "https://example.com/download";

    fn answer(tag: &str, name: &str, size: u64, digest: &str) -> String {
        serde_json::json!({"tag_name": tag, "assets": [{
            "name": name, "size": size, "digest": digest,
            "browser_download_url": "https://elsewhere.example/x.exe",
        }]})
        .to_string()
    }

    #[test]
    fn only_a_higher_version_is_newer() {
        let release = |tag: &str| format!("{{\"tag_name\":\"{tag}\"}}");
        let version = |tag: &str, current| newer(&release(tag), current, FILES).map(|r| r.version);
        assert_eq!(version("v0.3.0", "0.2.9").as_deref(), Some("0.3.0"));
        assert_eq!(version("v0.10.0", "0.9.0").as_deref(), Some("0.10.0"));
        for tag in [
            "v0.2.0",
            "v0.1.9",
            "nightly",
            "v1.0",
            "v1.0.0.1",
            "v1.0.0<b>",
        ] {
            assert_eq!(version(tag, "0.2.0"), None, "{tag}");
        }
        assert_eq!(newer("not json", "0.2.0", FILES), None);
    }

    #[test]
    fn the_setup_file_of_a_newer_release_is_found_under_our_own_address() {
        let hex = "ab".repeat(32);
        let text = answer(
            "v0.5.0",
            "FeatherfallSetup.exe",
            5,
            &format!("sha256:{hex}"),
        );
        let setup = newer(&text, "0.4.0", FILES).and_then(|r| r.setup).unwrap();
        assert_eq!(
            setup.url,
            "https://example.com/download/v0.5.0/FeatherfallSetup.exe"
        );
        assert_eq!((setup.size, setup.sha256), (5, hex));
    }

    #[test]
    fn a_file_that_cannot_be_checked_is_not_offered() {
        let good = format!("sha256:{}", "ab".repeat(32));
        let setup = "FeatherfallSetup.exe";
        for (tag, name, size, digest) in [
            ("v0.5.0", "Other.exe", 5, good.as_str()),
            ("v0.5.0", setup, 0, good.as_str()),
            ("v0.5.0", setup, 200_000_000, good.as_str()),
            ("v0.5.0", setup, 5, ""),
            ("v0.5.0", setup, 5, "sha256:abc"),
            (
                "v0.5.0",
                setup,
                5,
                "md5:0123456789012345678901234567890101234567890123456789012345678901",
            ),
            // A tag that is not quite a version could name another address.
            (" v0.5.0", setup, 5, good.as_str()),
        ] {
            let found = newer(&answer(tag, name, size, digest), "0.4.0", FILES).unwrap();
            assert_eq!(found.setup, None, "{tag} {name} {size} {digest}");
        }
    }

    #[test]
    fn another_system_is_told_only_of_a_release_with_a_file_for_it() {
        let digest = format!("sha256:{}", "ab".repeat(32));
        let text = answer("v0.5.0", "featherfall-mac.zip", 5, &digest);
        let release = || newer(&text, "0.4.0", FILES).unwrap();
        let told = for_system(&text, release(), Some("featherfall-mac.zip")).unwrap();
        assert_eq!((told.version.as_str(), told.setup), ("0.5.0", None));
        assert_eq!(
            for_system(&text, release(), Some("featherfall-linux-x86_64.tar.gz")),
            None
        );
        // Windows takes it as it is.
        assert_eq!(for_system(&text, release(), None), Some(release()));
    }

    #[test]
    fn only_exactly_the_named_file_is_kept() {
        let folder = std::env::temp_dir().join(format!("ff-update-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let to = folder.join("FeatherfallSetup.exe");
        let setup = Setup {
            url: String::new(),
            size: 5,
            // Of the word "setup".
            sha256: "8fb6d5f37e8055ce720bd0b1d56587f88c0071f285966ba17e72b2b12672aa73".into(),
        };
        for wrong in [&b"setu"[..], b"setup!", b"SETUP"] {
            assert!(save(wrong, &setup, &to).is_err(), "{wrong:?}");
            assert_eq!(
                std::fs::read_dir(&folder).unwrap().count(),
                0,
                "nothing is left"
            );
        }
        save(&b"setup"[..], &setup, &to).unwrap();
        assert_eq!(std::fs::read(&to).unwrap(), b"setup");
        std::fs::remove_dir_all(folder).unwrap();
    }
}
