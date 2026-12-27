//! Decrypts the cookies of a Chrome-built browser, where it can be: it keeps its key
//! behind the system, not in its own files, so this is more work than reading its cookies
//! would otherwise be, and does not always succeed.
//!
//! Windows keeps the key in the browser's own `Local State` file, sealed with the account's
//! own Windows secret (DPAPI): no part of this needs a password, since the account that is
//! running Featherfall is the same one DPAPI seals to. macOS and Linux instead keep (or
//! would keep) the key in the system's keychain or secret service, under a name of the
//! browser's own; where that cannot be reached, the fixed key Chrome falls back to itself is
//! tried. Either way, a browser's cookies are only ever its own; nothing here crosses browsers.

use std::path::Path;

/// What unseals a browser's cookies on this computer, once it is found.
pub enum Key {
    /// Windows: AES-256-GCM, the key itself.
    Gcm(Vec<u8>),
    /// macOS and Linux: AES-128-CBC, the password a key is drawn from. On Windows nothing
    /// ever makes one of these; it is kept only so the shared decrypting code, and its
    /// tests, read the same on every system.
    #[cfg_attr(windows, allow(dead_code))]
    Cbc(Vec<u8>),
}

#[cfg_attr(windows, allow(dead_code))]
const SALT: &[u8] = b"saltysalt";
const IV: [u8; 16] = [b' '; 16];

/// The key a cookie value of this prefix (`v10`, `v11`, …) is sealed with, if it is known.
#[cfg_attr(windows, allow(dead_code))]
fn cbc_key(password: &[u8], iterations: u32) -> Vec<u8> {
    let mut key = [0u8; 16];
    pbkdf2::pbkdf2_hmac::<sha1::Sha1>(password, SALT, iterations, &mut key);
    key.to_vec()
}

/// What `user_data` (a browser's own folder, holding `Local State` and its profiles) gives
/// up its cookies' key as, on this computer. `None` where it cannot be had at all.
pub fn key(_user_data: &Path, _vault: &'static str) -> Option<Key> {
    #[cfg(windows)]
    return windows_key(_user_data);
    #[cfg(target_os = "macos")]
    return mac_key(_vault);
    #[cfg(target_os = "linux")]
    return linux_key(_vault);
    #[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
    None
}

#[cfg(windows)]
fn windows_key(user_data: &Path) -> Option<Key> {
    use windows::Win32::Foundation::LocalFree;
    use windows::Win32::Security::Cryptography::{CRYPT_INTEGER_BLOB, CryptUnprotectData};
    use windows::core::PWSTR;

    let state = std::fs::read(user_data.join("Local State")).ok()?;
    let state: serde_json::Value = serde_json::from_slice(&state).ok()?;
    let b64 = state["os_crypt"]["encrypted_key"].as_str()?;
    let sealed = base64::Engine::decode(&base64::engine::general_purpose::STANDARD, b64).ok()?;
    // Every key is sealed this way; the marker is not part of what DPAPI reads.
    let sealed = sealed.strip_prefix(b"DPAPI")?;
    // SAFETY: `input` is a blob DPAPI itself can read; the output it allocates is freed below.
    let key = unsafe {
        let input = CRYPT_INTEGER_BLOB {
            cbData: u32::try_from(sealed.len()).ok()?,
            pbData: sealed.as_ptr().cast_mut(),
        };
        let mut out = CRYPT_INTEGER_BLOB::default();
        if CryptUnprotectData(&input, None, None, None, None, 0, &mut out).is_err() {
            return None;
        }
        let bytes = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        let _ = LocalFree(Some(windows::Win32::Foundation::HLOCAL(out.pbData.cast())));
        bytes
    };
    let _ = PWSTR::null();
    Some(Key::Gcm(key))
}

/// Runs a command and waits for it, but never past `patience`: a desktop secret store this
/// cannot reach at all (a broken D-Bus, say) must not freeze the browser over one import.
/// `None` where it did not finish in time, was refused, or could not be started at all.
#[cfg(any(target_os = "macos", target_os = "linux"))]
fn bounded(mut command: std::process::Command, patience: std::time::Duration) -> Option<Vec<u8>> {
    use std::io::Read;
    use std::sync::mpsc;
    use std::time::Instant;
    let mut child = command
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .ok()?;
    let mut taken = child.stdout.take()?;
    let (sent, got) = mpsc::channel();
    std::thread::spawn(move || {
        let mut out = Vec::new();
        let _ = taken.read_to_end(&mut out);
        let _ = sent.send(out);
    });
    let started = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) if started.elapsed() < patience => {
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            Ok(None) | Err(_) => break None,
        }
    };
    let Some(status) = status else {
        let _ = child.kill();
        let _ = child.wait();
        return None;
    };
    // The pipe is already closed; the reader thread is at most an instant behind.
    got.recv_timeout(std::time::Duration::from_secs(2))
        .ok()
        .filter(|_| status.success())
}

#[cfg(target_os = "macos")]
fn mac_key(service: &'static str) -> Option<Key> {
    // Reading the browser's own keychain item; the system may ask the person to allow it,
    // which this waits for, but not past a minute.
    let mut command = std::process::Command::new("security");
    command.args(["find-generic-password", "-w", "-s", service]);
    let mut password = bounded(command, std::time::Duration::from_secs(60))?;
    while password.last().is_some_and(|b| b == &b'\n' || b == &b'\r') {
        password.pop();
    }
    Some(Key::Cbc(cbc_key(&password, 1003)))
}

