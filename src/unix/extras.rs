//! What `win_extras.rs` does on Windows, as far as it can be done here.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::Path;

use tao::event_loop::EventLoopProxy;
use tao::window::Window;
use wry::WebView;
use zeroize::Zeroizing;

use crate::app::Told;

thread_local! {
    /// The engine does not say how far a view is zoomed, so it is kept here.
    static ZOOMS: RefCell<HashMap<String, f64>> = RefCell::default();
    /// What was last copied for the person, to take off the clipboard again.
    static COPIED: RefCell<Option<Zeroizing<String>>> = const { RefCell::new(None) };
}

pub fn watch(_: &WebView, _: usize, _: EventLoopProxy<Told>) -> wry::Result<()> {
    Ok(())
}

pub fn zoom(view: &WebView) -> f64 {
    ZOOMS.with(|z| z.borrow().get(view.id()).copied().unwrap_or(1.0))
}

pub fn set_zoom(view: &WebView, factor: f64) {
    if view.zoom(factor).is_ok() {
        ZOOMS.with(|z| z.borrow_mut().insert(view.id().into(), factor));
    }
}

pub fn mute(view: &WebView, muted: bool) {
    #[cfg(target_os = "linux")]
    {
        use webkit2gtk::WebViewExt;
        use wry::WebViewExtUnix;
        view.webview().set_is_muted(muted);
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = view.evaluate_script(&format!(
            "document.querySelectorAll('video,audio').forEach(v=>v.muted={muted})"
        ));
    }
}

/// A plain search of the page: there is no find bar of the engine's to open. The box holds
/// the last word, so that asking again goes on to the next place.
pub fn find(view: &WebView) {
    let _ = view.evaluate_script(
        "(()=>{const q=prompt('Find on this page',window.__ffq||'');if(q){window.__ffq=q;window.find(q,false,false,true)}})()",
    );
}

pub fn picture_in_picture(view: &WebView) {
    let _ = view.evaluate_script(
        "(()=>{const v=[...document.querySelectorAll('video')].find(v=>v.readyState);if(v)v.requestPictureInPicture?.()})()",
    );
}

/// A picture of what the page shows, written when the engine has it ready.
pub fn screenshot(view: &WebView, path: &Path, done: impl FnOnce() + 'static) -> wry::Result<()> {
    #[cfg(target_os = "linux")]
    crate::win::linux::screenshot(view, path.to_path_buf(), done);
    #[cfg(target_os = "macos")]
    mac_screenshot(view, path.to_path_buf(), done);
    Ok(())
}

#[cfg(target_os = "macos")]
fn mac_screenshot(view: &WebView, path: std::path::PathBuf, done: impl FnOnce() + 'static) {
    use block2::RcBlock;
    use objc2::AnyThread;
    use objc2_app_kit::{NSBitmapImageFileType, NSBitmapImageRep, NSImage};
    use objc2_foundation::{NSDictionary, NSError};
    use wry::WebViewExtMacOS;

    let done = std::cell::Cell::new(Some(done));
    let taken = RcBlock::new(move |image: *mut NSImage, _: *mut NSError| {
        // SAFETY: WebKit hands over the picture, or none, alive for the length of this call.
        let Some(image) = (unsafe { image.as_ref() }) else {
            eprintln!("featherfall: no picture of the page");
            return;
        };
        let png = image.TIFFRepresentation().and_then(|tiff| {
            let picture = NSBitmapImageRep::initWithData(NSBitmapImageRep::alloc(), &tiff)?;
            // SAFETY: an empty set of properties is allowed.
            unsafe {
                picture.representationUsingType_properties(
                    NSBitmapImageFileType::PNG,
                    &NSDictionary::new(),
                )
            }
        });
        match png.map(|png| std::fs::write(&path, png.to_vec())) {
            Some(Ok(())) => {
                if let Some(done) = done.take() {
                    done();
                }
            }
            Some(Err(e)) => eprintln!("featherfall: {e}"),
            None => eprintln!("featherfall: the picture could not be made"),
        }
    });
    // SAFETY: called on the window's thread; WebKit copies the block.
    unsafe {
        view.webview()
            .takeSnapshotWithConfiguration_completionHandler(None, &taken);
    }
}

pub fn no_engine_keys(_: &WebView) {}

/// Who the clipboard is taken for. Only Windows asks.
#[derive(Clone, Copy)]
pub struct Owner;

pub fn owner(_: &Window) -> Owner {
    Owner
}

#[cfg(target_os = "linux")]
fn clipboard() -> gtk::Clipboard {
    gtk::Clipboard::get(&gtk::gdk::SELECTION_CLIPBOARD)
}

#[cfg(target_os = "linux")]
fn write(text: &str) -> wry::Result<()> {
    clipboard().set_text(text);
    Ok(())
}

#[cfg(target_os = "linux")]
fn read() -> Option<String> {
    clipboard().wait_for_text().map(String::from)
}

#[cfg(target_os = "macos")]
fn write(text: &str) -> wry::Result<()> {
    use std::io::Write;
    let mut child = std::process::Command::new("pbcopy")
        .stdin(std::process::Stdio::piped())
        .spawn()?;
    if let Some(mut to) = child.stdin.take() {
        to.write_all(text.as_bytes())?;
    }
    child.wait()?;
    Ok(())
}

#[cfg(target_os = "macos")]
fn read() -> Option<String> {
    let out = std::process::Command::new("pbpaste").output().ok()?;
    String::from_utf8(out.stdout).ok()
}

pub fn copy_secret(_: Owner, text: &str) -> wry::Result<()> {
    write(text)?;
    COPIED.with(|c| *c.borrow_mut() = Some(Zeroizing::new(text.into())));
    Ok(())
}

/// Empties the clipboard, unless something else was put there since.
pub fn forget_secret(_: Owner) -> bool {
    let ours = COPIED.with(|c| c.borrow_mut().take());
    match ours {
        Some(ours) if read().as_deref() == Some(ours.as_str()) => write("").is_ok(),
        _ => true,
    }
}
