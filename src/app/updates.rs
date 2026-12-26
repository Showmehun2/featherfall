//! Looking for a newer version, fetching it, and handing over to its setup.

use super::*;
use crate::update;

/// How often a browser that stays open looks again.
const EVERY: Duration = Duration::from_secs(6 * 3600);

/// Where to look. The program built for the tests looks only at a server they give it.
fn source() -> Option<(String, String)> {
    if cfg!(feature = "test-hooks") {
        let server = std::env::var("FEATHERFALL_TEST_RELEASE").ok()?;
        return Some((
            format!("{server}/latest.json"),
            format!("{server}/download"),
        ));
    }
    // The releases hold a Windows setup only.
    cfg!(windows).then(|| (update::LATEST.into(), update::FILES.into()))
}

impl App {
    /// Called every second: looks for a newer version now and then.
    pub(super) fn look_for_update(&mut self) {
        if !self.saved.settings.update_check || Instant::now() < self.next_look {
            return;
        }
        self.next_look = Instant::now() + EVERY;
        let Some((latest, files)) = source() else {
            return;
        };
        let (news, through) = (self.proxy.clone(), proxy_of(&self.saved));
        std::thread::spawn(move || {
            if let Some(release) = update::check(through.as_deref(), &latest, &files) {
                let _ = news.send_event(Told::Update(release));
            }
        });
    }

    /// The person asked for the newer version.
    pub(super) fn get_update(&mut self) -> wry::Result<()> {
        let Some(release) = &self.release else {
            return Ok(());
        };
        // A release with no file that can be checked is only shown.
        let Some(setup) = release.setup.clone() else {
            return self.show_release();
        };
        if self.getting == "getting" {
            return Ok(());
        }
        // Closing for the setup would end them.
        if self.downloads.any_busy() {
            self.getting = "wait";
            return Ok(());
        }
        self.getting = "getting";
        let (news, through) = (self.proxy.clone(), proxy_of(&self.saved));
        let folder = self.folder.join("update");
        std::thread::spawn(move || {
            let file = update::download(&setup, through.as_deref(), &folder);
            if let Err(e) = &file {
                eprintln!("featherfall: update: {e}");
            }
            let _ = news.send_event(Told::Got(file.ok()));
        });
        Ok(())
    }

    /// The fetching ended. True if the browser is to close so that the setup can run.
    pub(super) fn got_update(&mut self, file: Option<PathBuf>) -> bool {
        match file {
            Some(file) if !self.downloads.any_busy() => {
                self.installer = Some(file);
                return true;
            }
            Some(_) => self.getting = "wait",
            None => self.getting = "failed",
        }
        false
    }

    pub(super) fn show_release(&mut self) -> wry::Result<()> {
        self.close_menu()?;
        self.new_tab(update::RELEASES, false)
    }
}

/// Runs the setup that replaces this program and starts the new one. The last thing done
/// before ending.
pub(super) fn run_setup(file: &Path, language: &str) {
    // /SILENT shows only how far it is.
    let started = std::process::Command::new(file)
        .args(["/SILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/RELAUNCH=1"])
        .spawn();
    if let Err(e) = started {
        let said = lang::tr(language, "The update could not be started: {error}");
        win::tell(&said.replace("{error}", &e.to_string()));
    }
}
