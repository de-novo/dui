//! Texts whose system font is not drawn as they ask for. Its axes, and its letters without the
//! spacing the font brings, need the file of the font. The browser viewer and other systems than
//! macOS have no such file; their fonts bring no spacing, so there only the axes are missing.

use super::font_families::{names_system_font, shared_family_names};
use crate::{RenderReport, issue, page_fonts};
use dui_core::source_model::FontVariationAxisOrigin as Origin;
use dui_layout::{BoxNode, TextFont};
use std::collections::BTreeMap;

/// Add one issue for each property and value that is not drawn.
pub(super) fn add(report: &mut RenderReport, root: &BoxNode, web: bool) {
    reconcile_palette(report, root, web);
    let mut missing = BTreeMap::new();
    collect(root, web, &mut missing);
    for (value, property) in missing {
        report.push(issue(
            property,
            &value,
            "the system font cannot be drawn from its file here, so its text has the axes and the spacing the system gives it",
            true,
        ));
    }
}

/// The legacy painter cannot select a palette. The shared painter can, but
/// only for faces prepared from files. Resolve just that legacy issue against
/// the actual text, including inherited values and resets on descendants.
fn reconcile_palette(report: &mut RenderReport, root: &BoxNode, web: bool) {
    let Some(reason) = crate::text_limits::reason("fontPalette") else {
        return;
    };
    let legacy = crate::unsupported("fontPalette", reason);
    if !report.unrenderable.contains(&legacy) {
        return;
    }
    let mut seen = false;
    if palettes_drawn(root, web, &mut seen) && seen {
        report.unrenderable.retain(|issue| issue != &legacy);
    }
}

fn palettes_drawn(node: &BoxNode, web: bool, seen: &mut bool) -> bool {
    for line in &node.text_lines {
        let font = &line.style.font;
        // An ancestor can be reset at the text. Even then require proof
        // that the rendered face was prepared, not an installed fallback.
        if !matches!(font.palette.as_deref(), None | Some("light" | "dark")) {
            return false;
        }
        let families = shared_family_names(&font.family, web);
        if !families
            .first()
            .is_some_and(|alias| page_fonts::prepared_for_text(alias, font, &line.text))
        {
            return false;
        }
        *seen = true;
    }
    node.children
        .iter()
        .all(|child| palettes_drawn(child, web, seen))
}

fn collect(node: &BoxNode, web: bool, missing: &mut BTreeMap<String, &'static str>) {
    for line in &node.text_lines {
        missing.extend(undrawn(&line.style.font, web));
    }
    for child in &node.children {
        collect(child, web, missing);
    }
}

/// What `font` asks for that is not drawn, as text, and the property that asks for it.
fn undrawn(font: &TextFont, web: bool) -> Option<(String, &'static str)> {
    let axis = page_fonts::varied_system_font(font, web);
    let untracked = cfg!(target_os = "macos") && page_fonts::untracked_font(font);
    if axis.is_none() && !untracked
        || !names_system_font(&font.family)
        || page_fonts::Request::of_system_font(font, web).is_some()
    {
        return None;
    }
    let Some(axis) = axis else {
        return Some(("none".to_owned(), "fontTracking"));
    };
    let property = match axis.origin {
        Origin::OpticalSizing => "fontOpticalSize",
        Origin::Explicit | Origin::FontMatching => "fontVariationAxes",
    };
    Some((format!("{} {}", axis.tag, axis.value), property))
}

#[cfg(test)]
mod tests {
    use super::*;
    use dui_core::source_model::FontVariationAxis;

    #[test]
    fn an_axis_is_reported_only_where_the_system_font_has_no_file() {
        let font = |family: &str| TextFont {
            family: family.to_owned(),
            size: 34.0,
            weight: 400.0,
            variation_axes: vec![FontVariationAxis {
                tag: "opsz".to_owned(),
                value: 17.0,
                origin: Origin::OpticalSizing,
            }],
            ..Default::default()
        };
        let system = undrawn(&font("\"SF Pro Text\", -apple-system, system-ui"), false);
        let expected =
            (!cfg!(target_os = "macos")).then(|| ("opsz 17".to_owned(), "fontOpticalSize"));
        assert_eq!(system, expected);
        assert_eq!(undrawn(&font("Roboto"), false), None);
        assert_eq!(undrawn(&font("system-ui"), true), None);
    }
}
