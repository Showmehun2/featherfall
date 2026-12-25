//! Split screen, tab groups, reader view, video speed and the QR code.

use super::*;

impl App {
    /// The tab shown beside the current one, if it can be shown now.
    pub(super) fn beside(&self) -> Option<usize> {
        let current = &self.tabs[self.current()];
        let other = &self.tabs[self.index(self.split?)?];
        (other.id != current.id && !current.url.is_empty() && !other.url.is_empty())
            .then_some(other.id)
    }

    /// Puts a tab beside the current one; anything that names no page ends the split.
    pub(super) fn split_with(&mut self, id: Option<usize>) -> wry::Result<()> {
        self.split = None;
        if let Some(id) = id
            && id != self.current
            && let Some(at) = self.index(id)
            && !self.tabs[at].url.is_empty()
        {
            if self.tabs[at].view.is_none() {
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
            self.tabs[at].asleep = false;
            self.split = Some(id);
        }
        self.close_menu()
    }

    /// Gives a tab a group colour, or takes it away.
    pub(super) fn group(&mut self, i: usize, colour: &str) {
        self.tabs[i].group = addons::GROUPS
            .iter()
            .find(|c| **c == colour)
            .copied()
            .unwrap_or_default();
        // Tabs of one colour stand together.
        let colour = self.tabs[i].group;
        if !colour.is_empty()
            && !self.tabs[i].pinned
            && let Some(last) = (0..self.tabs.len())
                .rev()
                .find(|&at| at != i && self.tabs[at].group == colour && !self.tabs[at].pinned)
        {
            self.move_tab(i, if last > i { last } else { last + 1 });
        }
    }

    /// Gives a tab a colour of its own if it has no group yet, and says which it has.
    fn grouped(&mut self, id: usize) -> &'static str {
        let Some(i) = self.index(id) else {
            return "";
        };
        if self.tabs[i].group.is_empty() {
            let colour = addons::free_group(self.tabs.iter().map(|t| t.group));
            self.group(i, colour);
        }
        self.index(id).map_or("", |i| self.tabs[i].group)
    }

    /// Puts another tab in this one's group, or takes it out if it is in it.
    pub(super) fn group_add(&mut self, id: usize, other: usize) {
        if id == other || self.index(id).is_none() || self.index(other).is_none() {
            return;
        }
        let colour = self.grouped(id);
        if let Some(i) = self.index(other) {
            let out = self.tabs[i].group == colour;
            self.group(i, if out { "" } else { colour });
        }
    }

    /// Opens a new tab in this one's group.
    pub(super) fn group_new(&mut self, id: usize) -> wry::Result<()> {
        let Some(private) = self.index(id).map(|i| self.tabs[i].private) else {
            return Ok(());
        };
        if self.tabs.len() >= TABS {
            return Ok(());
        }
        let colour = self.grouped(id);
        self.new_tab("", private)?;
        self.group(self.current(), colour);
        Ok(())
    }

    pub(super) fn name_group(&mut self, i: usize, name: &str) {
        let colour = self.tabs[i].group;
        if !colour.is_empty() {
            let name: String = name.trim().chars().take(16).collect();
            self.group_names.insert(colour.into(), name);
        }
    }

    /// Runs one of our own scripts in the page shown.
    pub(super) fn run_in_page(&self, script: &str) -> wry::Result<()> {
        let tab = &self.tabs[self.current()];
        match &tab.view {
            Some(view) if !tab.url.is_empty() => view.evaluate_script(script),
            _ => Ok(()),
        }
    }
}
