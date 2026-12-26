//! The sizes an app gives a control. A look's minimum width or height is the control's own
//! default: a container that fixes that side wins over it. Compose applies its minimums with
//! `defaultMinSize`, which yields to fixed constraints, and Flutter's tight constraints and an
//! AppKit or UIKit frame do the same. A size that fits the content fixes nothing.

use super::value::Style;
use crate::source_model::{
    FillAxisPosition, LengthUnit, Node, StyleDeclaration, StyleProperty as P, StyleSyntax,
    StyleValue as V,
};

/// A tight constraint also fixes the contribution of this part to its parent's
/// intrinsic size. Otherwise a flex row can still reserve the look's preferred
/// width before it clamps the child. Leave loose ranges and explicit sizes alone.
pub(super) fn tight_sides(app: &mut Vec<StyleDeclaration>) {
    for (size, min, max) in [
        (P::Width, P::MinWidth, P::MaxWidth),
        (P::Height, P::MinHeight, P::MaxHeight),
    ] {
        let last = |key| app.iter().rev().find(|d| d.property == key);
        if last(size).is_none()
            && let (Some(low), Some(high)) = (last(min), last(max))
            && matches!(low.value, V::Length { .. })
            && low.value == high.value
        {
            app.push(StyleDeclaration {
                property: size,
                ..low.clone()
            });
        }
    }
}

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

/// A constrained icon has a bounded paragraph but its font keeps the
/// requested em. Paint visible overflow from the origin of that paragraph.
pub(super) fn bounded_symbol() -> Style {
    let start = FillAxisPosition {
        alignment: 0.0,
        offset: None,
    };
    let mut style = within();
    style.insert(
        P::ReplacedContentPosition,
        V::Position {
            x: start.clone(),
            y: start,
        },
    );
    style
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
    fn only_fixed_sides_gain_an_intrinsic_size() {
        let side = |property: &str, value: f64| -> StyleDeclaration {
            serde_json::from_value(serde_json::json!({
                "property":property,"value":{"kind":"length","value":value,"unit":"dp"},
                "from":{"syntax":"inline","text":"box","location":{
                    "file":"a","line":1,"column":1,"start":0,"end":1}}
            }))
            .expect("side")
        };
        let mut app = vec![
            side("minWidth", 16.),
            side("maxWidth", 16.),
            side("minHeight", 14.),
            side("maxHeight", 20.),
        ];
        tight_sides(&mut app);
        assert_eq!(app.len(), 5);
        assert_eq!(app[4], side("width", 16.));
        app.push(side("maxHeight", 14.));
        app.push(side("height", 12.));
        tight_sides(&mut app);
        assert_eq!(app.len(), 7);
    }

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
