//! Element content the shared layout cannot place yet, and the properties it follows although
//! GPUI has no API of its own for them.

use crate::RenderIssue;
use serde_json::Value;

const DOCUMENT_REASON: &str =
    "the document inside the element is not drawn; only its box, background and border are";

/// The issue for a node whose content is not drawn, or not as the browser draws it.
pub(crate) fn issue(node: &Value) -> Option<RenderIssue> {
    let tag = node
        .get("tag")
        .and_then(Value::as_str)?
        .to_ascii_lowercase();
    let names_document = |name: &str| {
        crate::string_prop(node, name)
            .is_some_and(|text| !text.trim().is_empty() && text.trim() != "about:blank")
    };
    if super::embedded_document::document(node).is_some() {
        return None;
    }
    let (property, reason) = match tag.as_str() {
        "iframe" if names_document("srcdoc") || names_document("src") => {
            ("embeddedDocument", DOCUMENT_REASON)
        }
        "object" if names_document("data") => ("embeddedDocument", DOCUMENT_REASON),
        "embed" if names_document("src") => ("embeddedDocument", DOCUMENT_REASON),
        _ => return None,
    };
    Some(RenderIssue {
        property: property.to_owned(),
        text: tag,
        reason: reason.to_owned(),
        unrenderable: true,
    })
}

/// The issue for a formula of MathML that the page shows. KaTeX and MathJax draw a formula with
/// other elements and keep the MathML for screen readers in a clipped box of one pixel.
pub(crate) fn formula(node: &Value, parent: &super::style_values::Values) -> Option<RenderIssue> {
    if node.get("tag").and_then(Value::as_str) != Some("math") {
        return None;
    }
    let one_pixel = |side: &str| matches!(parent.get(side), Some(crate::RValue::Length(crate::LengthValue::Px(px))) if *px <= 1.0);
    let clipped = super::style_values::keyword(parent, "overflowX")
        .or_else(|| super::style_values::keyword(parent, "overflow"))
        .is_some_and(|word| matches!(word, "hidden" | "clip"));
    if clipped && one_pixel("width") && one_pixel("height") {
        return None;
    }
    Some(RenderIssue {
        property: "formula".to_owned(),
        text: "math".to_owned(),
        reason: "dui does not lay out formulas; the text of this one stands in a line".to_owned(),
        unrenderable: true,
    })
}

/// Whether the property only decides where things stand or which look a control has, and the
/// shared layout and painter follow this value.
pub(crate) fn follows(values: &super::style_values::Values, property: &str) -> bool {
    let word = super::style_values::keyword(values, property);
    match property {
        // A marker that cannot be drawn is reported with the list item.
        "listStylePosition" | "listStyleType" | "overflowWrap" => true,
        "verticalAlign" | "colorScheme" | "fieldSizing" => true,
        // The layout scales the boxes and the text, and `Values` the painted lengths.
        "zoom" => true,
        "display" => word.is_some_and(|word| {
            matches!(
                word,
                "none"
                    | "contents"
                    | "block"
                    | "flow-root"
                    | "list-item"
                    | "flex"
                    | "grid"
                    | "inline"
                    | "inline-block"
                    | "inline-flex"
                    | "inline-grid"
                    | "table"
                    | "inline-table"
                    | "table-caption"
                    | "table-row-group"
                    | "table-header-group"
                    | "table-footer-group"
                    | "table-row"
                    | "table-cell"
                    | "table-column"
                    | "table-column-group"
                    | "ruby"
                    | "ruby-text"
            )
        }),
        "appearance" => word.is_some_and(|word| matches!(word, "auto" | "none")),
        "scrollbarColor" => word == Some("auto"),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_formula_is_reported_unless_it_is_only_for_screen_readers() {
        use crate::{LengthValue, RValue};
        let math = json!({"kind": "element", "tag": "math"});
        let shown = crate::shared::style_values::Values::new();
        let found = formula(&math, &shown).map(|issue| issue.property);
        assert_eq!(found.as_deref(), Some("formula"));
        assert!(formula(&json!({"kind": "element", "tag": "span"}), &shown).is_none());
        let clipped = crate::shared::style_values::Values::from([
            ("overflowX".to_owned(), RValue::Keyword("hidden".to_owned())),
            ("width".to_owned(), RValue::Length(LengthValue::Px(1.0))),
            ("height".to_owned(), RValue::Length(LengthValue::Px(1.0))),
        ]);
        assert!(formula(&math, &clipped).is_none());
    }

    #[test]
    fn an_embedded_document_is_named_only_when_there_is_one() {
        let frame = |props: Value| {
            issue(&json!({"kind": "element", "tag": "iframe", "props": props}))
                .map(|issue| issue.property)
        };
        let text = |text: &str| json!({"kind": "literal", "value": text});
        assert_eq!(
            frame(json!({"srcdoc": text("<p>x")})).as_deref(),
            Some("embeddedDocument")
        );
        assert_eq!(frame(json!({"src": text("about:blank")})), None);
        // A document that was read is drawn, and reports for itself.
        let read = json!({"kind": "element", "tag": "iframe", "embeddedDocument": {},
            "props": {"srcdoc": text("<p>x")}});
        assert!(issue(&read).is_none());
        assert_eq!(frame(json!({})), None);
    }

    #[test]
    fn values_that_layout_follows_are_not_reported() {
        let values = |property: &str, word: &str| {
            crate::shared::style_values::Values::from([(
                property.to_owned(),
                crate::RValue::Keyword(word.to_owned()),
            )])
        };
        assert!(follows(&values("display", "inline-block"), "display"));
        assert!(!follows(&values("display", "block math"), "display"));
        assert!(!follows(&values("display", "run-in"), "display"));
        assert!(follows(&values("appearance", "none"), "appearance"));
        assert!(!follows(
            &values("appearance", "menulist-button"),
            "appearance"
        ));
        assert!(!follows(&values("float", "left"), "float"));
    }
}
