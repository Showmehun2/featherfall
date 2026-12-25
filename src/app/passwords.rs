//! The password manager in the window: what its commands ask of the page shown, of the
//! clipboard and of a thread. What is to be done is decided in src/vault/session.rs, which
//! needs no window.

use std::time::SystemTime;

use tao::platform::windows::WindowExtWindows;
use windows::Win32::Foundation::HWND;

use super::*;
use crate::vault::Error;
use crate::vault::session::{Act, Asked, Opened};

impl App {
    /// The address of the page in the current tab, as the engine has it, which is not yet the
    /// one asked for while that still loads; empty without a page.
    fn page_address(&self) -> String {
        let tab = &self.tabs[self.current()];
        match &tab.view {
            Some(view) if !tab.url.is_empty() => view.url().unwrap_or_default(),
            _ => String::new(),
        }
    }

    /// Whether the list of logins is being looked at.
    fn lists_logins(&self) -> bool {
        self.panel == "passwords" || self.tabs[self.current()].settings
    }

    /// Adds the password manager's part to what the browser's page is told.
    pub(super) fn password_state(&self, state: &mut serde_json::Value) {
        let page = self.page_address();
        self.passwords.tell(state, self.lists_logins(), &page);
    }

    /// A `pw...` command, from the browser's page or from Ctrl+Shift+L.
    pub(super) fn password_command(&mut self, command: &str, arg: &str) -> wry::Result<()> {
        let page = self.page_address();
        let (now, clock) = (Instant::now(), SystemTime::now());
        let done = self.passwords.command(command, arg, &page, now, clock);
        self.carry_out(done)
    }

    /// The thread has made the key, or could not.
    pub(super) fn unlocked(&mut self, opened: Opened) -> wry::Result<()> {
        let (now, clock) = (Instant::now(), SystemTime::now());
        let done = self.passwords.opened(opened, now, clock);
        self.carry_out(done.map(|()| Act::Nothing))
    }

    /// login.js has answered.
    pub(super) fn form_answered(&mut self, asked: Asked, answer: &str) -> wry::Result<()> {
        let done = self.passwords.answered(asked, answer);
        self.carry_out(done)
    }

    fn carry_out(&mut self, done: Result<Act, Error>) -> wry::Result<()> {
        // How things are now goes first: what is then said or shown must not be drawn over.
        self.show()?;
        let act = match done {
            Ok(act) => act,
            Err(e) => return self.note(e.words()),
        };
        match act {
            Act::Nothing => {}
            Act::Note(text) => self.note(&text)?,
            Act::Work(job) => {
                let done = self.proxy.clone();
                std::thread::spawn(move || {
                    let _ = done.send_event(Told::Unlocked(Box::new(job.run())));
                });
            }
            Act::Run(script, asked) => {
                // The same view whose address was just checked; the script checks once more.
                if let Some(view) = &self.tabs[self.current()].view {
                    let told = self.proxy.clone();
                    view.evaluate_script_with_callback(&script, move |answer| {
                        let answer = Zeroizing::new(answer);
                        let _ = told.send_event(Told::Form(asked.clone(), answer));
                    })?;
                }
            }
            Act::Tell(script) => self.ui.evaluate_script(&script)?,
            Act::Copy(text) => match win_extras::copy_secret(self.handle(), &text) {
                Ok(()) => {
                    self.passwords.copied(Instant::now());
                    self.note("Copied. The clipboard is cleared in 30 seconds.")?;
                }
                Err(e) => {
                    eprintln!("featherfall: clipboard: {e}");
                    self.note("Could not copy.")?;
                }
            },
            Act::Filled => {
                self.close_menu()?;
                self.focus_current()?;
            }
            Act::Panel => {
                self.command("panel", "passwords")?;
            }
        }
        Ok(())
    }

    fn handle(&self) -> HWND {
        HWND(self.window.hwnd() as *mut std::ffi::c_void)
    }

    /// Once a second: locks what was left alone, and clears the clipboard when it is time.
    pub(super) fn password_tick(&mut self) {
        let now = Instant::now();
        self.passwords.idle(now, SystemTime::now());
        if self.passwords.clipboard_due(now) && win_extras::forget_secret(self.handle()) {
            self.passwords.clipboard_done();
        }
    }

    /// Before the program ends: nothing stays open, and no password on the clipboard.
    pub(super) fn close_passwords(&mut self) {
        self.passwords.lock();
        win_extras::forget_secret(self.handle());
    }
}
