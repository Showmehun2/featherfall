//! WebView2's part of zoom, sound and keys.

use std::path::Path;

use tao::event_loop::EventLoopProxy;
use webview2_com::Microsoft::Web::WebView2::Win32::*;
use webview2_com::{
    CallDevToolsProtocolMethodCompletedHandler, CapturePreviewCompletedHandler,
    FindStartCompletedHandler, IsDocumentPlayingAudioChangedEventHandler,
    ZoomFactorChangedEventHandler,
};
use windows::Win32::System::Com::{IStream, STGM_CREATE, STGM_SHARE_DENY_WRITE, STGM_WRITE};
use windows::Win32::UI::Shell::SHCreateStreamOnFileEx;
use windows_core::{HSTRING, Interface, w};
use wry::{WebView, WebViewExtWindows};

use crate::app::Told;

/// Tells the window when a page view is zoomed (with the mouse wheel, say) or makes sound.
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
