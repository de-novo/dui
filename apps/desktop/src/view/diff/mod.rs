//! What changed between two runs: the bar over the map and the full comparison. The map and
//! the inspector mark changes with the same names and colors.
mod bar;
mod stage;

pub(super) use bar::diff_modes;

use crate::{i18n::Strings, tokens::Palette};
use dui_core::diff::RenderChangeKind;
use gpui_kit::Hsla;

/// The color and the name of a changed screen.
pub(super) fn screen_change(kind: &str, p: &Palette, tr: &Strings) -> (Hsla, &'static str) {
    match kind {
        "added" => (p.added, tr.added),
        "removed" => (p.removed, tr.removed),
        _ => (p.primary, tr.changed),
    }
}

pub(super) fn element_change(kind: RenderChangeKind, p: &Palette) -> Hsla {
    match kind {
        RenderChangeKind::Added => p.added,
        RenderChangeKind::Removed => p.removed,
        RenderChangeKind::TextChanged
        | RenderChangeKind::LayoutMoved
        | RenderChangeKind::StyleChanged => p.primary,
    }
}
