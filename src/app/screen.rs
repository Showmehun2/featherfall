//! Where the views go, and what the browser's own page is sent.

use super::*;

impl App {
    /// Closes the menu, so that the whole page is there again.
    pub(super) fn close_menu(&mut self) -> wry::Result<()> {
        self.panel.clear();
        self.layout()
    }

    pub(super) fn screenshot(&mut self) -> wry::Result<()> {
        self.close_menu()?;
        let tab = &self.tabs[self.current()];
        let (Some(view), Some(home)) = (&tab.view, platform::home()) else {
            return Ok(());
        };
        if tab.url.is_empty() {
            return Ok(());
        }
        let folder = home.join("Downloads");
        let _ = std::fs::create_dir_all(&folder);
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let path = extras::screenshot_path(&folder, stamp);
        let saved = path.clone();
        // Showing the file says it is done.
        let done = move || downloads::show_in_folder(&saved.to_string_lossy());
        if let Err(e) = win_extras::screenshot(view, &path, done) {
            eprintln!("featherfall: {e}");
        }
        Ok(())
    }

    pub(super) fn fill_screen(&self) {
        let fill = self.full || self.wide;
        self.window
            .set_fullscreen(fill.then_some(Fullscreen::Borderless(None)));
    }

    /// Gives a page the size chosen for its site. Private tabs keep the normal one.
    pub(super) fn zoom_to_site(&self, i: usize) {
        let tab = &self.tabs[i];
        if let Some(view) = &tab.view
            && !tab.private
        {
            win_extras::set_zoom(view, self.sites.zoom(icon_key(&tab.url)));
        }
    }

    pub(super) fn focus_current(&self) -> wry::Result<()> {
        let tab = &self.tabs[self.current()];
        match &tab.view {
            Some(view) if !tab.url.is_empty() && tab.reveal.is_none() => view.focus(),
            _ => self.ui.focus(),
        }
    }

    /// Windows gives a returning window the keyboard, but not the view that had it: typing
    /// and the browser's keys would go nowhere.
    pub(super) fn focus_again(&self) -> wry::Result<()> {
        if self.tabs.is_empty() {
            Ok(())
        } else if self.ui_focused || !self.panel.is_empty() {
            self.ui.focus()
        } else {
            self.focus_current()
        }
    }

    /// Puts every view where it belongs.
    pub(super) fn layout(&self) -> wry::Result<()> {
        // Minimized, nothing is placed or shown until the window is back.
        if self.minimized.is_some() {
            return Ok(());
        }
        let area = size(&self.window);
        self.ui
            .set_bounds(rect(0.0, 0.0, area.width, area.height))?;
        let beside = self.beside();
        for tab in &self.tabs {
            let Some(view) = &tab.view else { continue };
            let here = tab.id == self.current && !tab.url.is_empty() && tab.reveal.is_none();
            let there = beside == Some(tab.id) && self.tabs[self.current()].reveal.is_none();
            let shown = here || (there && !self.full);
            let mut covered = false;
            if shown {
                // The whole screen for a video; else the page stands where the layout puts it.
                let (x, y, width, height) = if self.full {
                    (0.0, 0.0, area.width, area.height)
                } else {
                    let settings = &self.saved.settings;
                    let room = look::room(&settings.layout, settings.vertical_tabs)
                        .sized(settings.bar_size, settings.tab_size);
                    let window = (area.width, area.height);
                    let second = beside.map(|_| there);
                    // Opera's menu alone opens at the left; its other panels at the right.
                    let room = room.menu_at_left(self.panel == "menu");
                    look::page_box(window, &room, !self.panel.is_empty(), second)
                };
                view.set_bounds(rect(x, y, width, height))?;
                // Changed since this page was last shown: a new page is given it as it loads.
                let tint = self.saved.settings.colorblind;
                self.tint.set(tint);
                if tab.tinted.replace(tint) != tint {
                    win::tint(view, tint);
                }
                // A popup of the browser's page shows through where it lies over this one.
                let scale = self.window.scale_factor();
                let real = |length: f64| (length * scale).round() as i32;
                let hole = self
                    .hole
                    .filter(|_| !self.full)
                    .and_then(|popup| look::hole((x, y, width, height), popup));
                covered = !win::CUTS && hole.is_some();
                win::cut(view, (real(width), real(height)), hole.map(|h| h.map(real)));
            }
            view.set_visible(shown && !covered)?;
            // A page nobody looks at may give memory back.
            let level = if tab.id == self.current || there {
                MemoryUsageLevel::Normal
            } else {
                MemoryUsageLevel::Low
            };
            let _ = view.set_memory_usage_level(level);
        }
        Ok(())
    }

