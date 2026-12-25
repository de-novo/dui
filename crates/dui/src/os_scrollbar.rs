//! The kind of scroll bars the operating system shows. Like the language, it is read once here
//! and given to the expansion as an explicit input, which the result records.

use dui_core::source_model::{Language, ScrollbarEnvironment, ScrollbarType, SourceModel};
use std::sync::OnceLock;

/// The scroll bars that a browser shows on this computer, or `None` where that is not known: a
/// width beside them then stays unproven. The system is asked once.
pub(crate) fn environment() -> Option<ScrollbarEnvironment> {
    static KIND: OnceLock<Option<ScrollbarEnvironment>> = OnceLock::new();
    *KIND.get_or_init(ask)
}

fn ask() -> Option<ScrollbarEnvironment> {
    #[cfg(target_os = "macos")]
    {
        // The setting "Automatic" depends on the pointing devices, so only AppKit can tell.
        scroller_style(appkit::preferred_scroller_style()?)
    }
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    {
        named("classic")
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
    {
        None
    }
}

/// The one question to AppKit, asked in this process: a script that asks it takes half a second.
#[cfg(target_os = "macos")]
mod appkit {
    use std::ffi::{CStr, c_char, c_void};
    use std::mem::transmute;

    const APPKIT: &CStr = c"/System/Library/Frameworks/AppKit.framework/AppKit";

    /// `NSScroller.preferredScrollerStyle`, or `None` where AppKit does not load.
    pub(super) fn preferred_scroller_style() -> Option<isize> {
        // SAFETY: the three functions have these signatures in the Objective-C runtime, which
        // AppKit loads. The class property takes no argument, returns an `NSInteger` and only
        // reads a setting, so it needs neither a window nor the main thread.
        unsafe {
            let library = libc::dlopen(APPKIT.as_ptr(), libc::RTLD_LAZY);
            if library.is_null() {
                return None;
            }
            let find = |name: &CStr| {
                let found = libc::dlsym(library, name.as_ptr());
                (!found.is_null()).then_some(found)
            };
            type Named = extern "C" fn(*const c_char) -> *mut c_void;
            type Send = extern "C" fn(*mut c_void, *mut c_void) -> isize;
            let class = transmute::<*mut c_void, Named>(find(c"objc_getClass")?);
            let selector = transmute::<*mut c_void, Named>(find(c"sel_registerName")?);
            let send = transmute::<*mut c_void, Send>(find(c"objc_msgSend")?);
            let scroller = class(c"NSScroller".as_ptr());
            (!scroller.is_null())
                .then(|| send(scroller, selector(c"preferredScrollerStyle".as_ptr())))
        }
    }
}

/// The scroll bars of the pages of `model`, or `None` for screens that no browser shows.
pub(crate) fn of_pages(model: &SourceModel) -> Option<ScrollbarEnvironment> {
    has_web_source(model).then(environment).flatten()
}

pub(crate) fn has_web_source(model: &SourceModel) -> bool {
    model.files.iter().any(|file| {
        matches!(
            file.language,
            Language::Typescript | Language::Vue | Language::Svelte | Language::Html
        )
    })
}

/// `NSScrollerStyleLegacy` is 0 and `NSScrollerStyleOverlay` is 1.
#[cfg(any(target_os = "macos", test))]
fn scroller_style(answer: isize) -> Option<ScrollbarEnvironment> {
    match answer {
        0 => named("classic"),
        1 => named("overlay"),
        _ => None,
    }
}

/// `overlay`, or `classic` with the thicknesses of Chrome 161: 15 px, and 11 px for
/// `scrollbar-width: thin` (measured on macOS).
pub(crate) fn named(kind: &str) -> Option<ScrollbarEnvironment> {
    let (kind, auto_thickness, thin_thickness) = match kind {
        "overlay" => (ScrollbarType::Overlay, None, None),
        "classic" => (ScrollbarType::Classic, Some(15.0), Some(11.0)),
        _ => return None,
    };
    Some(ScrollbarEnvironment {
        kind,
        auto_thickness,
        thin_thickness,
    })
}

#[cfg(test)]
mod tests {
    use super::{named, scroller_style};

    #[test]
    fn a_mac_that_does_not_answer_leaves_the_kind_unknown() {
        assert_eq!(scroller_style(0), named("classic"));
        assert_eq!(scroller_style(1), named("overlay"));
        for answer in [-1, 2] {
            assert_eq!(scroller_style(answer), None, "{answer}");
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_mac_answers_on_any_thread() {
        let here = super::ask();
        assert!(here.is_some());
        let elsewhere = std::thread::spawn(super::ask).join().expect("the thread");
        assert_eq!(elsewhere, here);
    }

    #[test]
    fn only_known_kinds_have_a_name() {
        let thickness = |kind| named(kind).map(|bars| bars.auto_thickness);
        assert_eq!(thickness("classic"), Some(Some(15.0)));
        assert_eq!(thickness("overlay"), Some(None));
        assert_eq!(thickness("both"), None);
    }
}
