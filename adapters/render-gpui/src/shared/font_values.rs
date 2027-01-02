//! Font sizes, spacing and line heights. The shared layout computes them (`dui-layout`
//! resolves font-size keywords, the monospace default size, font-relative and
//! container-query units and spacing percentages) and the painter draws its text
//! fragments with the resulting sizes, letter spacing and word spacing. The legacy
//! style reader here does not know every unit, so its issues for these properties do not
//! describe the shared painter.

use super::style_values::Values;
use crate::{RValue, RenderIssue, RenderReport};
use dui_layout::{BoxNode, BoxTree};
use serde_json::Value;

/// The font properties whose values the shared layout resolves.
const FONT_PROPERTIES: [&str; 5] = [
    "fontSize",
    "letterSpacing",
    "wordSpacing",
    "lineHeight",
    "lineSpacing",
];

/// Length units the shared layout resolves in these properties beyond the legacy reader's.
const LAYOUT_UNITS: [&str; 16] = [
    "ex", "ch", "cap", "ic", "lh", "rlh", "rex", "rch", "rcap", "ric", "cqw", "cqh", "cqi", "cqb",
    "cqmin", "cqmax",
];

const FONT_SIZE_KEYWORDS: [&str; 11] = [
    "xx-small",
    "x-small",
    "small",
    "medium",
    "large",
    "x-large",
    "xx-large",
    "xxx-large",
    "larger",
    "smaller",
    "math",
];

/// Whether one of these properties is drawn. `None` for other properties.
pub(crate) fn support(values: &Values, property: &str) -> Option<Result<(), &'static str>> {
    match property {
        "fontSize" => match values.get(property) {
            Some(RValue::Keyword(keyword))
                if FONT_SIZE_KEYWORDS.contains(&keyword.to_ascii_lowercase().as_str()) =>
            {
                Some(Ok(()))
            }
            Some(RValue::Length(_)) => Some(Ok(())),
            Some(_) | None => None,
        },
        // dui-layout sizes and places a drop cap as a float; what it cannot place it
        // reports on the letter's box.
        "initialLetterSize" | "initialLetterSink" => Some(Ok(())),
        // dui-layout draws text at the adjusted used size (CSS Fonts 5 §2.6).
        "fontSizeAdjust" => match values.get(property) {
            Some(RValue::Number(_)) => Some(Ok(())),
            Some(RValue::Keyword(keyword)) if matches!(keyword.as_str(), "none" | "from-font") => {
                Some(Ok(()))
            }
            Some(_) | None => None,
        },
        "fontSizeAdjustMetric" => match values.get(property) {
            Some(RValue::Keyword(_)) => Some(Ok(())),
            Some(_) | None => None,
        },
        "letterSpacing" => match values.get(property) {
            Some(RValue::Length(_)) => Some(Ok(())),
            Some(_) | None => None,
        },
        _ => None,
    }
}

/// The font properties an issue of the legacy reader can name. The layout decides them.
const LAYOUT_DECIDES: [&str; 8] = [
    "fontSize",
    "letterSpacing",
    "wordSpacing",
    "lineHeight",
    "lineSpacing",
    "fontSizeAdjust",
    "fontSizeAdjustMetric",
    "fontExtentPadding",
];

/// Make the layout the source of truth for the font sizes, spacing and line heights in a
/// report: the legacy reader's issues for them go, and what the layout could not resolve
/// comes in, once for each element whose parent does not already have the same issue.
pub fn report_layout(report: &mut RenderReport, tree: &BoxTree) {
    let decided = |issue: &RenderIssue| LAYOUT_DECIDES.contains(&issue.property.as_str());
    report.unresolved.retain(|issue| !decided(issue));
    report.unrenderable.retain(|issue| !decided(issue));
    add_unresolved(report, &tree.root, &[]);
}

fn add_unresolved(report: &mut RenderReport, node: &BoxNode, parent: &[String]) {
    for entry in &node.unresolved {
        let Some((property, reason)) = entry.split_once(':') else {
            continue;
        };
        if LAYOUT_DECIDES.contains(&property) && !parent.contains(entry) {
            report.push(RenderIssue {
                property: property.to_owned(),
                text: node.tag.clone().unwrap_or_default(),
                reason: reason.trim().to_owned(),
                unrenderable: false,
            });
        }
    }
    for child in &node.children {
        add_unresolved(report, child, &node.unresolved);
    }
}

/// Styles with a value of their own kind, which only the shared layout reads.
const LAYOUT_VALUES: [&str; 2] = ["borderSpacing", "fontVariationAxes"];

/// Whether a legacy-reader issue for `property` of `node` is a value the shared layout
/// reads itself: a font-relative or container-query unit in a font property, or one of
/// [`LAYOUT_VALUES`]. A report made without a layout uses it; [`report_layout`] says what the
/// layout really resolved.
pub(crate) fn layout_resolves(node: &Value, property: &str) -> bool {
    let own_kind = LAYOUT_VALUES.contains(&property);
    if !own_kind && !FONT_PROPERTIES.contains(&property) {
        return false;
    }
    let winner = node
        .get("style")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .rev()
        .find(|declaration| declaration.get("property").and_then(Value::as_str) == Some(property));
    let Some(value) = winner.and_then(|declaration| declaration.get("value")) else {
        return false;
    };
    if own_kind {
        return value["kind"] == property;
    }
    value.get("kind").and_then(Value::as_str) == Some("length")
        && value
            .get("unit")
            .and_then(Value::as_str)
            .is_some_and(|unit| LAYOUT_UNITS.contains(&unit))
}

