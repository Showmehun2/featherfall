//! What the browser's own page and the keys ask for.

use super::*;

impl App {
    /// Takes in the bookmarks of an exported file; says what happened.
    pub(super) fn import_bookmarks(&mut self, text: &str) -> String {
        match import::bookmarks(text) {
            Ok(found) => {
                let mut added = 0;
                for mark in &found {
                    if !self.library.is_bookmarked(&mark.url) {
                        self.library.toggle_bookmark(&mark.url, &mark.title);
                        added += usize::from(self.library.is_bookmarked(&mark.url));
                    }
                }
                self.library.flush();
                format!("Added {added} bookmarks.")
            }
            Err(_) => "That is not a bookmarks file, or it is too big.".into(),
        }
    }

    /// Takes over what another browser of this computer has, and says what came.
    pub(super) fn import_browser(&mut self, id: &str) -> String {
        let Some(browser) = browsers::here().into_iter().find(|b| b.id == id) else {
            return "That browser was not found on this computer.".into();
        };
        // The copies hold the logins' cookies: they lie in the browser's own folder and go
        // at once.
        let scratch = self.folder.join("import-copy");
        let _ = std::fs::remove_dir_all(&scratch);
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| since.as_secs() as i64);
        let found = match std::fs::create_dir_all(&scratch) {
            Ok(()) => browsers::read(&browser, &scratch, now),
            Err(_) => firefox::Found::default(),
        };
        if let Err(e) = std::fs::remove_dir_all(&scratch) {
            eprintln!("featherfall: {e}");
        }
        let cookies = found
            .cookies
            .iter()
            .filter(|c| self.ui.set_cookie(&c.for_engine()).is_ok())
            .count();
        let mut marks = 0;
        for (url, title) in &found.bookmarks {
            if !self.library.is_bookmarked(url) {
                self.library.toggle_bookmark(url, title);
                marks += usize::from(self.library.is_bookmarked(url));
            }
        }
        let pages = self.library.take_history(found.history);
        self.library.flush();
        let name = browser.name;
        match browser.family {
            Family::Firefox => {
                format!("From {name}: {cookies} cookies, {pages} history pages, {marks} bookmarks.")
            }
            Family::Chrome => {
                format!("From {name}: {pages} history pages, {marks} bookmarks.")
            }
        }
    }

    /// Where the tab of this number stands.
    fn named(&self, id: &str) -> Option<usize> {
        id.parse().ok().and_then(|id| self.index(id))
    }

    pub(super) fn command(&mut self, command: &str, arg: &str) -> wry::Result<bool> {
        // Nothing is left to do once the last tab has gone.
        if self.tabs.is_empty() {
            return Ok(false);
        }
        // The tab menu names the tab it means; what acts on a page needs that one in front.
        let acts_on_page = matches!(
            command,
            "reader" | "faster" | "slower" | "normalspeed" | "pip" | "screenshot" | "translate"
        );
        if acts_on_page
            && let Ok(id) = arg.parse()
            && id != self.current
        {
            self.pick(id)?;
        }
        let i = self.current();
        match command {
            "ready" => {
                self.ready = true;
                self.sent.borrow_mut().clear();
                self.send_background()?;
            }
            "go" => {
                self.visit(arg, true)?;
                self.save();
            }
            "new" => self.new_tab("", self.tabs[i].private)?,
            // The window's own buttons and its moving, which the tabs' row has.
            "window" => match arg {
                "min" => self.window.set_minimized(true),
                "max" => self.window.set_maximized(!self.window.is_maximized()),
                "close" => return Ok(true),
                // Refused by the system only where there is nothing to move.
                "drag" => drop(self.window.drag_window()),
                "top" => drop(self.window.drag_resize_window(ResizeDirection::North)),
                _ => {}
            },
            "private" => {
                self.panel.clear();
                self.new_tab("", true)?;
            }
            "pick" => {
                if let Ok(id) = arg.parse() {
                    self.pick(id)?;
                }
            }
            "close" => {
                let closed = self.close(arg.parse().unwrap_or(self.current))?;
                self.save();
                return Ok(closed);
            }
            "back" => {
                let tab = &mut self.tabs[i];
                match &tab.view {
                    // Settings that took a page's place give it back.
                    view if std::mem::take(&mut tab.settings) => {
                        if view.is_some() {
                            tab.url.clone_from(&tab.last);
                        }
                    }
                    Some(view) if !tab.url.is_empty() && win::can_go_back(view) => {
                        win::go_back(view);
                    }
                    _ => tab.url.clear(),
                }
                tab.reveal = None;
                self.layout()?;
            }
            "forward" => {
                let tab = &mut self.tabs[i];
                if !tab.settings
                    && let Some(view) = &tab.view
                {
                    if tab.url.is_empty() {
                        tab.url.clone_from(&tab.last);
                    } else {
                        win::go_forward(view);
                    }
                }
                self.layout()?;
            }
            "reload" => {
                let tab = &mut self.tabs[i];
                if let Some(view) = &tab.view
                    && !tab.url.is_empty()
                {
                    tab.blocked = 0;
                    view.reload()?;
                }
            }
            "reopen" => {
                // A full row keeps the address for later.
                if self.tabs.len() < TABS
                    && let Some(url) = self.closed.take()
                {
                    self.new_tab(&url, false)?;
                    self.save();
                }
            }
            "mute" => {
                let at = arg.parse().ok().and_then(|id| self.index(id)).unwrap_or(i);
                let tab = &mut self.tabs[at];
                tab.muted = !tab.muted;
                if let Some(view) = &tab.view {
                    win_extras::mute(view, tab.muted);
                }
            }
            "pin" => {
                let at = arg.parse().ok().and_then(|id| self.index(id)).unwrap_or(i);
                self.pin(at);
                self.close_menu()?;
                self.save();
            }
            "tabmove" => {
                if let Some((id, to)) = arg.split_once(' ')
                    && let Some(at) = id.parse().ok().and_then(|id| self.index(id))
                    && let Ok(to) = to.parse()
                {
                    self.move_tab(at, to);
                    self.save();
                }
            }
            "pip" => {
                self.close_menu()?;
                let tab = &self.tabs[self.current()];
                if let Some(view) = &tab.view
                    && !tab.url.is_empty()
                {
                    win_extras::picture_in_picture(view);
                }
            }
            "screenshot" => self.screenshot()?,
            "split" => self.split_with(arg.parse().ok())?,
            "group" => {
                let (at, colour) = match arg.split_once(' ') {
                    Some((id, colour)) => (self.named(id), colour),
                    None => (Some(i), arg),
                };
                if let Some(at) = at {
                    self.group(at, colour);
                }
            }
            "groupname" => self.name_group(i, arg),
            "namegroup" => {
                if let Some((id, name)) = arg.split_once(' ')
                    && let Some(at) = self.named(id)
                {
                    self.name_group(at, name);
                }
            }
            "groupadd" => {
                if let Some((id, other)) = arg.split_once(' ')
                    && let Ok(id) = id.parse()
                    && let Ok(other) = other.parse()
                {
                    self.group_add(id, other);
                }
            }
            "groupnew" => {
                if let Ok(id) = arg.parse() {
                    self.group_new(id)?;
                }
            }
            "qrfor" => {
                if let Some(at) = self.named(arg)
                    && !self.tabs[at].url.is_empty()
                    && let Some((size, path)) = addons::qr(&self.tabs[at].url)
                {
                    let qr = json!({ "size": size, "path": path, "url": self.tabs[at].url });
                    self.ui.evaluate_script(&format!("ff.qr({qr})"))?;
                }
            }
            "settings" => self.open_settings(arg)?,
            "section" => self.section = arg.chars().take(20).collect(),
            "translate" => {
                self.close_menu()?;
                let url = &self.tabs[self.current()].url;
                let to = self.saved.settings.translation();
                // A translated page goes back to what it was.
                let next = translate::original(url).or_else(|| translate::translated(url, to));
                if let Some(next) = next {
                    self.visit(&next, false)?;
                    self.save();
                }
            }
            "search" => {
                self.visit(&search_url(arg, &self.saved.settings.search), true)?;
                self.save();
            }
            "hole" => {
                self.hole = look::popup(arg);
                self.layout()?;
            }
            "reader" => {
                self.close_menu()?;
                self.run_in_page(addons::READER)?;
            }
            "faster" => self.run_in_page(&addons::speed_script(0.25))?,
            "slower" => self.run_in_page(&addons::speed_script(-0.25))?,
            "normalspeed" => self.run_in_page(&addons::speed_script(0.0))?,
            "getupdate" => self.get_update()?,
            "releasepage" => self.show_release()?,
            "find" => {
                let tab = &self.tabs[i];
                if let Some(view) = &tab.view
                    && !tab.url.is_empty()
                {
                    view.focus()?;
                    win_extras::find(view);
                }
            }
            "fullscreen" => {
                self.wide = !self.wide;
                self.fill_screen();
            }
            "zoom_in" | "zoom_out" | "zoom_reset" => {
                let tab = &self.tabs[i];
                if let Some(view) = &tab.view
                    && !tab.url.is_empty()
                {
                    let zoom = extras::zoom_step(win_extras::zoom(view), command);
                    win_extras::set_zoom(view, zoom);
                    if !tab.private {
                        self.sites.set_zoom(icon_key(&tab.url), zoom);
                    }
                }
            }
            "site" => {
                let private = self.tabs[i].private;
                let site = icon_key(&self.tabs[i].url).to_string();
                self.sites.toggle(&site, private);
                self.apply_rules();
                return self.command("reload", "");
            }
            "next" | "prev" | "tab1" | "tab2" | "tab3" | "tab4" | "tab5" | "tab6" | "tab7"
            | "tab8" | "tab9" => {
                if let Some(at) = extras::tab_target(command, i, self.tabs.len()) {
                    self.pick(self.tabs[at].id)?;
                }
            }
            "home" => {
                self.tabs[i].settings = false;
                self.tabs[i].url.clear();
                self.tabs[i].reveal = None;
                self.layout()?;
            }
            "add" => {
                let before = self.saved.shortcuts.len();
                self.saved.add_shortcut(arg);
                self.save();
                // Through the proxy the pages use, whatever the setting says by now.
                if self.saved.shortcuts.len() > before
                    && let Some(site) = self.saved.shortcuts.last()
                {
                    self.fetch_icon(site.clone());
                }
            }
            "move" | "rename" | "planet" => {
                self.saved.arrange(command, arg);
                self.save();
            }
            "remove" => {
                self.saved.remove_shortcut(arg);
                self.save();
            }
            "bookmark" => {
                let tab = &self.tabs[i];
                if !tab.url.is_empty() {
                    self.library.toggle_bookmark(&tab.url, &tab.title);
                    self.library.flush();
                    self.send_found()?;
                }
            }
            "history" => {
                let next = if self.panel == "history" {
                    ""
                } else {
                    "history"
                };
                return self.command("panel", next);
            }
            "lookup" => {
                self.query = arg.chars().take(200).collect();
                self.send_found()?;
            }
            "forget" => {
                if self.panel == "bookmarks" {
                    self.library.remove_bookmark(arg);
                } else {
                    self.library.forget(arg);
                }
                self.library.flush();
                self.send_found()?;
            }
            "clearhistory" => {
                self.library.clear_history();
                self.library.flush();
                self.send_found()?;
            }
            "suggest" => self.send_suggestions(arg)?,
            "panel" => {
                self.query.clear();
                // Opening or leaving the downloads counts as having seen what finished.
                if arg == "downloads" || self.panel == "downloads" {
                    self.downloads.seen();
                }
                self.panel = arg.to_string();
                self.layout()?;
                if !arg.is_empty() {
                    self.ui.focus()?;
                }
            }
            "background" => {
                if arg.starts_with("data:image/") && arg.len() < 8_000_000 {
                    let _ = std::fs::create_dir_all(&self.folder);
                    if let Err(e) = std::fs::write(self.folder.join("background.txt"), arg) {
                        eprintln!("featherfall: {e}");
                    }
                    self.send_background()?;
                }
            }
            "nopicture" => {
                // It may not be there.
                let _ = std::fs::remove_file(self.folder.join("background.txt"));
                self.send_background()?;
            }
            "clear" => {
                self.downloads.clear();
                self.icons.clear();
                self.sites.forget();
                self.apply_rules();
                self.closed.clear();
                self.library.clear_history();
                self.library.flush();
                if let Err(e) = win::clear(&self.ui, || {}) {
                    eprintln!("featherfall: {e}");
                }
            }
            "downloads" => {
                if let Some(home) = platform::home() {
                    open_folder(&home.join("Downloads"));
                }
            }
            "dl" => self.download(arg),
            "importbookmarks" => {
                let said = self.import_bookmarks(arg);
                self.note(&said)?;
            }
            "importbrowser" => {
                let said = self.import_browser(arg);
                self.note(&said)?;
            }
            "importsettings" => {
                let said = if import::import_settings(arg, &mut self.saved).is_ok() {
                    self.apply_rules();
                    self.save();
                    "Settings taken over. Check the privacy switches."
                } else {
                    "That is not a Featherfall settings file."
                };
                self.note(said)?;
            }
            "exportsettings" => {
                let written = platform::home().is_some_and(|home| {
                    let file = home.join("Downloads/featherfall-settings.json");
                    std::fs::write(file, import::export_settings(&self.saved)).is_ok()
                });
                self.note(if written {
                    "Saved to Downloads as featherfall-settings.json."
                } else {
                    "Could not write to the Downloads folder."
                })?;
            }
            "extfolder" => open_folder(&self.folder.join("extensions")),
            "address" => {
                self.leave_full_screen();
                self.layout()?;
                self.ui.focus()?;
                self.ui.evaluate_script(
                    "(document.getElementById(document.getElementById('top').hidden?'where':'addr')).focus()",
                )?;
            }
            _ if command.starts_with("pw") => self.password_command(command, arg)?,
            _ => {
                let set = command.strip_prefix("set:");
                if set.is_some() || command == "default" {
                    match set {
                        Some(name) => self.saved.settings.set(name, arg),
                        None => self.saved.settings.reset(arg),
                    }
                    self.apply_rules();
                    self.save();
                    if set.unwrap_or(arg) == "app_icon" {
                        let icon = crate::model::icon_resource(&self.saved.settings.app_icon);
                        win::app_icon(&self.window, icon);
                    }
                    // Where the tabs stand changes where the page goes.
                    self.layout()?;
                }
            }
        }
        Ok(false)
    }

    /// A button of the downloads list: `action` or `action:id`.
    pub(super) fn download(&mut self, arg: &str) {
        let (action, id) = arg.split_once(':').unwrap_or((arg, ""));
        if action == "clear" {
            self.downloads.clear();
            return;
        }
        let Some(item) = id.parse().ok().and_then(|id| self.downloads.get(id)) else {
            return;
        };
        match action {
            "open" if item.state == downloads::State::Done => downloads::open(&item.path),
            "show" => downloads::show_in_folder(&item.path),
            _ => webview::act(&item.handle, action),
        }
        self.downloads.refresh(webview::progress);
    }
}
