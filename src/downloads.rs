//! The list of downloads of this run. It is kept in memory only, never written to disk, and
//! nothing here ever opens a file by itself. `H` is the engine's handle to one download.

#[cfg(windows)]
use std::path::PathBuf;

use serde_json::{Value, json};

/// Finished entries kept at most.
const MOST: usize = 100;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum State {
    Running,
    Paused,
    /// Broke off; `resume` if the engine says it can go on.
    Failed {
        resume: bool,
    },
    Done,
    Cancelled,
}

impl State {
    fn busy(self) -> bool {
        matches!(self, Self::Running | Self::Paused)
    }

    fn over(self) -> bool {
        matches!(self, Self::Done | Self::Cancelled)
    }
}

/// How one download stands, as the engine tells it.
pub struct Progress {
    pub path: String,
    pub received: u64,
    /// 0 when the server did not say.
    pub total: u64,
    pub state: State,
}

pub struct Item<H> {
    pub id: usize,
    tab: usize,
    private: bool,
    /// Its private tab is gone: dropped from the list as soon as it no longer runs.
    forgotten: bool,
    /// Finished since the list was last looked at.
    unseen: bool,
    pub path: String,
    received: u64,
    total: u64,
    pub state: State,
    pub handle: H,
}

pub struct List<H> {
    items: Vec<Item<H>>,
    next: usize,
}

impl<H> Default for List<H> {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            next: 1,
        }
    }
}

