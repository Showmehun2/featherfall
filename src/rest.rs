//! Giving memory back: when a sleeping tab may be closed, and what a page is asked first.

use std::time::Duration;

/// With this share of the computer's memory in use, sleeping tabs are closed at once.
const FULL: u32 = 90;

/// Whether a sleeping tab is closed now, to load again when picked. `after` is the chosen
/// wait in seconds (0 is never) and `load` how full the computer's memory is, in percent.
pub fn close_now(idle: Duration, after: u64, load: u32) -> bool {
    after > 0 && (idle >= Duration::from_secs(after) || load >= FULL)
}

/// How long a tab is out of sight before its memory is handed back. It keeps running.
pub const TRIM: Duration = Duration::from_secs(5);

/// Whether an unseen tab is told to use little memory now. `busy` is playing or downloading.
pub fn trim_now(idle: Duration, already: bool, busy: bool) -> bool {
    !already && !busy && idle >= TRIM
}

/// The script every page starts with, answering to the event `name`.
pub fn keeper(name: &str) -> String {
    include_str!("keeper.js").replace("__EVENT__", name)
}

/// The script that asks it whether closing the tab would lose something.
pub fn ask(name: &str) -> String {
    include_str!("ask.js").replace("__EVENT__", name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tab_is_closed_when_left_long_enough_or_memory_runs_out() {
        let idle = Duration::from_secs(100);
        assert!(!close_now(idle, 300, 50));
        assert!(close_now(idle, 100, 50));
        assert!(close_now(idle, 300, 90));
        // Never is never.
        assert!(!close_now(idle, 0, 99));
    }

    #[test]
    fn an_unseen_tab_hands_memory_back_after_a_few_seconds() {
        let secs = Duration::from_secs;
        assert!(!trim_now(secs(4), false, false));
        assert!(trim_now(secs(5), false, false));
        // Once is enough, and a tab that is playing or downloading is left alone.
        assert!(!trim_now(secs(60), true, false));
        assert!(!trim_now(secs(60), false, true));
    }

    #[test]
    fn both_scripts_get_the_same_name() {
        for script in [keeper("ff123"), ask("ff123")] {
            assert!(script.contains("'ff123'") && !script.contains("__EVENT__"));
        }
    }
}
