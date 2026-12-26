//! What happens elsewhere, and what is done once a second.

use super::*;

impl App {
    /// Returns true when the window should close.
    pub(super) fn told(&mut self, told: Told) -> wry::Result<bool> {
        match told {
            Told::Ui(message) => {
                // The page may have changed itself; tell it again how things are.
                self.sent.borrow_mut().clear();
                // It may hold the master password: it is wiped once it has been read.
                let message = Zeroizing::new(message);
                if let Ok((command, arg)) = serde_json::from_str::<(String, String)>(&message) {
                    let arg = Zeroizing::new(arg);
                    // A page that has just begun has no icons yet.
                    if command == "ready" {
                        self.icons_sent.borrow_mut().clear();
                        self.words_sent.borrow_mut().clear();
                    }
                    let close = self.command(&command, &arg)?;
                    if close {
                        return Ok(true);
                    }
                }
            }
            Told::Key(command) => {
                if self.command(command, "")? {
                    return Ok(true);
                }
                // Keys go to whatever has the focus: after a change of tab, the new one.
                if matches!(
                    command,
                    "new" | "private" | "close" | "reopen" | "next" | "prev" | "settings"
                ) || command.starts_with("tab")
                {
                    self.focus_current()?;
                }
            }
            Told::Title(id, title) => {
                if let Some(i) = self.index(id) {
                    let tab = &mut self.tabs[i];
                    tab.title = title;
                    if !tab.private && !tab.url.is_empty() {
                        self.library.retitle(&tab.url, &tab.title);
                    }
                }
            }
            Told::Address(id, url) => {
                // Not while on the home sky, and not the empty page a view starts with.
                if let Some(i) = self.index(id)
                    && !self.tabs[i].url.is_empty()
                    && is_web(&url)
                {
                    if !self.tabs[i].private {
                        self.library.visit(&url);
                    }
                    let moved = icon_key(&self.tabs[i].url) != icon_key(&url);
                    self.tabs[i].url.clone_from(&url);
                    self.tabs[i].last = url;
                    self.tabs[i].tidy = TIDY;
                    if moved {
                        self.zoom_to_site(i);
                        #[cfg(not(windows))]
                        self.filter_pages();
                    }
                    self.save();
                }
            }
            Told::Clean(id, url) => {
                if let Some(view) = self.index(id).and_then(|i| self.tabs[i].view.as_ref()) {
                    view.load_url(&url)?;
                }
            }
            Told::Popup => self.popup()?,
            Told::Close(id) => {
                if self.close(id)? {
                    return Ok(true);
                }
                self.save();
            }
            Told::Blocked(id) => {
                if let Some(i) = self.index(id) {
                    self.tabs[i].blocked += 1;
                    // A busy page blocks hundreds: the count follows at the next tick.
                    return Ok(false);
                }
            }
            Told::FullScreen(id, full) => {
                // A tab that is not looked at does not get to take the screen.
                if id != self.current {
                    return Ok(false);
                }
                self.full = full;
                self.fill_screen();
                self.layout()?;
            }
            Told::Lists(engine) => self.rules.borrow_mut().engine = Some(*engine),
            #[cfg(not(windows))]
            Told::Rules(lists) => win::compile(lists, &self.rules, &self.proxy),
            #[cfg(not(windows))]
            Told::Filtered => self.filter_pages(),
            Told::Cleared => return Ok(true),
            Told::PageIcon(id, data) => {
                if let Some(i) = self.index(id)
                    && !self.tabs[i].private
                {
                    let key = icon_key(&self.tabs[i].url).to_string();
                    self.icons.keep(&key, &data);
                }
            }
            Told::SiteIcon(site, data) => self.icons.keep(icon_key(&site), &data),
            Told::Changed => {}
            Told::Zoomed(id, factor) => {
                if let Some(i) = self.index(id)
                    && !self.tabs[i].private
                {
                    self.sites.set_zoom(icon_key(&self.tabs[i].url), factor);
                }
            }
            Told::Sound(id, sound) => {
                if let Some(i) = self.index(id) {
                    self.tabs[i].sound = sound;
                }
            }
            #[cfg(not(windows))]
            Told::Tint(id) => {
                if let Some(view) = self.index(id).and_then(|i| self.tabs[i].view.as_ref()) {
                    win::tint(view, true);
                }
            }
            Told::Download => {
                let started = std::mem::take(&mut *self.rules.borrow().started.borrow_mut());
                for (tab, handle) in started {
                    let private = self.index(tab).is_none_or(|i| self.tabs[i].private);
                    let progress = webview::progress(&handle);
                    self.downloads.add(tab, private, progress, handle);
                }
            }
            Told::Update(release) => {
                self.release = Some(release);
                // A fetch that is under way goes on; a second one would write over it.
                if self.getting != "getting" {
                    self.getting = "";
                }
            }
            Told::Got(file) => {
                if self.got_update(file) {
                    return Ok(true);
                }
            }
            Told::Keep(id, keep) => {
                // An answer that comes after the tab was picked again counts for nothing.
                if let Some(i) = self.index(id)
                    && self.tabs[i].asked.is_some()
                {
                    self.tabs[i].keep = Some(keep);
                }
                return Ok(false);
            }
            Told::Handed(url) => {
                self.new_tab(&url, false)?;
                self.save();
            }
            Told::Failed(id, what) => self.failed(id, what)?,
            Told::Unlocked(opened) => self.unlocked(*opened)?,
            Told::Form(asked, answer) => self.form_answered(asked, &answer)?,
            Told::BadCertificate(address) => self.passwords.distrust(&address),
            Told::Focused(ui) => {
                self.ui_focused = ui;
                if !ui {
                    // A click on a web page closes what lies over it.
                    if self.hole.take().is_some() {
                        self.layout()?;
                    }
                    self.ui.evaluate_script("ff.away()")?;
                }
                return Ok(false);
            }
            Told::Searches(typed, list) => {
                let script = format!("ff.searches({},{})", json!(typed), json!(list));
                self.ui.evaluate_script(&script)?;
                return Ok(false);
            }
        }
        self.show()?;
        Ok(false)
    }

