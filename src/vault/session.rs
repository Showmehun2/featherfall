//! The password manager while the browser runs: whether the vault is open and for how long,
//! what the browser's own page is told of it, and what each command asks of the window.
//! Nothing here needs a window, so all of it is tested anywhere; src/app/passwords.rs does
//! what is asked.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use zeroize::Zeroizing;

use super::{COST, Cost, Error, Vault, secure_site, site_of};

/// The vault's file in the browser's folder. It is in no export and no "clear data".
const FILE: &str = "passwords.ffpw";
/// Locked again after this long without a password command.
const IDLE: Duration = Duration::from_secs(10 * 60);
/// How long a copied password or name stays on the clipboard.
const COPIED: Duration = Duration::from_secs(30);
/// src/login.js: a function that takes what it is to do in a page's sign-in form.
const LOGIN: &str = include_str!("../login.js");

/// What the window has to do next.
pub enum Act {
    Nothing,
    /// Tell the person something.
    Note(String),
    /// Make the key from the master password, on a thread of its own.
    Work(Job),
    /// Run this in the current page and bring its answer to [`Session::answered`].
    Run(Zeroizing<String>, Asked),
    /// Run this in the browser's own page.
    Tell(Zeroizing<String>),
    /// Put this on the clipboard.
    Copy(Zeroizing<String>),
    /// The form was filled: the panel may go, and the page gets the keyboard.
    Filled,
    /// Open the passwords panel.
    Panel,
}

/// Making the key, which takes a moment and much memory.
pub struct Job {
    file: PathBuf,
    master: Zeroizing<String>,
    /// A vault is to be made, not opened.
    new: bool,
    /// The recovery key that opens it, in which case `master` is the new password.
    code: Option<Zeroizing<String>>,
    cost: Cost,
    locked: u64,
}

impl Job {
    pub fn run(self) -> Opened {
        let vault = if let Some(code) = &self.code {
            Vault::recover(&self.file, code, &self.master)
        } else if self.new {
            Vault::create(&self.file, &self.master, self.cost)
        } else {
            Vault::open(&self.file, &self.master)
        };
        Opened {
            vault,
            locked: self.locked,
        }
    }
}

/// What came of a [`Job`].
pub struct Opened {
    vault: Result<Vault, Error>,
    locked: u64,
}

/// What was asked of a page, to be brought back with its answer.
#[derive(Clone)]
pub struct Asked {
    /// The site whose typed login is to be kept; `None` when a form is filled.
    save: Option<String>,
    locked: u64,
}

/// What login.js is given: the site alone to read its form, a login to fill it.
#[derive(Serialize)]
struct Given<'a> {
    host: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    user: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    password: Option<&'a str>,
}

/// What login.js read in a form.
#[derive(Deserialize)]
struct Typed {
    user: String,
    password: String,
}

/// What is typed to get back into a vault whose password is forgotten.
#[derive(Deserialize)]
struct Recovery {
    code: String,
    master: String,
}

/// A login typed into the passwords list.
#[derive(Deserialize)]
struct New {
    site: String,
    user: String,
    password: String,
}

/// login.js and what it is to do, which is written as JSON and so can only ever be data.
fn script(given: &Given) -> Zeroizing<String> {
    // Were this to fail, the script would be given nothing and so do nothing.
    let data = Zeroizing::new(serde_json::to_string(given).unwrap_or_default());
    Zeroizing::new(format!("({}\n)({})", LOGIN.trim_end(), *data))
}

fn note(text: &str) -> Act {
    Act::Note(text.into())
}

pub struct Session {
    file: PathBuf,
    /// How hard a new vault's key is to make.
    cost: Cost,
    vault: Option<Vault>,
    /// How often it was locked: what was begun before a locking counts for nothing after it.
    locked: u64,
    /// A key is being made.
    busy: bool,
    /// When a password command last came: by the clock that only counts, and by the wall's.
    used: (Instant, SystemTime),
    /// When the clipboard is to be emptied.
    empty_at: Option<Instant>,
    /// Sites that showed a wrong certificate since the start.
    distrusted: HashSet<String>,
}

