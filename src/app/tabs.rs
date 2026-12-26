//! Opening, picking, closing, pinning and recovering tabs.

use super::*;

impl App {
    /// `opener` is given for a page's own window, which must share its environment.
    pub(super) fn page_view(
        &mut self,
        id: usize,
        private: bool,
        opener: Option<Environment>,
    ) -> wry::Result<WebView> {
        let title = self.proxy.clone();
        let area = size(&self.window);
        let theme = self.site_theme();
        let mut builder = WebViewBuilder::new_with_web_context(&mut self.context)
            .with_bounds(rect(0.0, TOP, area.width, area.height - TOP))
            .with_visible(false)
            .with_focused(false)
            .with_incognito(private)
            .with_theme(theme)
            .with_additional_browser_args(self.switches.clone())
            .with_browser_extensions_enabled(self.extensions)
            .with_document_title_changed_handler(move |text| {
                let _ = title.send_event(Told::Title(id, text));
            });
        if self.saved.settings.do_not_track {
            builder = builder.with_initialization_script_for_main_only(PRIVACY_SCRIPT, false);
            builder =
                builder.with_initialization_script_for_main_only(rest::keeper(&self.keeper), false);
        }
        if self.extensions {
            let folder = self.folder.join("extensions");
            if folder.is_dir() {
                builder = builder.with_extensions_path(folder);
            }
        }
        if let Some(environment) = opener {
            builder = builder.with_environment(environment);
        }
        self.tint.set(self.saved.settings.colorblind);
        #[cfg(not(windows))]
        {
            builder = win::prepare(builder, id, &self.rules, &self.tint, &self.proxy);
        }
        let view = platform::build(builder, &self.window)?;
        #[cfg(not(windows))]
        {
            let on = {
                let rules = self.rules.borrow();
                let url = self.index(id).map_or("", |i| self.tabs[i].url.as_str());
                (rules.block || rules.hide) && !rules.is_off(url, private)
            };
            win::filter(&view, &self.rules, on);
        }
        if let Err(e) = win::guard(&view, id, private, self.rules.clone(), self.proxy.clone()) {
            eprintln!("featherfall: {e}");
        }
        if let Err(e) = win_extras::watch(&view, id, self.proxy.clone()) {
            eprintln!("featherfall: {e}");
        }
        if self.index(id).is_some_and(|i| self.tabs[i].muted) {
            win_extras::mute(&view, true);
        }
        if let Err(e) = win::focus_told(&view, false, self.proxy.clone()) {
            eprintln!("featherfall: {e}");
        }
        if let Some(i) = self.index(id) {
            // A new view has nothing in it yet, whatever the one before had.
            self.tabs[i].ads = Default::default();
            let on = self.saved.settings.blocker && !self.sites.is_off("youtube.com", private);
            win::youtube_ads(&view, on, &self.tabs[i].ads);
        }
        #[cfg(windows)]
        if let Err(e) = win::tint_new_pages(&view, self.tint.clone()) {
            eprintln!("featherfall: {e}");
        }
        if let Err(e) = win::watch(&view, id, self.proxy.clone()) {
            eprintln!("featherfall: {e}");
        }
        Ok(view)
    }

    pub(super) fn blank_tab(&mut self, private: bool) -> usize {
        let id = self.next;
        self.next += 1;
        self.tabs.push(Tab {
            id,
            url: String::new(),
            last: String::new(),
            title: String::new(),
            private,
            view: None,
            asleep: false,
            seen: Instant::now(),
            blocked: 0,
            reveal: None,
            muted: false,
            settings: false,
            sound: false,
            pinned: false,
            group: "",
            keep: None,
            asked: None,
            trimmed: 0,
            tinted: Default::default(),
            ads: Default::default(),
            tidy: 0,
        });
        id
    }

    pub(super) fn new_tab(&mut self, url: &str, private: bool) -> wry::Result<()> {
        if self.tabs.len() >= TABS {
            return Ok(());
        }
        let id = self.blank_tab(private);
        self.pick(id)?;
        if !url.is_empty() {
            self.visit(url, false)?;
        }
        Ok(())
    }

    /// A page from the last run, as a sleeping tab: nothing is loaded until it is picked.
    pub(super) fn restore(&mut self, url: &str) {
        if self.tabs.len() >= TABS || !is_web(url) {
            return;
        }
        self.blank_tab(false);
        if let Some(tab) = self.tabs.last_mut() {
            tab.url = url.into();
            tab.last = url.into();
            tab.asleep = true;
        }
    }