    /// Tabs out of sight go to sleep, and those left asleep are closed.
    fn sleep_and_close(&mut self, now: Instant) {
        let after = self.saved.settings.sleep_after;
        let close_after = self.saved.settings.close_after;
        let load = win::memory_load();
        let ask = rest::ask(&self.keeper);
        for tab in &mut self.tabs {
            if tab.id == self.current || Some(tab.id) == self.split {
                // In sight: it is timed from when it goes out of it.
                tab.seen = now;
                tab.keep = None;
                tab.asked = None;
                tab.trimmed = 0;
                continue;
            }
            let idle = tab.seen.elapsed();
            if let Some(view) = &tab.view
                && !tab.asleep
                && rest::trim_now(
                    idle,
                    tab.trimmed,
                    self.downloads.busy(tab.id) || win::playing(view),
                )
            {
                win::trim(view);
                tab.trimmed += 1;
            }
            // A tab that is downloading stays awake.
            if after == 0 || self.downloads.busy(tab.id) {
                continue;
            }
            let Some(view) = &tab.view else { continue };
            if !tab.asleep {
                if idle < Duration::from_secs(after) || win::playing(view) {
                    continue;
                }
                match (tab.keep, tab.asked) {
                    (Some(_), _) => tab.asleep = win::sleep(view),
                    // Asked while it still runs: a sleeping page cannot answer.
                    (None, None) => {
                        let (told, id) = (self.proxy.clone(), tab.id);
                        let asked = view.evaluate_script_with_callback(&ask, move |answer| {
                            let _ = told.send_event(Told::Keep(id, answer == "true"));
                        });
                        tab.asked = asked.is_ok().then_some(now);
                    }
                    // No answer: better to keep it.
                    (None, Some(at)) if at.elapsed() > ANSWER => tab.keep = Some(true),
                    (None, Some(_)) => {}
                }
            } else if tab.keep != Some(true)
                // A private tab is never closed: its sign-ins live only as long as it.
                && !tab.private
                && !tab.url.is_empty()
                && rest::close_now(idle, close_after, load)
            {
                tab.view = None;
                tab.sound = false;
            }
        }
    }

    /// Once a second: the star, sleeping tabs and the memory number.
    pub(super) fn tick(&mut self, count: u32) -> wry::Result<()> {
        if self.tabs.is_empty() {
            return Ok(());
        }
        // Opened as an event of its own, never from here: building a view runs a nested
        // message loop, which panics the window's loop when the timer fired between events.
        for url in files::handed_over(&self.folder) {
            let _ = self.proxy.send_event(Told::Handed(url));
        }
        self.look_for_update();
        let now = Instant::now();
        let mut revealed = false;
        for tab in &mut self.tabs {
            if tab.tidy > 0 {
                tab.tidy -= 1;
                if tab.tidy == 0
                    && let Some(view) = &tab.view
                    && !win::suspended(view)
                {
                    win::collect_garbage(view);
                }
            }
            if tab.reveal.is_some_and(|at| at <= now) {
                tab.reveal = None;
                revealed = true;
            }
        }
        if revealed {
            self.layout()?;
            if let Some(view) = &self.tabs[self.current()].view {
                view.focus()?;
            }
        }
        self.downloads.refresh(webview::progress);
        if self.panel == "downloads" {
            self.downloads.seen();
        }
        self.kept.retain(|(id, _)| self.downloads.busy(*id));
        self.sleep_and_close(now);
        self.rest();
        if count.is_multiple_of(5) {
            self.library.flush();
        }
        // Nobody reads the number while the window is minimized.
        if count.is_multiple_of(3) && self.minimized.is_none() {
            self.memory = win::memory(&self.ui) / (1024 * 1024);
        }
        self.password_tick();
        self.show()
    }
}