    /// Gives the browser's page the icons of its tabs and shortcuts, when they are other
    /// ones than last time: pictures are too big to go with every change.
    fn send_icons(&self) -> wry::Result<()> {
        let names: std::collections::BTreeSet<&str> = self
            .tabs
            .iter()
            .map(|t| host(&t.url))
            .chain(self.saved.shortcuts.iter().map(String::as_str))
            .filter(|name| self.icons.get(icon_key(name)).is_some())
            .collect();
        let set = format!("{} {names:?}", self.icons.version());
        if *self.icons_sent.borrow() == set {
            return Ok(());
        }
        let icons: serde_json::Map<String, serde_json::Value> = names
            .iter()
            .filter_map(|name| Some((name.to_string(), json!(self.icons.get(icon_key(name))?))))
            .collect();
        self.ui
            .evaluate_script(&format!("ff.icons({})", serde_json::Value::from(icons)))?;
        *self.icons_sent.borrow_mut() = set;
        // The state follows even if it is the same, so that the page draws them.
        self.sent.borrow_mut().clear();
        Ok(())
    }

    /// Gives the browser's page the words of the chosen language, and of no other, when it is
    /// another one than last time.
    fn send_words(&self) -> wry::Result<()> {
        let code = &self.saved.settings.language;
        if *self.words_sent.borrow() == *code {
            return Ok(());
        }
        let script = format!("ff.words({},{})", json!(code), lang::words(code));
        self.ui.evaluate_script(&script)?;
        self.words_sent.borrow_mut().clone_from(code);
        // The state follows even if it is the same, so that the page is drawn in them.
        self.sent.borrow_mut().clear();
        Ok(())
    }

    /// Sends the browser's page what to show.
    pub(super) fn show(&self) -> wry::Result<()> {
        // The browser's own page may sleep while minimized; it is told when the window is back.
        if !self.ready || self.tabs.is_empty() || self.minimized.is_some() {
            return Ok(());
        }
        self.send_words()?;
        self.send_icons()?;
        let tab = &self.tabs[self.current()];
        let settings = &self.saved.settings;
        // In the dark the settings are black, and their title bar with them; the advanced
        // theme's title bar keeps the colour chosen for it.
        let sky = if tab.settings && settings.dark_sites && settings.theme != "custom" {
            [0; 3]
        } else {
            look::sky(
                &settings.theme,
                settings.chosen_sky(),
                tab.private,
                settings.og_themes,
            )
        };
        if self.painted.replace(sky) != sky {
            win::title_bar(&self.window, sky);
        }
        let tabs: Vec<_> = self
            .tabs
            .iter()
            .map(|t| {
                json!({
                    "id": t.id,
                    "title": t.title,
                    "host": host(&t.url),
                    "asleep": t.asleep,
                    "private": t.private,
                    "current": t.id == self.current,
                    "muted": t.muted,
                    "sound": t.sound,
                    "pinned": t.pinned,
                    "group": t.group,
                    "split": self.split == Some(t.id),
                    "page": !t.url.is_empty(),
                    "settings": t.settings,
                    "translated": translate::original(&t.url).is_some(),
                })
            })
            .collect();
        let extensions =
            if self.panel == "extensions" || (tab.settings && self.section == "extensions") {
                extension_names(&self.folder.join("extensions"))
            } else {
                Vec::new()
            };
        // Looked for only while the page that offers them is open.
        let others: Vec<_> = if tab.settings && self.section == "about" {
            browsers::here()
                .iter()
                .map(|b| json!([b.id, b.name]))
                .collect()
        } else {
            Vec::new()
        };
        let downloads = if self.panel == "downloads" {
            self.downloads.json()
        } else {
            Vec::new()
        };
        let qr = (self.panel == "qr" && !tab.url.is_empty())
            .then(|| addons::qr(&tab.url))
            .flatten()
            .map(|(size, path)| json!({ "size": size, "path": path }));
        let mut state = json!({
            "qr": qr,
            "groups": self.group_names,
            "update": self.release.as_ref().map(|r| &r.version),
            "updateState": self.release.as_ref().map(|r| match (&r.setup, self.getting) {
                (None, _) => "page",
                (Some(_), "") => "ready",
                (Some(_), state) => state,
            }),
            "downloads": downloads,
            "downloading": self.downloads.summary(),
            "siteOff": self.sites.is_off(icon_key(&tab.url), tab.private),
            "page": !tab.url.is_empty() && tab.reveal.is_none(),
            "settingsPage": tab.settings,
            "maximized": self.window.is_maximized(),
            "full": self.full || self.wide,
            "native": platform::NATIVE_FRAME,
            // Whether the back arrow leads anywhere: on a page as the engine says; the
            // settings give back the page they took the place of.
            "back": tab.view.as_ref().is_some_and(|view| {
                tab.settings
                    || (!tab.url.is_empty() && tab.reveal.is_none() && win::can_go_back(view))
            }),
            "forward": !tab.settings && tab.view.as_ref().is_some_and(|view| {
                if tab.url.is_empty() {
                    !tab.last.is_empty()
                } else {
                    win::can_go_forward(view)
                }
            }),
            "section": self.section,
            "browsers": others,
            "languages": tab.settings.then_some(translate::LANGUAGES),
            "translated": translate::original(&tab.url).is_some(),
            "tabs": tabs,
            "url": tab.url,
            "bookmarked": self.library.is_bookmarked(&tab.url),
            "blocked": if tab.url.is_empty() { 0 } else { tab.blocked },
            "memory": self.memory,
            "shortcuts": self.saved.shortcuts,
            "names": self.saved.names,
            "planets": self.saved.planets,
            "settings": self.saved.settings,
            "defaults": crate::model::Settings::defaults(),
            "panel": (!self.panel.is_empty()).then_some(&self.panel),
            "extensions": extensions,
        });
        self.password_state(&mut state);
        // Most ticks change nothing; the page then has nothing to redraw.
        let script = format!("ff.apply({state})");
        if *self.sent.borrow() == script {
            return Ok(());
        }
        self.ui.evaluate_script(&script)?;
        *self.sent.borrow_mut() = script;
        Ok(())
    }

