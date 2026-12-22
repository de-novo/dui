//! Box styles the painter draws as a rule, or reports with the reason it cannot.
//!
//! - `emptyCells: hide` (CSS Tables 3): a table cell with no content draws no background
//!   and no border in the separated-borders model. Its box shadow stays. Whether a row of
//!   such cells keeps its height is layout's decision; the painter only leaves them blank.
//! - `elevation` and its colors: the platform shadow comes from the platform's light
//!   source and shadow renderer, which no specification gives as formulas.
//! - `resizeHandle`: the handle's look is platform-defined.
//! - `boxDecorationBreak: clone`: every line fragment needs its own borders and padding
//!   in layout, which inline layout does not reserve yet.

use super::{Values, keyword};
use dui_layout::BoxNode;

pub(super) const ELEVATION: &str = "the elevation shadow comes from the platform's light source and shadow renderer, which are not specified as formulas";
pub(super) const RESIZE: &str = "the resize handle's look is platform-defined";
pub(super) const CLONE: &str = "box-decoration-break: clone needs layout to give every line fragment its own borders and padding";

/// Whether one of these properties is drawn, and why not. `None` for other properties.
pub(super) fn support(values: &Values, property: &str) -> Option<Result<(), &'static str>> {
    Some(match property {
        "emptyCells" => Ok(()),
        "elevation" | "elevationAmbientColor" | "elevationSpotColor" => {
            let raised = values
                .get("elevation")
                .and_then(crate::px_length_value)
                .is_some_and(|elevation| elevation > 0.0);
            if raised { Err(ELEVATION) } else { Ok(()) }
        }
        "resizeHandle" => match keyword(values, property) {
            None | Some("none") => Ok(()),
            Some(_) => Err(RESIZE),
        },
        "boxDecorationBreak" => match keyword(values, property) {
            Some("clone") => Err(CLONE),
            Some(_) | None => Ok(()),
        },
        _ => return None,
    })
}

/// Whether a box is an empty table cell whose background and border are hidden.
pub(super) fn hidden_empty_cell(node: &BoxNode, values: &Values) -> bool {
    let cell = match keyword(values, "display") {
        Some(display) => display == "table-cell",
        None => matches!(node.tag.as_deref(), Some("td" | "th")),
    };
    cell && keyword(values, "emptyCells") == Some("hide")
        && keyword(values, "borderCollapse") != Some("collapse")
        && node.children.is_empty()
        && node.text_lines.is_empty()
        && node.inline_ellipses.is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::RValue;

    fn cell(children: bool) -> BoxNode {
        let mut node = serde_json::json!({"id": "c", "kind": "element", "tag": "td",
            "x": 0, "y": 0, "width": 10, "height": 10});
        if children {
            node["children"] = serde_json::json!([{"id": "t", "kind": "text",
                "x": 0, "y": 0, "width": 1, "height": 1}]);
        }
        serde_json::from_value(node).expect("box")
    }

    #[test]
    fn only_an_empty_hidden_cell_in_separated_borders_is_blank() {
        let mut values = Values::new();
        values.insert("emptyCells".into(), RValue::Keyword("hide".into()));
        assert!(hidden_empty_cell(&cell(false), &values));
        assert!(!hidden_empty_cell(&cell(true), &values));
        values.insert("borderCollapse".into(), RValue::Keyword("collapse".into()));
        assert!(!hidden_empty_cell(&cell(false), &values));
        values.insert("borderCollapse".into(), RValue::Keyword("separate".into()));
        values.insert("display".into(), RValue::Keyword("block".into()));
        assert!(!hidden_empty_cell(&cell(false), &values));
    }

    #[test]
    fn platform_drawn_styles_are_reported() {
        let mut values = Values::new();
        assert_eq!(support(&values, "elevation"), Some(Ok(())));
        values.insert(
            "elevation".into(),
            RValue::Length(crate::LengthValue::Px(4.0)),
        );
        assert_eq!(support(&values, "elevationSpotColor"), Some(Err(ELEVATION)));
        values.insert("resizeHandle".into(), RValue::Keyword("both".into()));
        assert_eq!(support(&values, "resizeHandle"), Some(Err(RESIZE)));
        values.insert("boxDecorationBreak".into(), RValue::Keyword("clone".into()));
        assert_eq!(support(&values, "boxDecorationBreak"), Some(Err(CLONE)));
        assert_eq!(support(&values, "color"), None);
    }
}