impl Session {
    pub fn new(folder: &Path) -> Session {
        Session {
            file: folder.join(FILE),
            cost: COST,
            vault: None,
            locked: 0,
            busy: false,
            used: (Instant::now(), SystemTime::now()),
            empty_at: None,
            distrusted: HashSet::new(),
        }
    }

    /// The engine found the certificate for this address wrong. Its warning can be clicked
    /// away, which leaves whoever forged it with a page at the real address.
    pub fn distrust(&mut self, address: &str) {
        self.distrusted.extend(site_of(address));
    }

    fn distrusted(&self, page: &str) -> bool {
        secure_site(page).is_some_and(|site| self.distrusted.contains(&site))
    }

    /// The logins this page may be given.
    fn matching(&self, page: &str) -> Vec<u64> {
        let vault = self.vault.as_ref().filter(|_| !self.distrusted(page));
        let found = vault.iter().flat_map(|v| v.matching(page));
        found.map(|l| l.id).collect()
    }

    /// Adds to the state of the browser's page what it is told: whether the vault is open,
    /// which logins fit the page shown and, where the list is looked at, what is in it.
    /// Never a password.
    pub fn tell(&self, state: &mut Value, listed: bool, page: &str) {
        let (vault, logins) = match &self.vault {
            Some(vault) if listed => ("open", vault.logins()),
            Some(_) => ("open", [].as_slice()),
            None if Vault::exists(&self.file) => ("locked", [].as_slice()),
            None => ("none", [].as_slice()),
        };
        state["vault"] = vault.into();
        state["recovery"] = Vault::has_recovery(&self.file).into();
        state["logins"] = logins
            .iter()
            .map(|l| json!({ "id": l.id, "site": l.site, "user": l.user }))
            .collect();
        state["matches"] = self.matching(page).into();
    }

    /// A `pw...` command. `page` is the address of the page in the current tab as the engine
    /// has it, empty without one; whatever is asked is checked against it again.
    pub fn command(
        &mut self,
        command: &str,
        arg: &str,
        page: &str,
        now: Instant,
        clock: SystemTime,
    ) -> Result<Act, Error> {
        self.used = (now, clock);
        let id = arg.parse::<u64>().ok();
        Ok(match command {
            // One at a time: each key takes much memory.
            "pwcreate" | "pwunlock" if !self.busy && self.vault.is_none() => {
                self.busy = true;
                Act::Work(Job {
                    file: self.file.clone(),
                    master: Zeroizing::new(arg.into()),
                    new: command == "pwcreate",
                    code: None,
                    cost: self.cost,
                    locked: self.locked,
                })
            }
            // For a master password that is forgotten, by one who kept the recovery key.
            "pwrecover" if !self.busy && self.vault.is_none() => {
                let typed: Recovery = serde_json::from_str(arg).map_err(|_| Error::WrongKey)?;
                self.busy = true;
                Act::Work(Job {
                    file: self.file.clone(),
                    master: Zeroizing::new(typed.master),
                    new: false,
                    code: Some(Zeroizing::new(typed.code)),
                    cost: self.cost,
                    locked: self.locked,
                })
            }
            "pwreckey" => {
                let code = self.vault()?.recovery_key()?;
                let code = Zeroizing::new(serde_json::to_string(&*code).unwrap_or_default());
                Act::Tell(Zeroizing::new(format!("ff.recoveryKey({})", *code)))
            }
            "pwlock" => {
                self.lock();
                Act::Nothing
            }
            // For a master password that is forgotten.
            "pwwipe" if arg == "yes" => {
                self.lock();
                Vault::wipe(&self.file)?;
                note("All saved passwords are deleted.")
            }
            "pwfill" => match id {
                Some(id) => self.fill(id, page)?,
                None => Act::Nothing,
            },
            "pwkey" => match self.matching(page)[..] {
                [only] => self.fill(only, page)?,
                _ => Act::Panel,
            },
            "pwsave" => self.read(page)?,
            "pwshow" | "pwcopy" | "pwuser" => {
                let vault = self.vault()?;
                let Some(login) = id.and_then(|id| vault.login(id)) else {
                    return Ok(Act::Nothing);
                };
                match command {
                    "pwshow" => {
                        let password = serde_json::to_string(&login.password);
                        let password = Zeroizing::new(password.unwrap_or_default());
                        let script = format!("ff.secret({},{})", login.id, *password);
                        Act::Tell(Zeroizing::new(script))
                    }
                    "pwcopy" => Act::Copy(Zeroizing::new(login.password.clone())),
                    _ => Act::Copy(Zeroizing::new(login.user.clone())),
                }
            }
            "pwadd" => {
                let vault = self.vault()?;
                let new: New = serde_json::from_str(arg).map_err(|_| Error::NotALogin)?;
                let password = Zeroizing::new(new.password);
                vault.add(&new.site, &new.user, &password)?;
                note("Saved.")
            }
            "pwdel" => {
                let vault = self.vault()?;
                if let Some(id) = id {
                    vault.remove(id)?;
                }
                Act::Nothing
            }
            "pwimport" => {
                let done = self.vault()?.import(arg)?;
                Act::Note(format!(
                    "Added {}, changed {}, skipped {}.",
                    done.added, done.updated, done.skipped
                ))
            }
            _ => Act::Nothing,
        })
    }

