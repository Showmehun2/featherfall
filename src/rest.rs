//! Giving memory back: when a sleeping tab may be closed, and what a page is asked first.

use std::time::Duration;

/// With this share of the computer's memory in use, sleeping tabs are closed at once.
const FULL: u32 = 90;

/// Whether a sleeping tab is closed now, to load again when picked. `after` is the chosen
/// wait in seconds (0 is never) and `load` how full the computer's memory is, in percent.
pub fn close_now(idle: Duration, after: u64, load: u32) -> bool {
    after > 0 && (idle >= Duration::from_secs(after) || load >= FULL)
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
    fn both_scripts_get_the_same_name() {
        for script in [keeper("ff123"), ask("ff123")] {
            assert!(script.contains("'ff123'") && !script.contains("__EVENT__"));
        }
    }
}