#[cfg(target_os = "linux")]
fn linux_key(application: &'static str) -> Option<Key> {
    // The browser's own key, kept by the desktop's secret service, if one is running and
    // unlocked. Where it is not (no keyring, or Chrome asked to skip it), Chrome itself
    // falls back to this fixed password, which is tried only once that lookup fails or
    // takes too long (a keyring this cannot reach at all must not freeze the browser).
    let mut command = std::process::Command::new("secret-tool");
    command.args(["lookup", "application", application]);
    let found = bounded(command, std::time::Duration::from_secs(5));
    let mut password = found.unwrap_or_else(|| b"peanuts".to_vec());
    while password.last().is_some_and(|b| b == &b'\n' || b == &b'\r') {
        password.pop();
    }
    Some(Key::Cbc(cbc_key(&password, 1)))
}

/// Unseals one cookie's value, where `key` is of the kind that made it.
pub fn decrypt(key: &Key, blob: &[u8]) -> Option<Vec<u8>> {
    let version = blob.get(..3)?;
    if !matches!(version, b"v10" | b"v11") {
        // Not sealed at all, or sealed a newer way this does not yet read.
        return (!blob.is_empty() && version != b"v20").then(|| blob.to_vec());
    }
    let body = &blob[3..];
    match key {
        Key::Gcm(key) => {
            #[cfg(windows)]
            {
                use aes_gcm::aead::Aead;
                use aes_gcm::{Aes256Gcm, KeyInit, Nonce};
                let (nonce, rest) = body.split_at_checked(12)?;
                let nonce = Nonce::try_from(nonce).ok()?;
                let cipher = Aes256Gcm::new_from_slice(key).ok()?;
                cipher.decrypt(&nonce, rest).ok()
            }
            #[cfg(not(windows))]
            {
                let _ = key;
                None
            }
        }
        Key::Cbc(key) => {
            use aes::Aes128;
            use aes::cipher::{BlockModeDecrypt, KeyIvInit, block_padding::Pkcs7};
            use cbc::Decryptor;
            let cipher = Decryptor::<Aes128>::new_from_slices(key, &IV).ok()?;
            let mut body = body.to_vec();
            cipher
                .decrypt_padded::<Pkcs7>(&mut body)
                .ok()
                .map(<[u8]>::to_vec)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_sealed_with_the_fixed_password_comes_back() {
        use aes::Aes128;
        use aes::cipher::{BlockModeEncrypt, KeyIvInit, block_padding::Pkcs7};
        use cbc::Encryptor;
        let key = cbc_key(b"peanuts", 1);
        let plain = b"a cookie's value";
        let mut buf = plain.to_vec();
        buf.resize(plain.len() + 16, 0);
        let sealed = Encryptor::<Aes128>::new_from_slices(&key, &IV)
            .unwrap()
            .encrypt_padded::<Pkcs7>(&mut buf, plain.len())
            .unwrap()
            .to_vec();
        let mut blob = b"v10".to_vec();
        blob.extend(sealed);
        assert_eq!(decrypt(&Key::Cbc(key), &blob).unwrap(), plain);
    }

    #[test]
    fn a_value_from_before_sealing_existed_is_given_back_as_it_is() {
        assert_eq!(
            decrypt(&Key::Cbc(cbc_key(b"x", 1)), b"plain text").unwrap(),
            b"plain text"
        );
        assert!(decrypt(&Key::Cbc(cbc_key(b"x", 1)), b"").is_none());
        assert!(decrypt(&Key::Cbc(cbc_key(b"x", 1)), b"v20later").is_none());
    }

    #[cfg(windows)]
    #[test]
    fn the_browser_s_own_key_in_local_state_is_read_and_unsealed() {
        use windows::Win32::Foundation::LocalFree;
        use windows::Win32::Security::Cryptography::{CRYPT_INTEGER_BLOB, CryptProtectData};
        let raw = b"a made-up 32-byte master key....".to_vec();
        // SAFETY: as in `windows_key`, reversed: seals what it will unseal.
        let sealed = unsafe {
            let input = CRYPT_INTEGER_BLOB {
                cbData: raw.len() as u32,
                pbData: raw.as_ptr().cast_mut(),
            };
            let mut out = CRYPT_INTEGER_BLOB::default();
            assert!(CryptProtectData(&input, None, None, None, None, 0, &mut out).is_ok());
            let bytes = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
            let _ = LocalFree(Some(windows::Win32::Foundation::HLOCAL(out.pbData.cast())));
            bytes
        };
        let mut marked = b"DPAPI".to_vec();
        marked.extend(sealed);
        let b64 = base64::Engine::encode(&base64::engine::general_purpose::STANDARD, &marked);
        let folder = std::env::temp_dir().join(format!("ff-chromekey-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(
            folder.join("Local State"),
            serde_json::json!({"os_crypt": {"encrypted_key": b64}}).to_string(),
        )
        .unwrap();
        let Some(Key::Gcm(found)) = windows_key(&folder) else {
            panic!("no key found");
        };
        assert_eq!(found, raw);
        std::fs::remove_dir_all(folder).unwrap();
    }
}