#[cfg(test)]
mod tests {
    use super::*;
    use dui_layout::{DeterministicTextMeasurer, LayoutInput, layout_model_with_units};
    use serde_json::json;

    #[test]
    fn layout_resolves_font_relative_units_in_font_properties_only() {
        let node = |property: &str, unit: &str| json!({"style": [{"property": property, "value": {"kind": "length", "value": 2, "unit": unit}}]});
        assert!(layout_resolves(&node("fontSize", "cqw"), "fontSize"));
        assert!(layout_resolves(&node("lineHeight", "lh"), "lineHeight"));
        assert!(!layout_resolves(&node("width", "lh"), "width"));
        assert!(!layout_resolves(&node("fontSize", "furlong"), "fontSize"));
        let mut values = Values::new();
        values.insert("fontSize".to_owned(), RValue::Keyword("x-large".to_owned()));
        assert_eq!(support(&values, "fontSize"), Some(Ok(())));
        values.insert("fontSize".to_owned(), RValue::Keyword("bogus".to_owned()));
        assert_eq!(support(&values, "fontSize"), None);
    }

    fn page(outer: Value, inner: Value) -> Value {
        let location = json!({"file": "a.html", "line": 1, "column": 1, "start": 0, "end": 1});
        json!({
            "schemaVersion": 1,
            "extractor": {"name": "test", "version": "0"},
            "files": [], "screens": [], "edges": [], "tokens": [], "diagnostics": [],
            "components": [{
                "id": "c", "name": "C", "slots": [],
                "location": location,
                "root": {"kind": "element", "id": "outer", "tag": "div", "props": {}, "location": location,
                    "style": outer, "children": [
                        {"kind": "element", "id": "inner", "tag": "p", "props": {}, "location": location,
                         "style": inner, "children": []}
                    ]}
            }]
        })
    }

    fn set(property: &str, value: Value) -> Value {
        json!({"property": property, "value": value, "from": {"syntax": "inline", "text": "",
            "location": {"file": "a.html", "line": 1, "column": 1, "start": 0, "end": 1}}})
    }

    fn length(value: f64, unit: &str) -> Value {
        json!({"kind": "length", "value": value, "unit": unit})
    }

    fn keyword(value: &str) -> Value {
        json!({"kind": "keyword", "value": value})
    }

    fn lay_out(model: &Value) -> (BoxTree, dui_layout::LengthUnitsById) {
        let source = serde_json::from_value(model.clone()).expect("model");
        let input = LayoutInput {
            component: "c".to_owned(),
            width: 500.0,
            height: 500.0,
            root_font_size: Some(16.0),
            font_scale: None,
            zoom: None,
            color_scheme: None,
        };
        dui_layout::turns::finish(layout_model_with_units(
            &source,
            &input,
            &mut DeterministicTextMeasurer::default(),
        ))
        .expect("layout")
    }

    #[test]
    fn the_layout_decides_what_a_report_says_about_font_sizes() {
        let report = |outer: Value, inner: Value| {
            let model = page(outer, inner);
            let mut report = crate::analyze_model(&model, &crate::RenderEnv::default());
            report_layout(&mut report, &lay_out(&model).0);
            report
                .unresolved
                .into_iter()
                .filter(|issue| issue.property == "fontSize")
                .map(|issue| issue.reason)
                .collect::<Vec<_>>()
        };
        // The layout takes container units from the viewport where there is no container.
        assert_eq!(
            report(json!([]), json!([set("fontSize", length(6.0, "cqw"))])),
            Vec::<String>::new()
        );
        // A metric the font does not give is named, once for all the text that inherits it.
        let adjusted = json!([
            set("fontSizeAdjust", json!({"kind": "number", "value": 0.5})),
            set("fontSizeAdjustMetric", keyword("cap-height"))
        ]);
        let model = page(adjusted, json!([]));
        let mut report = crate::analyze_model(&model, &crate::RenderEnv::default());
        report_layout(&mut report, &lay_out(&model).0);
        let named = |issue: &&RenderIssue| issue.property == "fontSizeAdjust";
        assert_eq!(report.unresolved.iter().filter(named).count(), 1);
    }

    #[test]
    fn em_counts_from_the_size_the_layout_computed() {
        // Chrome's `border-top-left-radius` for `border-radius: 1em` in a 500px viewport.
        for (style, radius) in [
            (set("fontSize", length(6.0, "cqw")), 30.0),
            (set("fontFamily", keyword("monospace")), 13.0),
            (set("fontSize", keyword("large")), 18.0),
        ] {
            let model = page(
                json!([]),
                json!([style, set("borderRadius", length(1.0, "em"))]),
            );
            let units = (std::rc::Rc::new(lay_out(&model).1), Default::default());
            let env = crate::RenderEnv::default();
            let context = crate::shared::node_styles::paint_context(&model, &env, Some("c"), units)
                .expect("context");
            assert_eq!(
                crate::shared::style_values::length_px_value(
                    &context.styles["inner"],
                    "borderRadius"
                ),
                Some(radius)
            );
        }
    }
}
