//! Texts whose system font is drawn without an axis they ask for: only the file of the font
//! has its axes, and the browser viewer and other systems than macOS have no such file.

use super::font_families::names_system_font;
use crate::{RenderReport, issue, page_fonts};
use dui_core::source_model::FontVariationAxisOrigin as Origin;
use dui_layout::{BoxNode, TextFont};
use std::collections::BTreeMap;

/// Add one issue for each property and value that is not drawn.
pub(super) fn add(report: &mut RenderReport, root: &BoxNode, web: bool) {
    let mut missing = BTreeMap::new();
    collect(root, web, &mut missing);
    for (value, property) in missing {
        report.push(issue(
            property,
            &value,
            "the file of the system font is not on this computer, so its text has the axes the system gives it",
            true,
        ));
    }
}

fn collect(node: &BoxNode, web: bool, missing: &mut BTreeMap<String, &'static str>) {
    for line in &node.text_lines {
        missing.extend(undrawn(&line.style.font, web));
    }
    for child in &node.children {
        collect(child, web, missing);
    }
}

/// The axis of `font` that is not drawn, as text, and the property that asks for it.
fn undrawn(font: &TextFont, web: bool) -> Option<(String, &'static str)> {
    let axis = page_fonts::varied_system_font(font, web)?;
    if !names_system_font(&font.family) || page_fonts::Request::of_system_font(font, web).is_some()
    {
        return None;
    }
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