    /// Opens an address or a search in the current tab, with the star first if asked.
    pub(super) fn visit(&mut self, typed: &str, star: bool) -> wry::Result<()> {
        if typed.trim().is_empty() {
            return Ok(());
        }
        let mut url = to_url(typed, &self.saved.settings.search);
        if self.saved.settings.clean_links {
            url = clean_link(&url).unwrap_or(url);
        }
        self.hole = None;
        let i = self.current();
        if self.tabs[i].view.is_none() {
            let (id, private) = (self.tabs[i].id, self.tabs[i].private);
            self.tabs[i].view = Some(self.page_view(id, private, None)?);
        }
        let star = !std::mem::take(&mut self.tabs[i].settings)
            && star
            && self.tabs[i].url.is_empty()
            && self.saved.settings.motion
            && self.saved.settings.shooting_star;
        let tab = &mut self.tabs[i];
        if let Some(view) = &tab.view {
            win::wake(view);
            view.load_url(&url)?;
        }
        tab.asleep = false;
        tab.blocked = 0;
        tab.title.clear();
        tab.url.clone_from(&url);
        tab.last = url;
        tab.reveal = star.then(|| Instant::now() + STAR);
        self.zoom_to_site(i);
        self.layout()
    }

    pub(super) fn leave_full_screen(&mut self) {
        if !self.full {
            return;
        }
        self.full = false;
        self.window.set_fullscreen(None);
        if let Some(view) = self
            .index(self.current)
            .and_then(|i| self.tabs[i].view.as_ref())
        {
            // The page may be gone already; then there is nothing to tell.
            let _ = view.evaluate_script("document.exitFullscreen&&document.exitFullscreen()");
        }
    }

    pub(super) fn pick(&mut self, id: usize) -> wry::Result<()> {
        let Some(at) = self.index(id) else {
            return Ok(());
        };
        if id != self.current {
            self.leave_full_screen();
        }
        if let Some(old) = self.index(self.current) {
            self.tabs[old].seen = Instant::now();
            self.tabs[old].reveal = None;
        }
        // Picking the tab beside swaps the two.
        if self.split == Some(id) {
            self.split = Some(self.current);
        }
        self.current = id;
        self.hole = None;
        self.tabs[at].seen = Instant::now();
        self.tabs[at].asleep = false;
        self.tabs[at].keep = None;
        self.tabs[at].asked = None;
        self.tabs[at].trimmed = 0;
        if self.tabs[at].view.is_none() && !self.tabs[at].url.is_empty() {
            // It was closed to save memory.
            let (private, url) = (self.tabs[at].private, self.tabs[at].url.clone());
            let view = self.page_view(id, private, None)?;
            view.load_url(&url)?;
            self.tabs[at].view = Some(view);
            self.zoom_to_site(at);
        }
        if let Some(view) = &self.tabs[at].view {
            win::wake(view);
        }
        self.layout()
    }

    /// Goes to the settings, at `section` if one is named. They have one tab: an empty one is
    /// used for it, else a new one.
    pub(super) fn open_settings(&mut self, section: &str) -> wry::Result<()> {
        if !section.is_empty() {
            self.section = section.chars().take(20).collect();
        }
        self.panel.clear();
        let id = match self.tabs.iter().find(|t| t.settings) {
            Some(tab) => tab.id,
            None => {
                let i = self.current();
                let tab = &self.tabs[i];
                let id = if (tab.url.is_empty() && !tab.private) || self.tabs.len() >= TABS {
                    // With no room for another, the page in front makes way.
                    tab.id
                } else {
                    self.blank_tab(false)
                };
                if let Some(at) = self.index(id) {
                    let tab = &mut self.tabs[at];
                    // "Back" gives a page that made way again.
                    tab.last = std::mem::take(&mut tab.url);
                    tab.reveal = None;
                    tab.settings = true;
                }
                id
            }
        };
        self.pick(id)
    }

    /// A window a page asked for becomes a tab, under the same rules as any other.
    pub(super) fn popup(&mut self) -> wry::Result<()> {
        let Some(popup) = self.rules.borrow_mut().popups.pop_front() else {
            return Ok(());
        };
        let Some(at) = self.index(popup.opener) else {
            return Ok(());
        };
        match new_window(&popup.url, popup.clicked) {
            NewWindow::Refuse => {}
            // Going there makes WebView2 ask the person before it starts a program.
            NewWindow::Program => {
                if let Some(view) = &self.tabs[at].view {
                    view.load_url(&popup.url)?;
                }
            }
            NewWindow::Tab => {
                let blocked = {
                    let rules = self.rules.borrow();
                    rules.block
                        && !rules.is_off(&self.tabs[at].url, self.tabs[at].private)
                        && rules.engine.as_ref().is_some_and(|e| {
                            blocker::blocks(e, &popup.url, &self.tabs[at].url, "subdocument")
                        })
                };
                if blocked {
                    self.tabs[at].blocked += 1;
                } else if self.tabs.len() < TABS {
                    let private = self.tabs[at].private;
                    let Some(environment) = self.tabs[at].view.as_ref().map(|v| v.environment())
                    else {
                        return Ok(());
                    };
                    let id = self.blank_tab(private);
                    let view = self.page_view(id, private, Some(environment))?;
                    // Before the view has gone anywhere, so that it keeps its opener.
                    popup.accept(&view);
                    if let Some(tab) = self.tabs.last_mut() {
                        // Not the address asked for: until it arrives (it may never, with
                        // a "204" answer) the opener can write into the blank page, which
                        // must not carry another site's name.
                        tab.url = "about:blank".into();
                        tab.view = Some(view);
                    }
                    self.pick(id)?;
                }
            }
        }
        Ok(())
    }