    fn vault(&mut self) -> Result<&mut Vault, Error> {
        self.vault.as_mut().ok_or(Error::Locked)
    }

    /// Fills in a login, if the page is the login's own.
    fn fill(&self, id: u64, page: &str) -> Result<Act, Error> {
        let vault = self.vault.as_ref().ok_or(Error::Locked)?;
        if self.distrusted(page) {
            return Err(Error::Certificate);
        }
        let login = vault.matching(page).into_iter().find(|l| l.id == id);
        let login = login.ok_or(Error::Elsewhere)?;
        let script = script(&Given {
            host: &login.site,
            user: Some(&login.user),
            password: Some(&login.password),
        });
        let asked = Asked {
            save: None,
            locked: self.locked,
        };
        Ok(Act::Run(script, asked))
    }

    /// Reads what is typed in the page's form, to be kept under the page's site.
    fn read(&self, page: &str) -> Result<Act, Error> {
        if self.vault.is_none() {
            return Err(Error::Locked);
        }
        let site = secure_site(page).ok_or(Error::NotSecure)?;
        if self.distrusted.contains(&site) {
            return Err(Error::Certificate);
        }
        let script = script(&Given {
            host: &site,
            user: None,
            password: None,
        });
        let asked = Asked {
            save: Some(site),
            locked: self.locked,
        };
        Ok(Act::Run(script, asked))
    }

    /// Takes in what came of a [`Job`].
    pub fn opened(&mut self, done: Opened, now: Instant, clock: SystemTime) -> Result<(), Error> {
        self.busy = false;
        self.used = (now, clock);
        // Locked or deleted meanwhile: it stays shut.
        if done.locked == self.locked {
            self.vault = Some(done.vault?);
        }
        Ok(())
    }

    /// Takes in what login.js answered. That comes from a page, so it is believed no further
    /// than for the site it was asked about.
    pub fn answered(&mut self, asked: Asked, answer: &str) -> Result<Act, Error> {
        let Some(vault) = self.vault.as_mut().filter(|_| asked.locked == self.locked) else {
            // Locked since it was asked.
            return Ok(Act::Nothing);
        };
        let said = serde_json::from_str::<String>(answer).unwrap_or_default();
        let Some(site) = asked.save else {
            return match said.as_str() {
                "filled" | "name" => Ok(Act::Filled),
                "elsewhere" => Err(Error::Elsewhere),
                _ => Ok(note("No sign-in form on this page.")),
            };
        };
        if said == "elsewhere" {
            return Ok(note("The page changed. Try again."));
        }
        let Ok(typed) = serde_json::from_str::<Typed>(answer) else {
            return Ok(note("Type your name and password on the page first."));
        };
        let password = Zeroizing::new(typed.password);
        vault.add(&site, &typed.user, &password)?;
        Ok(note("Password saved."))
    }