    /// Entries for the page, with the icons the browser already has for them.
    pub(super) fn entries(
        &self,
        entries: &[&crate::library::Entry],
    ) -> (serde_json::Value, serde_json::Value) {
        let icons: serde_json::Map<String, serde_json::Value> = entries
            .iter()
            .map(|e| host(&e.url))
            .filter_map(|name| Some((name.to_string(), json!(self.icons.get(icon_key(name))?))))
            .collect();
        (json!(entries), icons.into())
    }

    /// Fills the open list of bookmarks or history.
    pub(super) fn send_found(&self) -> wry::Result<()> {
        let found = match self.panel.as_str() {
            "bookmarks" => self.library.bookmarks(&self.query, 200),
            "history" => self.library.history(&self.query, 100),
            _ => return Ok(()),
        };
        let (list, icons) = self.entries(&found);
        let kind = json!(self.panel);
        self.ui
            .evaluate_script(&format!("ff.found({kind},{list},{icons})"))
    }

    pub(super) fn send_suggestions(&mut self, typed: &str) -> wry::Result<()> {
        let found = self.library.suggest(typed, 6);
        let (list, icons) = self.entries(&found);
        // What the search engine thinks follows when it has answered.
        let settings = &self.saved.settings;
        if settings.suggestions
            && !self.tabs[self.current()].private
            && suggest::wanted(typed, &settings.search)
        {
            let _ = self
                .searcher
                .send((settings.search.clone(), typed.to_string()));
        }
        let typed = json!(typed);
        self.ui
            .evaluate_script(&format!("ff.suggest({typed},{list},{icons})"))
    }

    pub(super) fn send_background(&self) -> wry::Result<()> {
        let picture = std::fs::read_to_string(self.folder.join("background.txt")).ok();
        self.ui
            .evaluate_script(&format!("ff.background({})", json!(picture)))
    }

    /// Tells the person something in the open menu.
    pub(super) fn note(&self, text: &str) -> wry::Result<()> {
        self.ui
            .evaluate_script(&format!("ff.note({})", json!(text)))
    }
}
