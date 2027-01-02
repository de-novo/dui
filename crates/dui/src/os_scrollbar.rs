//! The kind of scroll bars the operating system shows. Like the language, it is read once here
//! and given to the expansion as an explicit input, which the result records.

use dui_core::source_model::{Language, ScrollbarEnvironment, ScrollbarType, SourceModel};
#[cfg(target_os = "macos")]
use std::process::Command;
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
        let output = Command::new("/usr/bin/osascript")
            .args(["-e", "use framework \"AppKit\"", "-e"])
            .arg("current application's NSScroller's preferredScrollerStyle() as integer")
            .output()
            .ok()?;
        scroller_style(&String::from_utf8_lossy(&output.stdout))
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
fn scroller_style(answer: &str) -> Option<ScrollbarEnvironment> {
    match answer.trim() {
        "0" => named("classic"),
        "1" => named("overlay"),
        _ => None,
    }
}

/// The thickness of a classic scroll bar with `scrollbar-width: thin`, in CSS pixels. Measured:
/// 11 in Chrome 161 on macOS, 10 in Chrome 159 on Ubuntu and on Windows Server
/// (<https://github.com/de-novo/dui/actions/runs/52907125185>). Windows 11 is not measured.
fn thin_thickness(os: &str) -> f64 {
    match os {
        "linux" | "windows" => 10.0,
        // Preserve the existing explicit classic width on unmeasured systems.
        _ => 11.0,
    }
}

/// `overlay`, or `classic` with the thicknesses of Chrome on this system. `auto` is 15 px on
/// all of them.
pub(crate) fn named(kind: &str) -> Option<ScrollbarEnvironment> {
    let (kind, auto_thickness, thin_thickness) = match kind {
        "overlay" => (ScrollbarType::Overlay, None, None),
        "classic" => (
            ScrollbarType::Classic,
            Some(15.0),
            Some(thin_thickness(std::env::consts::OS)),
        ),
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
    use super::{named, scroller_style, thin_thickness};

    #[test]
    fn a_mac_that_does_not_answer_leaves_the_kind_unknown() {
        assert_eq!(scroller_style("0\n"), named("classic"));
        assert_eq!(scroller_style("1\n"), named("overlay"));
        for answer in ["", "2\n", "execution error"] {
            assert_eq!(scroller_style(answer), None, "{answer:?}");
        }
    }

    #[test]
    fn only_linux_and_windows_change_the_classic_thin_width() {
        for (os, expected) in [
            ("linux", 10.0),
            ("windows", 10.0),
            ("macos", 11.0),
            ("other", 11.0),
        ] {
            assert_eq!(thin_thickness(os), expected, "{os}");
        }
        let thin = named("classic").and_then(|bars| bars.thin_thickness);
        assert_eq!(thin, Some(thin_thickness(std::env::consts::OS)));
        assert_eq!(named("overlay").and_then(|bars| bars.thin_thickness), None);
    }

    #[test]
    fn only_known_kinds_have_a_name() {
        let thickness = |kind| named(kind).map(|bars| bars.auto_thickness);
        assert_eq!(thickness("classic"), Some(Some(15.0)));
        assert_eq!(thickness("overlay"), Some(None));
        assert_eq!(thickness("both"), None);
    }
}