    /// Once a second: locks what was left alone too long.
    pub fn idle(&mut self, now: Instant, clock: SystemTime) {
        let (at, time) = self.used;
        // The wall's clock too: the other may stand still while the computer sleeps.
        let slept = clock.duration_since(time).unwrap_or_default();
        if now.saturating_duration_since(at).max(slept) >= IDLE && self.vault.is_some() {
            self.lock();
        }
    }

    /// Forgets the key and the logins, which wipes them from memory.
    pub fn lock(&mut self) {
        self.vault = None;
        self.locked += 1;
    }

    /// Something was put on the clipboard: it is to be taken off again.
    pub fn copied(&mut self, now: Instant) {
        self.empty_at = Some(now + COPIED);
    }

    /// Whether it is time for that.
    pub fn clipboard_due(&self, now: Instant) -> bool {
        self.empty_at.is_some_and(|at| now >= at)
    }

    pub fn clipboard_done(&mut self) {
        self.empty_at = None;
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use serde_json::json;

    use super::*;

    const WEAK: Cost = Cost {
        memory: 64,
        passes: 1,
        lanes: 1,
    };
    const MASTER: &str = "a long master password";
    const PAGE: &str = "https://www.example.com/sign-in";

    /// The password manager of a browser with an empty folder of this test's own.
    fn session(name: &str) -> Session {
        let folder = std::env::temp_dir().join(format!("ff-session-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let mut session = Session::new(&folder);
        session.cost = WEAK;
        session
    }

    fn run(session: &mut Session, command: &str, arg: &str, page: &str) -> Result<Act, Error> {
        session.command(command, arg, page, Instant::now(), SystemTime::now())
    }

    /// Does the thread's part, as the window does.
    fn work(session: &mut Session, asked: Result<Act, Error>) -> Result<(), Error> {
        let Ok(Act::Work(job)) = asked else {
            panic!("no key is being made");
        };
        session.opened(job.run(), Instant::now(), SystemTime::now())
    }

    /// One with a vault made and open, holding these logins.
    fn open(name: &str, logins: &[(&str, &str, &str)]) -> Session {
        let mut session = session(name);
        let asked = run(&mut session, "pwcreate", MASTER, "");
        work(&mut session, asked).unwrap();
        for (site, user, password) in logins {
            let new = json!({"site": site, "user": user, "password": password}).to_string();
            run(&mut session, "pwadd", &new, "").unwrap();
        }
        session
    }

    fn told(session: &Session, listed: bool, page: &str) -> Value {
        let mut state = json!({});
        session.tell(&mut state, listed, page);
        state
    }

    fn state(session: &Session) -> String {
        told(session, false, "")["vault"]
            .as_str()
            .unwrap_or_default()
            .into()
    }

    fn note(done: Result<Act, Error>) -> String {
        match done {
            Ok(Act::Note(text)) => text,
            _ => panic!("nothing is said"),
        }
    }

    /// The script a command has run in the page.
    fn script(done: Result<Act, Error>) -> (Zeroizing<String>, Asked) {
        match done {
            Ok(Act::Run(script, asked)) => (script, asked),
            _ => panic!("nothing runs in the page"),
        }
    }

    /// What login.js is run with: it must be the script itself and then nothing but JSON.
    fn data(script: &str) -> Value {
        let data = script
            .strip_prefix(&format!("({}\n)(", LOGIN.trim_end()))
            .and_then(|rest| rest.strip_suffix(')'))
            .expect("login.js and its data");
        serde_json::from_str(data).expect("data that is JSON")
    }

    #[test]
    fn a_forgotten_password_is_replaced_with_the_recovery_key_and_only_with_it() {
        let mut session = open("recovery", &[("example.com", "ann", "secret")]);
        assert_eq!(told(&session, false, "")["recovery"], json!(false));
        let Ok(Act::Tell(script)) = run(&mut session, "pwreckey", "", "") else {
            panic!("no key is shown");
        };
        let code = script
            .trim_start_matches("ff.recoveryKey(\"")
            .trim_end_matches("\")");
        assert_eq!(code.len(), 29);
        assert_eq!(told(&session, false, "")["recovery"], json!(true));
        session.lock();

        let wrong = json!({"code": "0000-0000-0000-0000-0000-0000", "master": "another word"});
        let asked = run(&mut session, "pwrecover", &wrong.to_string(), "");
        assert_eq!(work(&mut session, asked), Err(Error::WrongKey));
        assert_eq!(state(&session), "locked");

        // Typed in small letters and without the dashes, it is the same key.
        let typed = code.replace('-', " ").to_lowercase();
        let right = json!({"code": typed, "master": "another word"});
        let asked = run(&mut session, "pwrecover", &right.to_string(), "");
        work(&mut session, asked).unwrap();
        assert_eq!(told(&session, true, "")["logins"][0]["user"], json!("ann"));

        session.lock();
        let asked = run(&mut session, "pwunlock", MASTER, "");
        assert_eq!(work(&mut session, asked), Err(Error::Wrong));
        let asked = run(&mut session, "pwunlock", "another word", "");
        work(&mut session, asked).unwrap();

        // It goes on working, and goes when everything is deleted.
        session.lock();
        let again = json!({"code": code, "master": "a third password"});
        let asked = run(&mut session, "pwrecover", &again.to_string(), "");
        work(&mut session, asked).unwrap();
        run(&mut session, "pwwipe", "yes", "").unwrap();
        assert_eq!(told(&session, false, "")["recovery"], json!(false));
    }

    #[test]
    fn a_site_whose_certificate_was_wrong_is_neither_filled_nor_read() {
        let logins = [("example.com", "me", "pw1"), ("other.test", "me", "pw2")];
        let mut it = open("certificate", &logins);
        let id = it.matching(PAGE)[0].to_string();
        // The warning may be clicked away, and the page is then at the real address.
        it.distrust("https://example.com/a-script.js");
        assert_eq!(told(&it, false, PAGE)["matches"], json!([]));
        assert!(matches!(run(&mut it, "pwkey", "", PAGE), Ok(Act::Panel)));
        for (command, arg) in [("pwfill", id.as_str()), ("pwsave", "")] {
            let done = run(&mut it, command, arg, PAGE);
            assert!(matches!(done, Err(Error::Certificate)), "{command}");
        }
        // Locking does not make the certificate any better.
        run(&mut it, "pwlock", "", "").unwrap();
        let asked = run(&mut it, "pwunlock", MASTER, "");
        work(&mut it, asked).unwrap();
        let done = run(&mut it, "pwsave", "", PAGE);
        assert!(matches!(done, Err(Error::Certificate)));
        // Other sites are as before.
        script(run(&mut it, "pwkey", "", "https://other.test/"));
    }

    #[test]
    fn a_vault_is_made_locked_and_opened_and_the_page_is_told_which() {
        let mut it = session("life");
        assert_eq!(state(&it), "none");
        let asked = run(&mut it, "pwcreate", "seven77", "");
        assert_eq!(work(&mut it, asked), Err(Error::TooShort));
        assert_eq!(state(&it), "none");
        let asked = run(&mut it, "pwcreate", MASTER, "");
        work(&mut it, asked).unwrap();
        assert_eq!(state(&it), "open");
        assert!(matches!(run(&mut it, "pwlock", "", ""), Ok(Act::Nothing)));
        assert_eq!(state(&it), "locked");
        let asked = run(&mut it, "pwunlock", "not the password", "");
        assert_eq!(work(&mut it, asked), Err(Error::Wrong));
        assert_eq!(state(&it), "locked");
        let asked = run(&mut it, "pwunlock", MASTER, "");
        // Each key takes much memory: Enter pressed again starts no second one.
        assert!(matches!(
            run(&mut it, "pwunlock", MASTER, ""),
            Ok(Act::Nothing)
        ));
        work(&mut it, asked).unwrap();
        assert_eq!(state(&it), "open");
        // Open already.
        assert!(matches!(
            run(&mut it, "pwunlock", MASTER, ""),
            Ok(Act::Nothing)
        ));
    }

    #[test]
    fn what_was_begun_before_a_locking_opens_nothing() {
        let mut it = session("late");
        let asked = run(&mut it, "pwcreate", MASTER, "");
        work(&mut it, asked).unwrap();
        run(&mut it, "pwlock", "", "").unwrap();
        let asked = run(&mut it, "pwunlock", MASTER, "");
        run(&mut it, "pwlock", "", "").unwrap();
        work(&mut it, asked).unwrap();
        assert_eq!(state(&it), "locked");
        // Nor after everything was deleted, which would bring it back.
        let asked = run(&mut it, "pwunlock", MASTER, "");
        note(run(&mut it, "pwwipe", "yes", ""));
        work(&mut it, asked).unwrap();
        assert_eq!(state(&it), "none");
    }

    #[test]
    fn it_locks_itself_after_ten_minutes_without_a_password_command() {
        let mut it = open("idle", &[]);
        let (start, noon) = (Instant::now(), SystemTime::now());
        let after = Duration::from_secs;
        it.command(
            "pwadd",
            r#"{"site":"a.test","user":"","password":"x"}"#,
            "",
            start,
            noon,
        )
        .unwrap();
        it.idle(start + after(599), noon + after(599));
        assert_eq!(state(&it), "open");
        it.command("pwkey", "", "", start + after(599), noon + after(599))
            .unwrap();
        it.idle(start + after(1198), noon + after(1198));
        assert_eq!(state(&it), "open");
        it.idle(start + after(1199), noon + after(1199));
        assert_eq!(state(&it), "locked");
        // A computer that slept: the one clock stood still, the wall's went on.
        let asked = run(&mut it, "pwunlock", MASTER, "");
        work(&mut it, asked).unwrap();
        it.idle(Instant::now(), SystemTime::now() + after(3600));
        assert_eq!(state(&it), "locked");
    }

    #[test]
    fn the_page_is_told_no_password_and_the_list_only_where_it_is_looked_at() {
        let mut it = open(
            "told",
            &[
                ("example.com", "me", "s3cret"),
                ("other.test", "you", "hidden"),
            ],
        );
        assert_eq!(
            told(&it, false, PAGE),
            json!({"vault": "open", "recovery": false, "logins": [], "matches": [1]})
        );
        let listed = told(&it, true, "http://example.com/");
        assert_eq!(
            listed,
            json!({"vault": "open", "recovery": false, "matches": [], "logins": [
                {"id": 1, "site": "example.com", "user": "me"},
                {"id": 2, "site": "other.test", "user": "you"},
            ]})
        );
        assert!(!listed.to_string().contains("s3cret"));
        run(&mut it, "pwlock", "", "").unwrap();
        assert_eq!(
            told(&it, true, PAGE),
            json!({"vault": "locked", "recovery": false, "logins": [], "matches": []})
        );
    }

    #[test]
    fn a_form_is_filled_only_on_the_logins_own_secure_site() {
        let odd = "p\"w'\\</script>\u{2028}";
        let mut it = open("fill", &[("example.com", "me", odd)]);
        let (script_run, _) = script(run(&mut it, "pwfill", "1", PAGE));
        assert_eq!(
            data(&script_run),
            json!({"host": "example.com", "user": "me", "password": odd})
        );
        for page in [
            "http://example.com/",
            "https://evil.test/",
            "https://login.example.com/",
            "about:blank",
            "",
        ] {
            assert!(
                matches!(run(&mut it, "pwfill", "1", page), Err(Error::Elsewhere)),
                "{page}"
            );
        }
        assert!(matches!(
            run(&mut it, "pwfill", "7", PAGE),
            Err(Error::Elsewhere)
        ));
        assert!(matches!(
            run(&mut it, "pwfill", "x", PAGE),
            Ok(Act::Nothing)
        ));
        run(&mut it, "pwlock", "", "").unwrap();
        assert!(matches!(
            run(&mut it, "pwfill", "1", PAGE),
            Err(Error::Locked)
        ));
    }

    #[test]
    fn a_filled_form_closes_the_panel_and_a_missing_one_is_said() {
        let mut it = open("answer", &[("example.com", "me", "x")]);
        let (_, asked) = script(run(&mut it, "pwfill", "1", PAGE));
        for answer in [r#""filled""#, r#""name""#] {
            assert!(matches!(
                it.answered(asked.clone(), answer),
                Ok(Act::Filled)
            ));
        }
        for answer in [r#""nothing""#, "null", "", r#"{"user":"a","password":"b"}"#] {
            let said = note(it.answered(asked.clone(), answer));
            assert_eq!(said, "No sign-in form on this page.", "{answer}");
        }
        assert!(matches!(
            it.answered(asked, r#""elsewhere""#),
            Err(Error::Elsewhere)
        ));
        assert_eq!(told(&it, true, "")["logins"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn what_is_typed_in_a_form_is_kept_for_the_site_it_was_read_on() {
        let mut it = open("save", &[]);
        let (read, asked) = script(run(&mut it, "pwsave", "", "https://www.shop.test/in"));
        assert_eq!(data(&read), json!({"host": "shop.test"}));
        let typed = r#"{"user":"me","password":"typed"}"#;
        assert_eq!(note(it.answered(asked.clone(), typed)), "Password saved.");
        let (fill, _) = script(run(&mut it, "pwfill", "1", "https://shop.test/"));
        assert_eq!(
            data(&fill),
            json!({"host": "shop.test", "user": "me", "password": "typed"})
        );
        for answer in ["null", "", r#""filled""#, r#"{"user":"me"}"#] {
            let said = note(it.answered(asked.clone(), answer));
            assert_eq!(said, "Type your name and password on the page first.");
        }
        assert_eq!(
            note(it.answered(asked.clone(), r#""elsewhere""#)),
            "The page changed. Try again."
        );
        for page in ["http://shop.test/", "about:blank", ""] {
            assert!(matches!(
                run(&mut it, "pwsave", "", page),
                Err(Error::NotSecure)
            ));
        }
        // Locked before the page answered: nothing is kept, then or after.
        run(&mut it, "pwlock", "", "").unwrap();
        let late = r#"{"user":"me","password":"late"}"#;
        assert!(matches!(it.answered(asked.clone(), late), Ok(Act::Nothing)));
        assert!(matches!(
            run(&mut it, "pwsave", "", PAGE),
            Err(Error::Locked)
        ));
        let asked_again = run(&mut it, "pwunlock", MASTER, "");
        work(&mut it, asked_again).unwrap();
        assert!(matches!(it.answered(asked, late), Ok(Act::Nothing)));
        let (fill, _) = script(run(&mut it, "pwfill", "1", "https://shop.test/"));
        assert_eq!(data(&fill)["password"], "typed");
    }

    #[test]
    fn ctrl_shift_l_fills_the_only_login_and_else_opens_the_panel() {
        let mut it = open("key", &[("example.com", "me", "x")]);
        let (fill, _) = script(run(&mut it, "pwkey", "", PAGE));
        assert_eq!(data(&fill)["user"], "me");
        for page in ["https://evil.test/", ""] {
            assert!(matches!(run(&mut it, "pwkey", "", page), Ok(Act::Panel)));
        }
        let second = r#"{"site":"example.com","user":"two","password":"y"}"#;
        run(&mut it, "pwadd", second, "").unwrap();
        assert!(matches!(run(&mut it, "pwkey", "", PAGE), Ok(Act::Panel)));
        run(&mut it, "pwlock", "", "").unwrap();
        assert!(matches!(run(&mut it, "pwkey", "", PAGE), Ok(Act::Panel)));
    }

    #[test]
    fn passwords_are_shown_copied_added_deleted_and_imported() {
        let mut it = open("list", &[("example.com", "me", "p\"w")]);
        match run(&mut it, "pwshow", "1", "") {
            Ok(Act::Tell(script)) => assert_eq!(*script, r#"ff.secret(1,"p\"w")"#),
            _ => panic!("nothing is shown"),
        }
        for (command, copied) in [("pwcopy", "p\"w"), ("pwuser", "me")] {
            match run(&mut it, command, "1", "") {
                Ok(Act::Copy(text)) => assert_eq!(*text, copied, "{command}"),
                _ => panic!("nothing is copied"),
            }
        }
        for command in ["pwshow", "pwcopy", "pwuser"] {
            assert!(matches!(run(&mut it, command, "9", ""), Ok(Act::Nothing)));
        }
        let new = r#"{"site":"https://b.test/x","user":"u","password":"v"}"#;
        assert_eq!(note(run(&mut it, "pwadd", new, "")), "Saved.");
        for bad in ["", "{}", r#"{"site":"nowhere","user":"u","password":"v"}"#] {
            assert!(
                matches!(run(&mut it, "pwadd", bad, ""), Err(Error::NotALogin)),
                "{bad}"
            );
        }
        let export =
            "url,username,password\nhttps://c.test,u,v\nhttps://example.com,me,new\n,x,y\n";
        assert_eq!(
            note(run(&mut it, "pwimport", export, "")),
            "Added 1, changed 1, skipped 1."
        );
        assert!(matches!(
            run(&mut it, "pwimport", "junk", ""),
            Err(Error::NotAList)
        ));
        assert!(matches!(run(&mut it, "pwdel", "2", ""), Ok(Act::Nothing)));
        let sites: Vec<_> = told(&it, true, "")["logins"]
            .as_array()
            .unwrap()
            .iter()
            .map(|l| l["site"].clone())
            .collect();
        assert_eq!(sites, ["example.com", "c.test"]);
        run(&mut it, "pwlock", "", "").unwrap();
        for command in ["pwshow", "pwcopy", "pwuser", "pwadd", "pwdel", "pwimport"] {
            let arg = if command == "pwadd" { new } else { "1" };
            assert!(
                matches!(run(&mut it, command, arg, ""), Err(Error::Locked)),
                "{command}"
            );
        }
    }

    #[test]
    fn everything_is_deleted_only_on_a_yes() {
        let mut it = open("wipe", &[("example.com", "me", "x")]);
        run(&mut it, "pwlock", "", "").unwrap();
        for arg in ["", "no", "YES"] {
            assert!(matches!(run(&mut it, "pwwipe", arg, ""), Ok(Act::Nothing)));
            assert_eq!(state(&it), "locked");
        }
        assert_eq!(
            note(run(&mut it, "pwwipe", "yes", "")),
            "All saved passwords are deleted."
        );
        assert_eq!(state(&it), "none");
    }

    #[test]
    fn the_clipboard_is_emptied_half_a_minute_after_the_last_copy() {
        let mut it = session("clipboard");
        let start = Instant::now();
        let after = |seconds| start + Duration::from_secs(seconds);
        assert!(!it.clipboard_due(after(100)));
        it.copied(start);
        assert!(!it.clipboard_due(after(29)));
        assert!(it.clipboard_due(after(30)));
        it.copied(after(20));
        assert!(!it.clipboard_due(after(30)));
        assert!(it.clipboard_due(after(50)));
        it.clipboard_done();
        assert!(!it.clipboard_due(after(100)));
    }
}
