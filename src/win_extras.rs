//! WebView2's part of zoom, sound and keys, and the clipboard for passwords.

use std::path::Path;
use std::time::Duration;

use tao::event_loop::EventLoopProxy;
use webview2_com::Microsoft::Web::WebView2::Win32::*;
use webview2_com::{
    CallDevToolsProtocolMethodCompletedHandler, CapturePreviewCompletedHandler,
    FindStartCompletedHandler, IsDocumentPlayingAudioChangedEventHandler,
    ServerCertificateErrorDetectedEventHandler, ZoomFactorChangedEventHandler, take_pwstr,
};
use windows::Win32::Foundation::{GlobalFree, HANDLE, HWND};
use windows::Win32::System::Com::{IStream, STGM_CREATE, STGM_SHARE_DENY_WRITE, STGM_WRITE};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardOwner, OpenClipboard, RegisterClipboardFormatW,
    SetClipboardData,
};
use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
use windows::Win32::System::Ole::CF_UNICODETEXT;
use windows::Win32::UI::Shell::SHCreateStreamOnFileEx;
use windows_core::{HSTRING, Interface, PWSTR, w};
use wry::{WebView, WebViewExtWindows};
use zeroize::Zeroizing;

use crate::app::Told;

/// Tells the window when a page view is zoomed (with the mouse wheel, say), makes sound or
/// meets a wrong certificate.
pub fn watch(view: &WebView, id: usize, proxy: EventLoopProxy<Told>) -> windows_core::Result<()> {
    let mut token = 0;
    unsafe {
        let zoomed = proxy.clone();
        view.controller().add_ZoomFactorChanged(
            &ZoomFactorChangedEventHandler::create(Box::new(move |sender, _| {
                if let Some(sender) = sender {
                    let mut factor = 1.0;
                    sender.ZoomFactor(&mut factor)?;
                    let _ = zoomed.send_event(Told::Zoomed(id, factor));
                }
                Ok(())
            })),
            &mut token,
        )?;
        // The password manager stays out of a site whose certificate is wrong. The warning
        // and what can be done there stay as they are.
        if let Ok(web) = view.webview().cast::<ICoreWebView2_14>() {
            let wrong = proxy.clone();
            web.add_ServerCertificateErrorDetected(
                &ServerCertificateErrorDetectedEventHandler::create(Box::new(move |_, args| {
                    if let Some(args) = args {
                        let mut address = PWSTR::null();
                        args.RequestUri(&mut address)?;
                        let _ = wrong.send_event(Told::BadCertificate(take_pwstr(address)));
                    }
                    Ok(())
                })),
                &mut token,
            )?;
        }
        // Older WebView2 versions say nothing of sound: the tab then shows no speaker.
        if let Ok(web) = view.webview().cast::<ICoreWebView2_8>() {
            web.add_IsDocumentPlayingAudioChanged(
                &IsDocumentPlayingAudioChangedEventHandler::create(Box::new(move |sender, _| {
                    if let Some(web) = sender.and_then(|s| s.cast::<ICoreWebView2_8>().ok()) {
                        let mut playing = Default::default();
                        web.IsDocumentPlayingAudio(&mut playing)?;
                        let _ = proxy.send_event(Told::Sound(id, playing.as_bool()));
                    }
                    Ok(())
                })),
                &mut token,
            )?;
        }
    }
    Ok(())
}

pub fn zoom(view: &WebView) -> f64 {
    let mut factor = 1.0;
    // On failure the page counts as not zoomed.
    let _ = unsafe { view.controller().ZoomFactor(&mut factor) };
    factor
}

pub fn set_zoom(view: &WebView, factor: f64) {
    // A view that cannot zoom stays as it is.
    let _ = unsafe { view.controller().SetZoomFactor(factor) };
}

pub fn mute(view: &WebView, muted: bool) {
    if let Ok(web) = view.webview().cast::<ICoreWebView2_8>() {
        let _ = unsafe { web.SetIsMuted(muted) };
    }
}

/// Opens WebView2's find bar on a page, for when Ctrl+F was pressed outside it.
pub fn find(view: &WebView) {
    let started = view
        .webview()
        .cast::<ICoreWebView2_28>()
        .and_then(|web| unsafe {
            let options = view
                .environment()
                .cast::<ICoreWebView2Environment15>()?
                .CreateFindOptions()?;
            web.Find()?.Start(
                &options,
                &FindStartCompletedHandler::create(Box::new(|_| Ok(()))),
            )
        });
    if let Err(e) = started {
        // An older WebView2 cannot do this: Ctrl+F then works with the page in focus.
        eprintln!("featherfall: {e}");
    }
}

