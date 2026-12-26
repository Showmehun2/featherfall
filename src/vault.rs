//! The password vault: the logins, kept only on this computer and only encrypted, with a key
//! made from the person's master password (Argon2id, then XChaCha20-Poly1305).
//!
//! The file is a header (what it is, how the key is made, the salt and the nonce) and the
//! encrypted logins. The header is authenticated along with them.

use std::io::Write;
use std::path::{Path, PathBuf};

use argon2::{Algorithm, Argon2, Params, Version};
use chacha20poly1305::aead::{Aead, Payload};
use chacha20poly1305::{KeyInit, XChaCha20Poly1305};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use zeroize::{Zeroize, Zeroizing};

pub mod session;

/// Shortest master password taken.
pub const SHORTEST: usize = 8;
const MAGIC: &[u8] = b"FFPW\x01";
/// Magic, three numbers of the cost, salt, nonce.
const HEADER: usize = MAGIC.len() + 3 * 4 + 16 + 24;
/// The file beside the vault that a recovery key opens: it holds the vault's own key, sealed.
const RECOVERY: &str = "rec";
const RECOVERY_MAGIC: &[u8] = b"FFPR\x01";
const RECOVERY_HEADER: usize = RECOVERY_MAGIC.len() + 3 * 4 + 16 + 24;
/// The letters of a recovery key: none that can be taken for another.
const LETTERS: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
/// Most logins kept, and the longest name or password.
const MOST: usize = 5000;
const LONGEST: usize = 2000;

/// How hard the key is to make, and so to guess: memory in KiB, passes and lanes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cost {
    pub memory: u32,
    pub passes: u32,
    pub lanes: u32,
}

/// Takes a fraction of a second on a desktop, and 64 MB for that long.
pub const COST: Cost = Cost {
    memory: 64 * 1024,
    passes: 3,
    lanes: 1,
};

impl Cost {
    /// The three numbers as a file's header has them.
    fn read(numbers: &[u8]) -> Option<Cost> {
        let number = |i: usize| {
            u32::from_le_bytes([numbers[i], numbers[i + 1], numbers[i + 2], numbers[i + 3]])
        };
        let cost = Cost {
            memory: number(0),
            passes: number(4),
            lanes: number(8),
        };
        cost.sane().then_some(cost)
    }

    /// A tampered file must not make the browser take all of the computer's memory or time.
    fn sane(self) -> bool {
        self.lanes >= 1
            && self.lanes <= 16
            && self.passes >= 1
            && self.passes <= 20
            && self.memory >= 8 * self.lanes
            && self.memory <= 1024 * 1024
    }
}

#[derive(Debug, PartialEq)]
pub enum Error {
    Exists,
    TooShort,
    Wrong,
    WrongKey,
    Damaged,
    Disk,
    Full,
    NotALogin,
    NotAList,
    Locked,
    Elsewhere,
    NotSecure,
    Certificate,
}