    /// True if the window should close.
    pub(super) fn close(&mut self, id: usize) -> wry::Result<bool> {
        let Some(at) = self.index(id) else {
            return Ok(false);
        };
        if id == self.current {
            self.leave_full_screen();
        }
        let tab = self.tabs.remove(at);
        if self.split == Some(id) {
            self.split = None;
        }
        // Settings may hold the place of a page, which "reopen" then brings back.
        let gone = if tab.settings { &tab.last } else { &tab.url };
        self.closed.keep(gone, tab.private);
        if tab.private && !self.tabs.iter().any(|t| t.private) {
            self.sites.forget_private();
            self.apply_rules();
        }
        if let Some(view) = tab.view
            && self.downloads.busy(id)
        {
            // Closing the view would end its downloads.
            view.set_visible(false)?;
            view.load_url("about:blank")?;
            self.kept.push((id, view));
        }
        self.downloads.tab_closed(id);
        if self.tabs.is_empty() {
            return Ok(true);
        }
        if id == self.current {
            let next = self.tabs[at.min(self.tabs.len() - 1)].id;
            self.pick(next)?;
        }
        Ok(false)
    }

    /// How many tabs are pinned; they are the first ones.
    pub(super) fn pins(&self) -> usize {
        self.tabs.iter().filter(|t| t.pinned).count()
    }

    pub(super) fn pin(&mut self, at: usize) {
        let mut tab = self.tabs.remove(at);
        tab.pinned = !tab.pinned;
        // The end of the pinned ones when pinned, the start of the others when not.
        let wanted = if tab.pinned { usize::MAX } else { 0 };
        let to = extras::tab_place(wanted, self.pins(), self.tabs.len(), tab.pinned);
        self.tabs.insert(to, tab);
    }

    pub(super) fn move_tab(&mut self, at: usize, wanted: usize) {
        let tab = self.tabs.remove(at);
        let to = extras::tab_place(wanted, self.pins(), self.tabs.len(), tab.pinned);
        self.tabs.insert(to, tab);
    }

    /// The pinned tabs of the last run; each loads only when picked.
    pub(super) fn restore_pinned(&mut self) {
        // One place stays free for a new tab.
        for url in self.saved.pinned.clone().into_iter().take(TABS - 1) {
            if is_web(&url) {
                self.blank_tab(false);
                if let Some(tab) = self.tabs.last_mut() {
                    tab.pinned = true;
                    tab.asleep = true;
                    tab.url.clone_from(&url);
                    tab.last = url;
                }
            }
        }
    }

    /// Carries on after a process ended.
    pub(super) fn failed(&mut self, id: usize, what: Failed) -> wry::Result<()> {
        match what {
            Failed::Engine => {
                match self.restarts.ask(Instant::now()) {
                    Restart::Yes => {}
                    Restart::Already => return Ok(()),
                    Restart::GiveUp => {
                        let said = "The web engine keeps stopping. Please start Featherfall again.";
                        win::tell(&lang::tr(&self.saved.settings.language, said));
                        self.close_passwords();
                        self.save();
                        std::process::exit(1);
                    }
                }
                // The page views go first, so the new browser's page lies below the new ones.
                // Views kept only to finish a download died with the engine too.
                self.kept.clear();
                for tab in &mut self.tabs {
                    tab.view = None;
                    tab.asleep = false;
                }
                self.ready = false;
                self.ui = ui_view(
                    &mut self.context,
                    &self.window,
                    &self.switches,
                    self.extensions,
                    &self.proxy,
                )?;
                self.pick(self.current)?;
            }
            Failed::Page if id == 0 => {
                self.ready = false;
                self.ui.load_html(&look::page())?;
            }
            Failed::Page => {
                let Some(i) = self.index(id) else {
                    return Ok(());
                };
                let tab = &mut self.tabs[i];
                if tab.id != self.current || tab.url.is_empty() {
                    // Not looked at: it loads again when picked.
                    tab.view = None;
                    tab.asleep = false;
                } else if let Some(view) = &tab.view {
                    view.load_html(&recover::crash_page(
                        &self.saved.settings.language,
                        &tab.url,
                    ))?;
                }
            }
        }
        Ok(())
    }
}
