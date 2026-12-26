//! The blocker's lists for WebKit on macOS.

use std::cell::RefCell;
use std::rc::Rc;

use block2::RcBlock;
use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_foundation::{NSError, NSString};
use objc2_web_kit::{WKContentRuleList, WKContentRuleListStore};
use tao::event_loop::EventLoopProxy;
use wry::{WebView, WebViewExtMacOS};

use super::Rules;
use crate::app::Told;

/// A list that WebKit compiled.
pub struct Filter(Retained<WKContentRuleList>);

pub fn filter(view: &WebView, filters: &[Filter]) {
    let manager = view.manager();
    // SAFETY: called on the window's thread, which is where WebKit wants to be called.
    unsafe {
        manager.removeAllContentRuleLists();
        for filter in filters {
            manager.addContentRuleList(&filter.0);
        }
    }
}

/// Compiles each list in WebKit's own form. The old ones are dropped at once;
/// `Told::Filtered` says when a new one is ready.
pub fn compile(
    lists: Vec<(&'static str, String)>,
    rules: &Rc<RefCell<Rules>>,
    proxy: &EventLoopProxy<Told>,
) {
    let asked = {
        let mut held = rules.borrow_mut();
        held.asked += 1;
        held.filters.clear();
        held.asked
    };
    let _ = proxy.send_event(Told::Filtered);
    let Some(main) = MainThreadMarker::new() else {
        return;
    };
    // SAFETY: on the main thread, as the marker shows.
    let Some(store) = (unsafe { WKContentRuleListStore::defaultStore(main) }) else {
        return;
    };
    for (name, list) in lists {
        let (rules, proxy) = (rules.clone(), proxy.clone());
        let done = RcBlock::new(move |made: *mut WKContentRuleList, error: *mut NSError| {
            // SAFETY: WebKit hands over one of the two, alive for the length of this call.
            let (made, error) = unsafe { (Retained::retain(made), error.as_ref()) };
            let Some(made) = made else {
                if let Some(error) = error {
                    eprintln!("featherfall: the {name} filter: {error:?}");
                }
                return;
            };
            let mut held = rules.borrow_mut();
            if held.asked == asked {
                held.filters.push(Filter(made));
                let _ = proxy.send_event(Told::Filtered);
            }
        });
        // SAFETY: WebKit copies the strings and the block, and calls it on the main thread.
        unsafe {
            store.compileContentRuleListForIdentifier_encodedContentRuleList_completionHandler(
                Some(&NSString::from_str(&format!("featherfall-{name}"))),
                Some(&NSString::from_str(&list)),
                Some(&done),
            );
        }
    }
}