impl Error {
    /// What the person is told.
    pub fn words(&self) -> &'static str {
        match self {
            Error::Exists => "There are saved passwords already.",
            Error::TooShort => "Use at least 8 characters.",
            Error::Wrong => "Wrong password.",
            Error::WrongKey => "That is not the recovery key.",
            Error::Damaged => "The password file is damaged.",
            Error::Disk => "Could not write the password file.",
            Error::Full => "No room for more passwords.",
            Error::NotALogin => "A website and a password are needed.",
            Error::NotAList => {
                "That is not a password list. Use a .csv file or an unencrypted Bitwarden .json."
            }
            Error::Locked => "Unlock your passwords first.",
            Error::Elsewhere => "That login is not for this page.",
            Error::NotSecure => "Open a secure (https) page first.",
            Error::Certificate => {
                "This site's certificate is not valid. Nothing is filled in or saved here."
            }
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Login {
    pub id: u64,
    pub site: String,
    pub user: String,
    pub password: String,
}

/// What an import did.
#[derive(Debug, Default, PartialEq)]
pub struct Imported {
    pub added: usize,
    pub updated: usize,
    pub skipped: usize,
}

impl Drop for Login {
    fn drop(&mut self) {
        self.user.zeroize();
        self.password.zeroize();
    }
}

#[derive(Default, Serialize, Deserialize)]
struct Data {
    next: u64,
    logins: Vec<Login>,
}

enum Put {
    Added,
    Updated,
    Same,
}

/// An unlocked vault.
pub struct Vault {
    file: PathBuf,
    key: Zeroizing<[u8; 32]>,
    cost: Cost,
    salt: [u8; 16],
    data: Data,
}

/// The site a login or a page is for: its host, lower case and without "www.". `None` if it
/// names no website.
pub fn site_of(address: &str) -> Option<String> {
    let text = address.trim();
    let rest = match text.split_once("://") {
        Some((scheme, rest))
            if ["http", "https"]
                .iter()
                .any(|s| scheme.eq_ignore_ascii_case(s)) =>
        {
            rest
        }
        Some(_) => return None,
        None => text,
    };
    // Browsers read "\" as "/" here, so it ends the host too.
    let authority = rest.split(['/', '\\', '?', '#']).next().unwrap_or_default();
    // What stands before an "@" is a name to sign in with, not where one goes.
    let host = authority.rsplit('@').next().unwrap_or_default();
    let host = host.split(':').next().unwrap_or_default();
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    let host = host.strip_prefix("www.").unwrap_or(&host);
    let named = host == "localhost" || host.contains('.');
    (named && !host.contains(|c: char| c.is_whitespace() || c == ',')).then(|| host.to_string())
}

/// The site of a page that passwords may go to and come from: only over https.
fn secure_site(page: &str) -> Option<String> {
    page.starts_with("https://")
        .then(|| site_of(page))
        .flatten()
}

fn derive(master: &str, salt: &[u8], cost: Cost) -> Result<Zeroizing<[u8; 32]>, Error> {
    let params =
        Params::new(cost.memory, cost.passes, cost.lanes, Some(32)).map_err(|_| Error::Damaged)?;
    let mut key = Zeroizing::new([0u8; 32]);
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
        .hash_password_into(master.as_bytes(), salt, key.as_mut_slice())
        .map_err(|_| Error::Damaged)?;
    Ok(key)
}

/// Where a file is written before it takes the place of `path`.
fn part(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(".part");
    name.into()
}

/// A recovery key as it was made, however it was typed: without spaces or dashes, in capitals,
/// and with the letters that are not used read as the ones they look like.
fn plain_code(code: &str) -> Zeroizing<String> {
    Zeroizing::new(
        code.chars()
            .filter(char::is_ascii_alphanumeric)
            .map(|c| match c.to_ascii_uppercase() {
                'O' => '0',
                'I' | 'L' => '1',
                c => c,
            })
            .collect(),
    )
}

/// Writes beside the file and renames, so that there is never half a vault.
fn replace(path: &Path, bytes: &[u8]) -> Result<(), Error> {
    let part = part(path);
    let write = || {
        let mut file = std::fs::File::create(&part)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        std::fs::rename(&part, path)
    };
    write().map_err(|_| Error::Disk)
}

impl Vault {
    pub fn exists(file: &Path) -> bool {
        file.exists() || file.with_extension("bak").exists()
    }

    /// Deletes the file, the copy beside it and whatever was left half written: for a
    /// forgotten master password.
    pub fn wipe(file: &Path) -> Result<(), Error> {
        let copy = file.with_extension("bak");
        let mut done = Ok(());
        let rec = file.with_extension(RECOVERY);
        for path in [file, &copy, &rec, &part(file), &part(&copy), &part(&rec)] {
            // All of them are tried, whichever cannot be deleted.
            if let Err(e) = std::fs::remove_file(path)
                && e.kind() != std::io::ErrorKind::NotFound
            {
                done = Err(Error::Disk);
            }
        }
        done
    }

    pub fn create(file: &Path, master: &str, cost: Cost) -> Result<Vault, Error> {
        if Vault::exists(file) {
            return Err(Error::Exists);
        }
        if master.chars().count() < SHORTEST {
            return Err(Error::TooShort);
        }
        let mut salt = [0; 16];
        getrandom::fill(&mut salt).map_err(|_| Error::Disk)?;
        let vault = Vault {
            file: file.into(),
            key: derive(master, &salt, cost)?,
            cost,
            salt,
            data: Data::default(),
        };
        vault.save()?;
        Ok(vault)
    }

    /// Unlocks the vault, from the copy beside the file if the file itself cannot be read.
    pub fn open(file: &Path, master: &str) -> Result<Vault, Error> {
        let mut said = Error::Damaged;
        for path in [file.to_path_buf(), file.with_extension("bak")] {
            let Ok(bytes) = std::fs::read(path) else {
                continue;
            };
            match Vault::read(file, &bytes, master) {
                Ok(vault) => return Ok(vault),
                Err(Error::Wrong) => said = Error::Wrong,
                Err(_) => {}
            }
        }
        Err(said)
    }

    fn read(file: &Path, bytes: &[u8], master: &str) -> Result<Vault, Error> {
        Vault::read_with(file, bytes, |salt, cost| derive(master, salt, cost))
    }

    /// Reads a vault with the key that `key` gives for its salt and cost.
    fn read_with(
        file: &Path,
        bytes: &[u8],
        key: impl FnOnce(&[u8; 16], Cost) -> Result<Zeroizing<[u8; 32]>, Error>,
    ) -> Result<Vault, Error> {
        let (header, sealed) = bytes.split_at_checked(HEADER).ok_or(Error::Damaged)?;
        if !header.starts_with(MAGIC) {
            return Err(Error::Damaged);
        }
        let (numbers, rest) = header[MAGIC.len()..].split_at(3 * 4);
        let cost = Cost::read(numbers).ok_or(Error::Damaged)?;
        let salt: [u8; 16] = rest[..16].try_into().map_err(|_| Error::Damaged)?;
        let nonce: [u8; 24] = rest[16..].try_into().map_err(|_| Error::Damaged)?;
        let key = key(&salt, cost)?;
        let plain = XChaCha20Poly1305::new((&*key).into())
            .decrypt(
                (&nonce).into(),
                Payload {
                    msg: sealed,
                    aad: header,
                },
            )
            .map(Zeroizing::new)
            .map_err(|_| Error::Wrong)?;
        let data = serde_json::from_slice(&plain).map_err(|_| Error::Damaged)?;
        Ok(Vault {
            file: file.into(),
            key,
            cost,
            salt,
            data,
        })
    }

    pub fn has_recovery(file: &Path) -> bool {
        file.with_extension(RECOVERY).exists()
    }

    /// Makes a new recovery key, which takes the place of any before it. It is returned to be
    /// written down and kept nowhere here.
    pub fn recovery_key(&self) -> Result<Zeroizing<String>, Error> {
        let mut random = Zeroizing::new([0u8; 24]);
        getrandom::fill(&mut *random).map_err(|_| Error::Disk)?;
        let mut code = Zeroizing::new(String::new());
        for (i, byte) in random.iter().enumerate() {
            if i > 0 && i % 4 == 0 {
                code.push('-');
            }
            // 32 divides 256, so every letter is as likely as another.
            code.push(LETTERS[usize::from(byte % 32)] as char);
        }
        self.seal_key(&code)?;
        Ok(code)
    }

    /// Writes the vault's key beside it, sealed with the recovery key.
    fn seal_key(&self, code: &str) -> Result<(), Error> {
        let mut salt = [0; 16];
        let mut nonce = [0; 24];
        getrandom::fill(&mut salt).map_err(|_| Error::Disk)?;
        getrandom::fill(&mut nonce).map_err(|_| Error::Disk)?;
        let sealer = derive(&plain_code(code), &salt, self.cost)?;
        let mut out = RECOVERY_MAGIC.to_vec();
        for number in [self.cost.memory, self.cost.passes, self.cost.lanes] {
            out.extend(number.to_le_bytes());
        }
        out.extend(salt);
        out.extend(nonce);
        let sealed = XChaCha20Poly1305::new((&*sealer).into())
            .encrypt(
                (&nonce).into(),
                Payload {
                    msg: &*self.key,
                    aad: &out,
                },
            )
            .map_err(|_| Error::Disk)?;
        out.extend(sealed);
        replace(&self.file.with_extension(RECOVERY), &out)
    }

    /// Opens the vault with the recovery key and gives it a new master password. The
    /// recovery key goes on working.
    pub fn recover(file: &Path, code: &str, master: &str) -> Result<Vault, Error> {
        if master.chars().count() < SHORTEST {
            return Err(Error::TooShort);
        }
        let bytes = std::fs::read(file.with_extension(RECOVERY)).map_err(|_| Error::WrongKey)?;
        let (header, sealed) = bytes
            .split_at_checked(RECOVERY_HEADER)
            .ok_or(Error::Damaged)?;
        if !header.starts_with(RECOVERY_MAGIC) {
            return Err(Error::Damaged);
        }
        let (numbers, rest) = header[RECOVERY_MAGIC.len()..].split_at(3 * 4);
        let cost = Cost::read(numbers).ok_or(Error::Damaged)?;
        let salt: [u8; 16] = rest[..16].try_into().map_err(|_| Error::Damaged)?;
        let nonce: [u8; 24] = rest[16..].try_into().map_err(|_| Error::Damaged)?;
        let sealer = derive(&plain_code(code), &salt, cost)?;
        let old = XChaCha20Poly1305::new((&*sealer).into())
            .decrypt(
                (&nonce).into(),
                Payload {
                    msg: sealed,
                    aad: header,
                },
            )
            .map(Zeroizing::new)
            .map_err(|_| Error::WrongKey)?;
        let old: Zeroizing<[u8; 32]> =
            Zeroizing::new(old.as_slice().try_into().map_err(|_| Error::Damaged)?);
        let mut vault = [file.to_path_buf(), file.with_extension("bak")]
            .into_iter()
            .filter_map(|path| std::fs::read(path).ok())
            .find_map(|bytes| Vault::read_with(file, &bytes, |_, _| Ok(old.clone())).ok())
            .ok_or(Error::Damaged)?;
        getrandom::fill(&mut vault.salt).map_err(|_| Error::Disk)?;
        vault.key = derive(master, &vault.salt, vault.cost)?;
        // The recovery file first: should the vault not be written, it is made again from
        // the same key the next time, and nothing is lost.
        let before = bytes.clone();
        vault.seal_key(code)?;
        if let Err(e) = vault.save() {
            let _ = replace(&file.with_extension(RECOVERY), &before);
            return Err(e);
        }
        Ok(vault)
    }

    fn save(&self) -> Result<(), Error> {
        // A nonce of this size may be drawn at random every time.
        let mut nonce = [0; 24];
        getrandom::fill(&mut nonce).map_err(|_| Error::Disk)?;
        let mut out = MAGIC.to_vec();
        for number in [self.cost.memory, self.cost.passes, self.cost.lanes] {
            out.extend(number.to_le_bytes());
        }
        out.extend(self.salt);
        out.extend(nonce);
        let plain = Zeroizing::new(serde_json::to_vec(&self.data).map_err(|_| Error::Disk)?);
        let sealed = XChaCha20Poly1305::new((&*self.key).into())
            .encrypt(
                (&nonce).into(),
                Payload {
                    msg: &plain,
                    aad: &out,
                },
            )
            .map_err(|_| Error::Disk)?;
        out.extend(sealed);
        replace(&self.file, &out)?;
        replace(&self.file.with_extension("bak"), &out)
    }

    pub fn logins(&self) -> &[Login] {
        &self.data.logins
    }

    pub fn login(&self, id: u64) -> Option<&Login> {
        self.data.logins.iter().find(|l| l.id == id)
    }

    /// The logins a page may be offered: its own site's, and only over https.
    pub fn matching(&self, page: &str) -> Vec<&Login> {
        let Some(site) = secure_site(page) else {
            return Vec::new();
        };
        self.data.logins.iter().filter(|l| l.site == site).collect()
    }

    fn put(&mut self, site: &str, user: &str, password: &str) -> Result<Put, Error> {
        let site = site_of(site).ok_or(Error::NotALogin)?;
        if password.is_empty() || user.len() > LONGEST || password.len() > LONGEST {
            return Err(Error::NotALogin);
        }
        let logins = &mut self.data.logins;
        if let Some(login) = logins.iter_mut().find(|l| l.site == site && l.user == user) {
            if login.password == password {
                return Ok(Put::Same);
            }
            login.password.zeroize();
            login.password = password.into();
            return Ok(Put::Updated);
        }
        if logins.len() >= MOST {
            return Err(Error::Full);
        }
        self.data.next += 1;
        logins.push(Login {
            id: self.data.next,
            site,
            user: user.into(),
            password: password.into(),
        });
        Ok(Put::Added)
    }

    /// Keeps a login; the same name on the same site gets the new password.
    pub fn add(&mut self, site: &str, user: &str, password: &str) -> Result<(), Error> {
        self.put(site, user, password)?;
        self.save()
    }

    pub fn remove(&mut self, id: u64) -> Result<(), Error> {
        self.data.logins.retain(|l| l.id != id);
        self.save()
    }

    /// Takes in the passwords another browser or manager exported.
    pub fn import(&mut self, text: &str) -> Result<Imported, Error> {
        let mut done = Imported::default();
        for [site, user, password] in read_export(text)? {
            match self.put(&site, &user, &password) {
                Ok(Put::Added) => done.added += 1,
                Ok(Put::Updated) => done.updated += 1,
                Ok(Put::Same) => {}
                Err(_) => done.skipped += 1,
            }
        }
        self.save()?;
        Ok(done)
    }
}

/// Where an entry's login belongs, given all that it has for an address: the first that names
/// a website, or else the entry's name, which may be one. But an entry for something else,
/// such as an app ("android://…"), belongs to no site, whatever its name reads like.
fn belongs<'a>(addresses: impl Iterator<Item = &'a str>, name: &'a str) -> &'a str {
    let mut other = false;
    // Some put several addresses into one cell.
    for address in addresses.flat_map(|a| a.split([',', '\n'])) {
        if site_of(address).is_some() {
            return address;
        }
        other |= address.split_once("://").is_some_and(|(scheme, _)| {
            !["http", "https"]
                .iter()
                .any(|s| scheme.trim().eq_ignore_ascii_case(s))
        });
    }
    if other { "" } else { name }
}

/// The site, name and password of every entry of an export that has a password.
fn read_export(text: &str) -> Result<Vec<[String; 3]>, Error> {
    let text = text.trim_start_matches('\u{feff}').trim_start();
    if text.len() > 4 * 1024 * 1024 {
        return Err(Error::NotAList);
    }
    if text.starts_with('{') {
        return read_bitwarden(text);
    }
    let rows = rows(text);
    let head: Vec<String> = rows
        .first()
        .map(|r| r.iter().map(|h| h.trim().to_ascii_lowercase()).collect())
        .unwrap_or_default();
    let column = |names: &[&str]| names.iter().find_map(|n| head.iter().position(|h| h == n));
    let password = column(&["password", "login_password"]).ok_or(Error::NotAList)?;
    let address = column(&[
        "url",
        "login_uri",
        "website",
        "web site",
        "uri",
        "login url",
    ]);
    let title = column(&["name", "title", "account"]);
    if address.is_none() && title.is_none() {
        return Err(Error::NotAList);
    }
    let user = column(&[
        "username",
        "login_username",
        "user name",
        "login name",
        "user",
        "login",
        "email",
    ]);
    let mut out = Vec::new();
    for row in &rows[1..] {
        let cell = |at: Option<usize>| at.and_then(|i| row.get(i)).map_or("", String::as_str);
        let secret = cell(Some(password));
        if secret.is_empty() {
            continue;
        }
        let site = belongs([cell(address)].into_iter(), cell(title));
        out.push([site.into(), cell(user).into(), secret.into()]);
    }
    Ok(out)
}

fn read_bitwarden(text: &str) -> Result<Vec<[String; 3]>, Error> {
    let file: Value = serde_json::from_str(text).map_err(|_| Error::NotAList)?;
    if file["encrypted"] == true {
        return Err(Error::NotAList);
    }
    let items = file["items"].as_array().ok_or(Error::NotAList)?;
    let entry = |item: &Value| {
        let login = &item["login"];
        let password = login["password"].as_str().filter(|p| !p.is_empty())?;
        let addresses = login["uris"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|u| u["uri"].as_str());
        let site = belongs(addresses, item["name"].as_str().unwrap_or_default());
        let user = login["username"].as_str().unwrap_or_default();
        Some([site.into(), user.into(), password.into()])
    };
    Ok(items.iter().filter_map(entry).collect())
}

/// The cells of a comma-separated file: quoted cells may hold commas, quotes and line ends.
fn rows(text: &str) -> Vec<Vec<String>> {
    let (mut rows, mut row, mut cell) = (Vec::new(), Vec::new(), String::new());
    let mut quoted = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' if quoted && chars.peek() == Some(&'"') => {
                cell.push('"');
                chars.next();
            }
            '"' if quoted => quoted = false,
            _ if quoted => cell.push(c),
            '"' if cell.is_empty() => quoted = true,
            ',' => row.push(std::mem::take(&mut cell)),
            '\r' => {}
            '\n' => {
                row.push(std::mem::take(&mut cell));
                rows.push(std::mem::take(&mut row));
            }
            _ => cell.push(c),
        }
    }
    if !cell.is_empty() || !row.is_empty() {
        row.push(cell);
        rows.push(row);
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Cheap, so that the tests are quick.
    const WEAK: Cost = Cost {
        memory: 64,
        passes: 1,
        lanes: 1,
    };
    const MASTER: &str = "a long master password";

    /// An empty folder of this test's own, and the vault's place in it.
    fn place(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("ff-vault-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir.join("passwords.vault")
    }

    fn fresh(name: &str) -> (PathBuf, Vault) {
        let file = place(name);
        let vault = Vault::create(&file, MASTER, WEAK).unwrap();
        (file, vault)
    }

    fn all(vault: &Vault) -> Vec<(&str, &str, &str)> {
        vault
            .logins()
            .iter()
            .map(|l| (l.site.as_str(), l.user.as_str(), l.password.as_str()))
            .collect()
    }

    #[test]
    fn what_is_saved_comes_back_and_nothing_of_it_can_be_read_in_the_file() {
        let (file, mut vault) = fresh("roundtrip");
        vault
            .add(
                "https://accounts.example.com/login?x=1",
                "feather@mail.test",
                "s3cret-p4ss",
            )
            .unwrap();
        drop(vault);
        let bytes = std::fs::read(&file).unwrap();
        for hidden in ["s3cret-p4ss", "feather@mail.test", "example.com", MASTER] {
            assert!(
                !bytes.windows(hidden.len()).any(|w| w == hidden.as_bytes()),
                "{hidden} is readable in the file"
            );
        }
        let vault = Vault::open(&file, MASTER).unwrap();
        assert_eq!(
            all(&vault),
            [("accounts.example.com", "feather@mail.test", "s3cret-p4ss")]
        );
    }

    #[test]
    fn a_wrong_password_and_a_broken_file_are_told_apart() {
        let (file, vault) = fresh("wrong");
        drop(vault);
        assert_eq!(
            Vault::open(&file, "not the password").err(),
            Some(Error::Wrong)
        );
        let good = std::fs::read(&file).unwrap();
        // The backup goes too, so that only the broken file is left.
        std::fs::remove_file(file.with_extension("bak")).unwrap();
        for broken in [b"not a vault at all".to_vec(), good[..20].to_vec()] {
            std::fs::write(&file, broken).unwrap();
            assert_eq!(Vault::open(&file, MASTER).err(), Some(Error::Damaged));
        }
        // One changed byte anywhere is noticed, in the header too.
        for at in [6, good.len() - 1] {
            let mut changed = good.clone();
            changed[at] ^= 1;
            std::fs::write(&file, changed).unwrap();
            assert!(Vault::open(&file, MASTER).is_err(), "byte {at}");
        }
    }

    #[test]
    fn a_file_that_asks_for_far_too_much_memory_is_not_obeyed() {
        let (file, vault) = fresh("greedy");
        drop(vault);
        let mut bytes = std::fs::read(&file).unwrap();
        bytes[5..9].copy_from_slice(&u32::MAX.to_le_bytes());
        std::fs::write(&file, &bytes).unwrap();
        std::fs::remove_file(file.with_extension("bak")).unwrap();
        assert_eq!(Vault::open(&file, MASTER).err(), Some(Error::Damaged));
    }

    #[test]
    fn the_copy_beside_the_file_stands_in_for_a_broken_one() {
        let (file, mut vault) = fresh("backup");
        vault.add("example.com", "me", "pw-1").unwrap();
        std::fs::write(&file, b"").unwrap();
        let vault = Vault::open(&file, MASTER).unwrap();
        assert_eq!(all(&vault), [("example.com", "me", "pw-1")]);
    }

    #[test]
    fn a_vault_is_not_made_over_another_nor_with_a_short_password() {
        let (file, vault) = fresh("again");
        drop(vault);
        assert_eq!(
            Vault::create(&file, MASTER, WEAK).err(),
            Some(Error::Exists)
        );
        let other = place("short");
        assert_eq!(
            Vault::create(&other, "seven77", WEAK).err(),
            Some(Error::TooShort)
        );
        assert!(!other.exists());
    }

    #[test]
    fn the_same_name_on_the_same_site_changes_the_password() {
        let (file, mut vault) = fresh("change");
        vault.add("https://www.example.com/", "me", "old").unwrap();
        vault.add("example.com", "me", "new").unwrap();
        vault.add("example.com", "other", "x").unwrap();
        assert_eq!(
            all(&vault),
            [("example.com", "me", "new"), ("example.com", "other", "x")]
        );
        let first = vault.logins()[0].id;
        vault.remove(first).unwrap();
        assert_eq!(
            all(&Vault::open(&file, MASTER).unwrap()),
            [("example.com", "other", "x")]
        );
        assert_eq!(vault.add("", "me", "x"), Err(Error::NotALogin));
        assert_eq!(vault.add("example.com", "me", ""), Err(Error::NotALogin));
    }

    #[test]
    fn a_login_is_offered_only_to_its_own_site_over_https() {
        let (_, mut vault) = fresh("match");
        vault
            .add("https://www.example.com/login", "me", "x")
            .unwrap();
        let offered = |page: &str| !vault.matching(page).is_empty();
        assert!(offered("https://example.com/"));
        assert!(offered("https://WWW.Example.com:443/a?b#c"));
        for page in [
            "http://example.com/",
            "https://evil-example.com/",
            "https://example.com.evil.net/",
            "https://login.example.com/",
            "https://example.com@evil.net/",
            "https://evil.net/https://example.com/",
            "about:blank",
            "",
        ] {
            assert!(!offered(page), "{page}");
        }
    }

    #[test]
    fn a_site_is_the_host_of_an_address() {
        assert_eq!(
            site_of("https://me@www.A.example:8443/x").as_deref(),
            Some("a.example")
        );
        assert_eq!(site_of("a.example/path").as_deref(), Some("a.example"));
        assert_eq!(site_of("localhost").as_deref(), Some("localhost"));
        for none in [
            "",
            "   ",
            "android://abc@com.example.app/",
            "file:///x",
            "two words",
            "plain",
        ] {
            assert_eq!(site_of(none), None, "{none}");
        }
    }

    #[test]
    fn exports_of_other_browsers_and_managers_are_read() {
        let chrome = "name,url,username,password,note\r\nExample,https://www.example.com/login,me,\"p,w\"\"1\",\r\n";
        let firefox = "\"url\",\"username\",\"password\",\"httpRealm\"\n\"https://fire.test\",\"fox\",\"line1\nline2\",\n";
        let bitwarden = "folder,favorite,type,name,notes,fields,reprompt,login_uri,login_username,login_password,login_totp\n,,login,bit.test,,,0,,warden,pw3,\n,,note,A note,text,,0,,,,\n";
        let json = r#"{"encrypted":false,"items":[
            {"type":1,"name":"J","login":{"username":"j","password":"pw4","uris":[{"uri":"https://json.test/in"}]}},
            {"type":2,"name":"a secure note"},
            {"type":1,"name":"no password","login":{"username":"n","uris":[{"uri":"https://n.test"}]}}]}"#;
        let (file, mut vault) = fresh("import");
        for (text, added) in [(chrome, 1), (firefox, 1), (bitwarden, 1), (json, 1)] {
            assert_eq!(vault.import(text).unwrap().added, added, "{text}");
        }
        assert_eq!(
            all(&Vault::open(&file, MASTER).unwrap()),
            [
                ("example.com", "me", "p,w\"1"),
                ("fire.test", "fox", "line1\nline2"),
                ("bit.test", "warden", "pw3"),
                ("json.test", "j", "pw4"),
            ]
        );
        // Again: nothing new, one changed.
        let again = "url,username,password\nhttps://example.com,me,changed\nhttps://fire.test,fox,\"line1\nline2\"\n,nobody,x\n";
        assert_eq!(
            vault.import(again).unwrap(),
            Imported {
                added: 0,
                updated: 1,
                skipped: 1
            }
        );
        // A byte-order mark, as Excel writes it.
        assert_eq!(
            vault
                .import("\u{feff}URL,Username,Password\nbom.test,b,pw\n")
                .unwrap()
                .added,
            1
        );
    }

    #[test]
    fn a_host_ends_where_a_browser_ends_it() {
        // A browser reads "\" as "/": what follows is the path, not the site.
        assert_eq!(
            site_of("https://evil.test\\@bank.test/").as_deref(),
            Some("evil.test")
        );
        let (_, mut vault) = fresh("backslash");
        vault.add("bank.test", "me", "x").unwrap();
        assert!(vault.matching("https://evil.test\\@bank.test/").is_empty());
        // No site has a comma in its name.
        assert_eq!(site_of("a.test,https://b.test"), None);
    }

    #[test]
    fn an_apps_password_is_not_given_to_a_website_of_a_like_name() {
        // "com.someone.app" is a web address that whoever owns "someone.app" has.
        let csv = "name,url,username,password\n\
            com.someone.app,android://hash@com.someone.app/,me,pw1\n\
            shop.test,iosapp://shop,me,pw2\n";
        let json = r#"{"encrypted":false,"items":[
            {"type":1,"name":"com.someone.app","login":{"username":"me","password":"pw3",
             "uris":[{"uri":"androidapp://com.someone.app"}]}}]}"#;
        let (_, mut vault) = fresh("apps");
        for (text, skipped) in [(csv, 2), (json, 1)] {
            let done = vault.import(text).unwrap();
            assert_eq!((done.added, done.skipped), (0, skipped), "{text}");
        }
        assert!(vault.logins().is_empty());
        // Where there is no address at all, or only a stub of one, the name still counts.
        let csv = "name,url,username,password\nplain.test,,me,pw\nstub.test,http://,me,pw\n";
        assert_eq!(vault.import(csv).unwrap().added, 2);
    }

    #[test]
    fn several_addresses_in_one_cell_are_one_login_at_the_first_site() {
        let (_, mut vault) = fresh("several");
        let text = "name,login_uri,login_username,login_password\n\
            A,\"https://first.test/in,https://second.test\",me,pw\n\
            B,\"android://x@com.b/\nhttps://third.test\",me,pw\n";
        assert_eq!(vault.import(text).unwrap().added, 2);
        assert_eq!(
            all(&vault),
            [("first.test", "me", "pw"), ("third.test", "me", "pw")]
        );
    }

    #[test]
    fn wiping_leaves_nothing_of_the_vault_behind() {
        let (file, mut vault) = fresh("wipe");
        vault.add("example.com", "me", "pw").unwrap();
        let folder = file.parent().unwrap();
        // What a write that was cut short leaves.
        std::fs::write(folder.join("passwords.vault.part"), b"half").unwrap();
        std::fs::write(folder.join("passwords.bak.part"), b"half").unwrap();
        std::fs::write(folder.join("saved.json"), b"not the vault's").unwrap();
        Vault::wipe(&file).unwrap();
        let left: Vec<_> = std::fs::read_dir(folder)
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(left, ["saved.json"]);
        assert!(!Vault::exists(&file));
        // Nothing there is nothing to delete.
        assert_eq!(Vault::wipe(&file), Ok(()));
        // What cannot be deleted is said.
        std::fs::create_dir_all(file.join("in the way")).unwrap();
        assert_eq!(Vault::wipe(&file), Err(Error::Disk));
    }

    #[test]
    fn what_is_not_an_export_is_refused() {
        let (_, mut vault) = fresh("refuse");
        for text in [
            "",
            "just some text",
            "a,b,c\n1,2,3\n",
            "{}",
            r#"{"encrypted":true,"items":[]}"#,
        ] {
            assert_eq!(vault.import(text), Err(Error::NotAList), "{text}");
        }
        assert!(vault.logins().is_empty());
    }
}
