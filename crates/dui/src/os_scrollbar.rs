//! The kind of scroll bars the operating system shows. Like the language, it is read once here
//! and given to the expansion as an explicit input, which the result records.

use dui_core::source_model::{Language, ScrollbarEnvironment, ScrollbarType, SourceModel};
#[cfg(target_os = "macos")]
use std::process::Command;

/// The scroll bars that a browser shows on this computer, or `None` where that is not known.
pub(crate) fn environment() -> Option<ScrollbarEnvironment> {
    #[cfg(target_os = "macos")]
    {
        let output = Command::new("defaults")
            .args(["read", "-g", "AppleShowScrollBars"])
            .output()
            .ok()?;
        // Without the setting the command fails, and the system decides ("Automatic").
        let setting = String::from_utf8_lossy(&output.stdout);
        named(kind_on_a_mac(&setting))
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

/// `AppleShowScrollBars` is `Always`, `WhenScrolling` or `Automatic`. The last one shows bars
/// over the content unless a mouse without a touch surface is connected, which is not looked at.
#[cfg(any(target_os = "macos", test))]
fn kind_on_a_mac(setting: &str) -> &'static str {
    if setting.trim() == "Always" {
        "classic"
    } else {
        "overlay"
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
    use super::{kind_on_a_mac, named};

    #[test]
    fn a_mac_shows_classic_bars_only_when_it_always_shows_them() {
        assert_eq!(kind_on_a_mac("Always\n"), "classic");
        for setting in ["WhenScrolling\n", "Automatic\n", ""] {
            assert_eq!(kind_on_a_mac(setting), "overlay", "{setting:?}");
        }
    }

    #[test]
    fn only_known_kinds_have_a_name() {
        let thickness = |kind| named(kind).map(|bars| bars.auto_thickness);
        assert_eq!(thickness("classic"), Some(Some(15.0)));
        assert_eq!(thickness("overlay"), Some(None));
        assert_eq!(thickness("both"), None);
    }
}