/// The file's name as shown. Characters that reorder text could make "exe" read as something
/// else, so they are left out.
fn shown_name(path: &str) -> String {
    let name = path.rsplit(['/', '\\']).next().unwrap_or_default();
    name.chars()
        .filter(|&c| {
            !c.is_control()
                && !matches!(c, '\u{200e}' | '\u{200f}' | '\u{061c}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
        })
        .collect()
}

impl<H> List<H> {
    pub fn add(&mut self, tab: usize, private: bool, progress: Progress, handle: H) {
        let id = self.next;
        self.next += 1;
        self.items.push(Item {
            id,
            tab,
            private,
            forgotten: false,
            unseen: progress.state == State::Done,
            path: progress.path,
            received: progress.received,
            total: progress.total,
            state: progress.state,
            handle,
        });
        let over = self.items.iter().filter(|i| i.state.over()).count();
        let mut extra = over.saturating_sub(MOST);
        self.items.retain(|i| {
            let drop = extra > 0 && i.state.over();
            extra -= usize::from(drop);
            !drop
        });
    }

    /// Asks the engine about every download that may still change.
    pub fn refresh(&mut self, read: impl Fn(&H) -> Progress) {
        for item in self.items.iter_mut().filter(|i| !i.state.over()) {
            let now = read(&item.handle);
            if !now.path.is_empty() {
                item.path = now.path;
            }
            item.received = now.received;
            item.total = now.total;
            item.unseen |= item.state != State::Done && now.state == State::Done;
            item.state = now.state;
        }
        self.items.retain(|i| !i.forgotten || i.state.busy());
    }

    /// What a private tab downloaded is not remembered once the tab is closed. A download
    /// still running stays listed until it ends, so that it can be stopped.
    pub fn tab_closed(&mut self, tab: usize) {
        for item in &mut self.items {
            item.forgotten |= item.private && item.tab == tab;
        }
        self.items.retain(|i| !i.forgotten || i.state.busy());
    }

    /// Whether the tab's page view is still needed for a download.
    pub fn busy(&self, tab: usize) -> bool {
        self.items.iter().any(|i| i.tab == tab && i.state.busy())
    }

    pub fn any_busy(&self) -> bool {
        self.items.iter().any(|i| i.state.busy())
    }

    pub fn get(&self, id: usize) -> Option<&Item<H>> {
        self.items.iter().find(|i| i.id == id)
    }

    /// Empties the list of everything that is not running or paused; the files stay.
    pub fn clear(&mut self) {
        self.items.retain(|i| i.state.busy());
    }

    /// The person has looked at the list.
    pub fn seen(&mut self) {
        for item in &mut self.items {
            item.unseen = false;
        }
    }

    /// What the button in the bar shows: how many are under way, how far they are together
    /// in percent (nothing when a size is not known), and whether one finished unseen.
    pub fn summary(&self) -> Value {
        let busy = || self.items.iter().filter(|i| i.state.busy());
        let (mut received, mut total) = (0u64, 0u64);
        for item in busy() {
            received = received.saturating_add(item.received.min(item.total));
            total = total.saturating_add(item.total);
        }
        let known = busy().all(|i| i.total > 0);
        let part = (known && total > 0).then(|| (received as f64 / total as f64 * 100.0) as u8);
        json!({
            "busy": busy().count(),
            "part": part,
            "done": self.items.iter().any(|i| i.unseen),
        })
    }

    /// Newest first, as the browser's page takes it.
    pub fn json(&self) -> Vec<Value> {
        self.items
            .iter()
            .rev()
            .map(|i| {
                let (state, resume) = match i.state {
                    State::Running => ("running", false),
                    State::Paused => ("paused", true),
                    State::Failed { resume } => ("failed", resume),
                    State::Done => ("done", false),
                    State::Cancelled => ("cancelled", false),
                };
                json!({
                    "id": i.id,
                    "name": shown_name(&i.path),
                    "received": i.received,
                    "total": i.total,
                    "state": state,
                    "resume": resume,
                })
            })
            .collect()
    }
}

/// A downloaded program opened from here would start without the system's own warning, so
/// only the folder is shown.
#[cfg(not(windows))]
pub fn open(path: &str) {
    show_in_folder(path);
}

#[cfg(not(windows))]
pub fn show_in_folder(path: &str) {
    let folder = std::path::Path::new(path)
        .parent()
        .map(std::path::Path::to_path_buf)
        .unwrap_or_default();
    let opener = if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    if let Err(e) = std::process::Command::new(opener).arg(folder).spawn() {
        eprintln!("featherfall: {e}");
    }
}

#[cfg(target_os = "linux")]
pub use crate::win::linux::downloads as webview;

/// The engine on macOS says only that a download began and how it ended.
#[cfg(not(any(windows, target_os = "linux")))]
pub mod webview {
    use std::cell::RefCell;
    use std::path::Path;
    use std::rc::Rc;

    use super::{Progress, State};

    pub type Handle = Rc<RefCell<(String, Option<bool>)>>;

    pub fn begun(path: &Path) -> Handle {
        Rc::new(RefCell::new((path.to_string_lossy().into_owned(), None)))
    }

    pub fn ended(download: &Handle, done: bool) {
        download.borrow_mut().1 = Some(done);
    }

    pub fn progress(download: &Handle) -> Progress {
        let (path, ended) = download.borrow().clone();
        let size = std::fs::metadata(&path).map_or(0, |m| m.len());
        Progress {
            path,
            received: size,
            total: if ended == Some(true) { size } else { 0 },
            state: match ended {
                None => State::Running,
                Some(true) => State::Done,
                Some(false) => State::Failed { resume: false },
            },
        }
    }

    /// Nothing can be paused or stopped here.
    pub fn act(_: &Handle, _: &str) {}
}

/// Opens a finished file as Explorer would, so Windows' own warnings still appear.
#[cfg(windows)]
pub fn open(path: &str) {
    explorer(path, "");
}

/// Shows the file, selected, in its folder.
#[cfg(windows)]
pub fn show_in_folder(path: &str) {
    explorer(path, "/select,");
}

#[cfg(windows)]
fn explorer(path: &str, before: &str) {
    use std::os::windows::process::CommandExt;
    let path = PathBuf::from(path);
    // A file that is gone would make Explorer open some other folder.
    if path.is_absolute() && path.is_file() {
        // Quoted, as Explorer reads commas itself; a Windows path holds no quote.
        let _ = std::process::Command::new("explorer")
            .raw_arg(format!("{before}\"{}\"", path.display()))
            .spawn();
    }
}

/// What needs WebView2. Its own download window is left on: it carries the warnings about
/// dangerous files, with the choice to keep or delete them.
#[cfg(windows)]
pub mod webview {
    use webview2_com::Microsoft::Web::WebView2::Win32::*;
    use webview2_com::{DownloadStartingEventHandler, take_pwstr};
    use windows_core::{Interface, PWSTR};

    use super::{Progress, State};

    pub type Handle = ICoreWebView2DownloadOperation;

    /// Calls `started` for every download the view begins.
    pub fn watch(
        web: &ICoreWebView2,
        started: impl Fn(Handle) + 'static,
    ) -> windows_core::Result<()> {
        // Older WebView2 versions keep their downloads to their own window.
        let Ok(web) = web.cast::<ICoreWebView2_4>() else {
            return Ok(());
        };
        let mut token = 0;
        unsafe {
            web.add_DownloadStarting(
                &DownloadStartingEventHandler::create(Box::new(move |_, args| {
                    if let Some(args) = args {
                        started(args.DownloadOperation()?);
                    }
                    Ok(())
                })),
                &mut token,
            )
        }
    }

    pub fn progress(download: &Handle) -> Progress {
        let mut path = PWSTR::null();
        let (mut received, mut total) = (0, 0);
        let mut state = COREWEBVIEW2_DOWNLOAD_STATE_IN_PROGRESS;
        let mut reason = COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_NONE;
        let mut can = Default::default();
        // What cannot be read keeps the value above.
        let path = unsafe {
            let _ = download.BytesReceived(&mut received);
            let _ = download.TotalBytesToReceive(&mut total);
            // A download whose engine has died answers nothing: it failed, or it would
            // count as running for ever and keep its tab awake.
            if download.State(&mut state).is_err() {
                state = COREWEBVIEW2_DOWNLOAD_STATE_INTERRUPTED;
            }
            let _ = download.InterruptReason(&mut reason);
            let _ = download.CanResume(&mut can);
            match download.ResultFilePath(&mut path) {
                Ok(()) => take_pwstr(path),
                Err(_) => String::new(),
            }
        };
        let state = if state == COREWEBVIEW2_DOWNLOAD_STATE_COMPLETED {
            State::Done
        } else if state != COREWEBVIEW2_DOWNLOAD_STATE_INTERRUPTED {
            State::Running
        } else if reason == COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_USER_PAUSED {
            State::Paused
        } else if reason == COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_USER_CANCELED {
            State::Cancelled
        } else {
            State::Failed {
                resume: can.as_bool(),
            }
        };
        Progress {
            path,
            received: received.max(0) as u64,
            total: total.max(0) as u64,
            state,
        }
    }

    pub fn act(download: &Handle, action: &str) {
        // A download that has ended since the click has nothing left to do.
        let _ = unsafe {
            match action {
                "pause" => download.Pause(),
                "resume" => download.Resume(),
                "cancel" => download.Cancel(),
                _ => Ok(()),
            }
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(path: &str, state: State) -> Progress {
        Progress {
            path: path.into(),
            received: 1,
            total: 2,
            state,
        }
    }

    #[test]
    fn progress_is_followed_until_the_end() {
        let mut list = List::default();
        list.add(1, false, at(r"C:\d\a.zip", State::Running), ());
        assert!(list.busy(1));
        list.refresh(|()| at("", State::Paused));
        assert!(list.busy(1));
        assert_eq!(list.json()[0]["name"], "a.zip");
        assert_eq!(list.json()[0]["state"], "paused");
        list.refresh(|()| at("", State::Done));
        assert!(!list.busy(1));
        // Over is over: it is not asked again.
        list.refresh(|()| at("", State::Running));
        assert_eq!(list.json()[0]["state"], "done");
    }

    #[test]
    fn any_download_still_going_is_known() {
        let mut list = List::default();
        assert!(!list.any_busy());
        list.add(1, false, at("a", State::Done), ());
        assert!(!list.any_busy());
        list.add(2, false, at("b", State::Paused), ());
        assert!(list.any_busy());
    }

    #[test]
    fn a_private_tab_leaves_nothing_behind() {
        let mut list = List::default();
        list.add(1, true, at("done", State::Done), ());
        list.add(1, true, at("running", State::Running), ());
        list.add(2, false, at("kept", State::Done), ());
        list.tab_closed(1);
        list.tab_closed(2);
        let names = |l: &List<()>| {
            l.json()
                .iter()
                .map(|v| v["name"].clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(names(&list), ["kept", "running"]);
        list.refresh(|()| at("", State::Done));
        assert_eq!(names(&list), ["kept"]);
    }

    #[test]
    fn clearing_keeps_what_still_runs() {
        let mut list = List::default();
        list.add(1, false, at("a", State::Failed { resume: true }), ());
        list.add(1, false, at("b", State::Paused), ());
        list.add(1, false, at("c", State::Cancelled), ());
        list.clear();
        assert_eq!(list.json().len(), 1);
        assert!(list.get(2).is_some());
    }

    #[test]
    fn old_finished_entries_go_first_and_names_cannot_hide_their_end() {
        let mut list = List::default();
        list.add(1, false, at("running", State::Running), ());
        for _ in 0..MOST + 5 {
            list.add(1, false, at("x", State::Done), ());
        }
        assert_eq!(list.json().len(), MOST + 1);
        assert!(list.get(1).is_some() && list.get(2).is_none());
        assert_eq!(shown_name("C:\\d\\a\u{202e}fdp.exe"), "afdp.exe");
    }

    #[test]
    fn odd_names_and_numbers() {
        for path in ["", "/", "C:\\", "a\\..\\", "é/𝔘.zip"] {
            assert!(!shown_name(path).contains(['/', '\\']), "{path}");
        }
        assert_eq!(shown_name("x/a\u{202e}txt.exe\r\n\0"), "atxt.exe");
    }

    #[test]
    fn the_button_shows_progress_and_what_finished() {
        let at = |received, total, state| Progress {
            path: "a.zip".into(),
            received,
            total,
            state,
        };
        let mut list: List<()> = List::default();
        assert_eq!(
            list.summary(),
            json!({"busy": 0, "part": null, "done": false})
        );
        list.add(1, false, at(10, 100, State::Running), ());
        list.add(1, false, at(50, 100, State::Paused), ());
        assert_eq!(
            list.summary(),
            json!({"busy": 2, "part": 30, "done": false})
        );
        list.add(1, false, at(5, 0, State::Running), ());
        assert_eq!(list.summary()["part"], Value::Null);
        list.refresh(|()| at(100, 100, State::Done));
        assert_eq!(
            list.summary(),
            json!({"busy": 0, "part": null, "done": true})
        );
        list.seen();
        list.refresh(|()| at(100, 100, State::Done));
        assert_eq!(list.summary()["done"], false);
    }
}