/// Puts the page's video into a small window of its own, or takes it back. The browser
/// only allows that as an answer to the person, which the script is told it is.
pub fn picture_in_picture(view: &WebView) {
    // The largest video that is playing, else the largest. Videos in frames are not reached.
    const SCRIPT: &str = "(()=>{if(document.pictureInPictureElement)return document.exitPictureInPicture();const size=v=>(v.paused?0:1e9)+v.clientWidth*v.clientHeight;const v=[...document.querySelectorAll('video')].filter(v=>v.readyState).sort((a,b)=>size(b)-size(a))[0];if(v){v.disablePictureInPicture=false;return v.requestPictureInPicture()}})()";
    let params = serde_json::json!({ "expression": SCRIPT, "userGesture": true }).to_string();
    let asked = unsafe {
        view.webview().CallDevToolsProtocolMethod(
            w!("Runtime.evaluate"),
            &HSTRING::from(params),
            &CallDevToolsProtocolMethodCompletedHandler::create(Box::new(|_, _| Ok(()))),
        )
    };
    if let Err(e) = asked {
        eprintln!("featherfall: {e}");
    }
}

/// Saves what is seen of a page as a PNG file; `done` runs once it is written.
pub fn screenshot(
    view: &WebView,
    path: &Path,
    done: impl FnOnce() + 'static,
) -> windows_core::Result<()> {
    let mode = (STGM_CREATE | STGM_WRITE | STGM_SHARE_DENY_WRITE).0;
    // 0x80 is an ordinary file.
    let stream: IStream =
        unsafe { SHCreateStreamOnFileEx(&HSTRING::from(path), mode, 0x80, true, None)? };
    let held = stream.clone();
    unsafe {
        view.webview().CapturePreview(
            COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_PNG,
            &stream,
            &CapturePreviewCompletedHandler::create(Box::new(move |result| {
                // The file closes with its last holder.
                drop(held);
                if result.is_ok() {
                    done();
                }
                Ok(())
            })),
        )
    }
}

/// Turns off the engine's own keys on the browser's page: F5 there would reload the browser.
pub fn no_engine_keys(view: &WebView) {
    unsafe {
        if let Ok(settings) = view
            .webview()
            .Settings()
            .and_then(|s| s.cast::<ICoreWebView2Settings3>())
        {
            let _ = settings.SetAreBrowserAcceleratorKeysEnabled(false);
        }
    }
}

/// Who the clipboard is taken for.
pub type Owner = HWND;

pub fn owner(window: &tao::window::Window) -> Owner {
    use tao::platform::windows::WindowExtWindows;
    HWND(window.hwnd() as *mut std::ffi::c_void)
}

/// Opens the clipboard for `window`. Another program may hold it for a moment.
fn open_clipboard(window: HWND) -> windows_core::Result<()> {
    let mut tries = 1;
    loop {
        match unsafe { OpenClipboard(Some(window)) } {
            Err(_) if tries < 10 => {
                tries += 1;
                std::thread::sleep(Duration::from_millis(10));
            }
            done => return done,
        }
    }
}

/// Hands the open clipboard a copy of `bytes` in this format.
fn put(format: u32, bytes: &[u8]) -> windows_core::Result<()> {
    unsafe {
        let memory = GlobalAlloc(GMEM_MOVEABLE, bytes.len())?;
        let to = GlobalLock(memory);
        let placed = if to.is_null() {
            Err(windows_core::Error::from_thread())
        } else {
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), to.cast(), bytes.len());
            // That nothing is locked any more comes back as an error, and is as wanted.
            let _ = GlobalUnlock(memory);
            SetClipboardData(format, Some(HANDLE(memory.0))).map(drop)
        };
        // Once taken it is the clipboard's memory; until then it is ours.
        if placed.is_err() {
            let _ = GlobalFree(Some(memory));
        }
        placed
    }
}

/// Puts a password (or a name) on the clipboard, marked for Windows to keep it out of the
/// clipboard's history and off the cloud. `window` owns the clipboard from here on.
pub fn copy_secret(window: HWND, text: &str) -> windows_core::Result<()> {
    // UTF-16 ending in a zero, with room made at once so that growing leaves no copies.
    let mut wide = Zeroizing::new(Vec::with_capacity(2 * text.len() + 2));
    wide.extend(text.encode_utf16().chain([0]).flat_map(u16::to_le_bytes));
    open_clipboard(window)?;
    let done = unsafe { EmptyClipboard() }.and_then(|()| {
        // The marks go first: where one cannot be set, the text does not go there at all.
        for mark in [
            w!("ExcludeClipboardContentFromMonitorProcessing"),
            w!("CanIncludeInClipboardHistory"),
            w!("CanUploadToCloudClipboard"),
        ] {
            put(
                unsafe { RegisterClipboardFormatW(mark) },
                &0u32.to_le_bytes(),
            )?;
        }
        put(u32::from(CF_UNICODETEXT.0), &wide)
    });
    let _ = unsafe { CloseClipboard() };
    done
}

