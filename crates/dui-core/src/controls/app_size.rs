//! The sizes an app gives a control. A look's minimum width or height is the control's own
//! default: a container that fixes that side wins over it. Compose applies its minimums with
//! `defaultMinSize`, which yields to fixed constraints, and Flutter's tight constraints and an
//! AppKit or UIKit frame do the same. A size that fits the content fixes nothing.

use super::value::Style;
use crate::source_model::{
    LengthUnit, Node, StyleDeclaration, StyleProperty as P, StyleSyntax, StyleValue as V,
};

/// Drops the look's minimum on each side that the app's own declarations fix.
pub(super) fn yield_minimums(look: &mut Vec<StyleDeclaration>, app: &[StyleDeclaration]) {
    let fixes = |side: P| {
        app.iter().any(|declaration| {
            declaration.property == side
                && !matches!(&declaration.value, V::Keyword { value } if value == "fit")
        })
    };
    let (width, height) = (fixes(P::Width), fixes(P::Height));
    look.retain(|declaration| {
        !(declaration.property == P::MinWidth && width
            || declaration.property == P::MinHeight && height)
    });
}

/// Replaces the width a look gives its control. The app's own width follows and still wins.
pub(super) fn widen(node: &mut Node) {
    if let Node::Element(element) = node
        && element.control.is_some()
        && let Some(width) = element.style.iter_mut().find(|declaration| {
            declaration.property == P::Width && declaration.from.syntax == StyleSyntax::Theme
        })
    {
        width.value = V::Keyword {
            value: "fill".to_owned(),
        };
    }
}

/// No larger than the part around it.
pub(super) fn within() -> Style {
    let all = V::Length {
        value: 100.0,
        unit: LengthUnit::Percent,
    };
    Style::from([(P::MaxWidth, all.clone()), (P::MaxHeight, all)])
}

/// Gives a node of the app the limits of its part. The app's own limits follow and still win.
pub(super) fn fit(node: &mut Node, most: &[StyleDeclaration]) {
    if let Node::Element(element) = node {
        element.style.splice(..0, most.iter().cloned());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_keeps_its_own_limits_inside_those_of_its_part() {
        let limits = |property: &str, value: f64| {
            let location =
                serde_json::json!({ "file": "a", "line": 1, "column": 1, "start": 0, "end": 1 });
            serde_json::json!({
                "property": property,
                "value": { "kind": "length", "value": value, "unit": "px" },
                "from": { "syntax": "inline", "text": "", "location": location },
            })
        };
        let look: Vec<StyleDeclaration> = serde_json::from_value(serde_json::json!([
            limits("maxWidth", 16.0),
            limits("maxHeight", 16.0)
        ]))
        .expect("declarations");
        let own = limits("maxWidth", 9.0);
        let mut picture: Node = serde_json::from_value(serde_json::json!({
            "kind": "element", "id": "picture", "tag": "img",
            "location": own["from"]["location"], "style": [own],
        }))
        .expect("a picture");
        fit(&mut picture, &look);
        let Node::Element(element) = picture else {
            panic!("the picture is an element");
        };
        let found: Vec<P> = element.style.iter().map(|one| one.property).collect();
        assert_eq!(found, [P::MaxWidth, P::MaxHeight, P::MaxWidth]);
    }
}
