//! Giving memory back while the window is minimized.

use super::*;

impl App {
    /// The window was moved. The engine is told, or lists that drop down on a page open
    /// where the window was before.
    pub(super) fn moved(&self) {
        let pages = self.tabs.iter().filter_map(|t| t.view.as_ref());
        for view in std::iter::once(&self.ui).chain(pages) {
            win::moved(view);
        }
    }

    /// The window changed size: it may have been minimized or brought back.
    pub(super) fn resized(&mut self) -> wry::Result<()> {
        let small = self.window.is_minimized();
        if small == self.minimized.is_some() {
            return self.layout();
        }
        if small {
            self.minimized = Some(Instant::now());
            // Nobody sees any of it.
            let pages = self.tabs.iter().filter_map(|t| t.view.as_ref());
            for view in std::iter::once(&self.ui).chain(pages) {
                let _ = view.set_visible(false);
                // What plays sound is left as it is, so that it does not stutter.
                if !win::playing(view) {
                    let _ = view.set_memory_usage_level(MemoryUsageLevel::Low);
                }
            }
            return Ok(());
        }
        self.minimized = None;
        win::wake(&self.ui);
        let _ = self.ui.set_memory_usage_level(MemoryUsageLevel::Normal);
        self.ui.set_visible(true)?;
        for tab in &self.tabs {
            if (tab.id == self.current || Some(tab.id) == self.split)
                && let Some(view) = &tab.view
            {
                win::wake(view);
            }
        }
        // Shows the pages in front again.
        self.layout()?;
        self.show()?;
        self.focus_again()
    }

    /// Minimized for as long as an unseen tab takes to sleep: what was in front sleeps too.
    /// Called every second, as what still plays sound is left until it stops.
    pub(super) fn rest(&self) {
        let after = self.saved.settings.sleep_after;
        if after == 0
            || self
                .minimized
                .is_none_or(|since| since.elapsed() < Duration::from_secs(after))
        {
            return;
        }
        let front = self.tabs.iter().filter(|t| {
            (t.id == self.current || Some(t.id) == self.split) && !self.downloads.busy(t.id)
        });
        for view in std::iter::once(&self.ui).chain(front.filter_map(|t| t.view.as_ref())) {
            if !win::suspended(view) {
                win::sleep(view);
            }
        }
    }
}