/// Empties the clipboard, unless something else was put there since [`copy_secret`]. False
/// if the clipboard could not be had, so that it is tried again.
pub fn forget_secret(window: HWND) -> bool {
    if open_clipboard(window).is_err() {
        return false;
    }
    // Whoever last emptied it owns it: what was copied since is not ours to take.
    let done =
        unsafe { GetClipboardOwner() }.ok() != Some(window) || unsafe { EmptyClipboard() }.is_ok();
    let _ = unsafe { CloseClipboard() };
    done
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::channel;

    use windows::Win32::Foundation::HGLOBAL;
    use windows::Win32::System::DataExchange::GetClipboardData;
    use windows::Win32::System::Memory::GlobalSize;
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, HWND_MESSAGE, WINDOW_EX_STYLE, WINDOW_STYLE,
    };

    use super::*;

    /// A window of the test's own that can own the clipboard.
    fn window() -> HWND {
        let (style, look) = (WINDOW_EX_STYLE(0), WINDOW_STYLE(0));
        let parent = Some(HWND_MESSAGE);
        unsafe {
            CreateWindowExW(
                style,
                w!("STATIC"),
                w!(""),
                look,
                0,
                0,
                0,
                0,
                parent,
                None,
                None,
                None,
            )
        }
        .unwrap()
    }

    /// What is on the clipboard in this format.
    fn held(window: HWND, format: u32) -> Option<Vec<u8>> {
        open_clipboard(window).unwrap();
        let out = unsafe { GetClipboardData(format) }.ok().map(|data| unsafe {
            let memory = HGLOBAL(data.0);
            let from = GlobalLock(memory).cast::<u8>();
            let bytes = std::slice::from_raw_parts(from, GlobalSize(memory)).to_vec();
            let _ = GlobalUnlock(memory);
            bytes
        });
        unsafe { CloseClipboard() }.unwrap();
        out
    }

    fn text(window: HWND) -> Option<String> {
        held(window, u32::from(CF_UNICODETEXT.0)).map(|bytes| {
            let units = bytes
                .as_chunks::<2>()
                .0
                .iter()
                .map(|&c| u16::from_le_bytes(c));
            String::from_utf16_lossy(&units.take_while(|&u| u != 0).collect::<Vec<_>>())
        })
    }

    // It takes over the clipboard, so it is run only when asked for, on Windows or in wine:
    // cargo test --target x86_64-pc-windows-gnu -- --ignored clipboard
    #[test]
    #[ignore = "takes over the clipboard"]
    fn a_secret_on_the_clipboard_is_marked_and_taken_off_only_while_it_is_still_ours() {
        let (ours, other) = (window(), window());
        let secret = "s3cret \u{2713} \u{1d11e}";
        copy_secret(ours, secret).unwrap();
        assert_eq!(text(other).as_deref(), Some(secret));
        // Marked to stay out of the clipboard's history and off the cloud.
        for name in [
            w!("ExcludeClipboardContentFromMonitorProcessing"),
            w!("CanIncludeInClipboardHistory"),
            w!("CanUploadToCloudClipboard"),
        ] {
            let format = unsafe { RegisterClipboardFormatW(name) };
            let mark = held(other, format).expect("the mark");
            assert_eq!(mark[..4], [0; 4]);
        }
        // Not another window's to take off.
        assert!(forget_secret(other));
        assert_eq!(text(other).as_deref(), Some(secret));
        assert!(forget_secret(ours));
        assert_eq!(text(other), None);
        // Something else was copied since: that stays.
        copy_secret(ours, secret).unwrap();
        copy_secret(other, "theirs").unwrap();
        assert!(forget_secret(ours));
        assert_eq!(text(ours).as_deref(), Some("theirs"));
        // While another program holds the clipboard it says so, to be asked again.
        copy_secret(ours, secret).unwrap();
        let (opened, is_open) = channel();
        let (close, closing) = channel::<()>();
        let holder = std::thread::spawn(move || {
            open_clipboard(window()).unwrap();
            opened.send(()).unwrap();
            let _ = closing.recv();
            unsafe { CloseClipboard() }.unwrap();
        });
        is_open.recv().unwrap();
        assert!(!forget_secret(ours));
        close.send(()).unwrap();
        holder.join().unwrap();
        assert!(forget_secret(ours));
        assert_eq!(text(ours), None);
    }
}
