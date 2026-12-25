//! The color that an app gives the line around or under a control.

use super::*;

fn field(variant: &str, given: &str) -> SourceModel {
    let control = json!({ "kind": "text-field", "look": "compose", "variant": variant,
        "parts": [{ "part": "edge", "style": [{ "property": given,
            "value": { "kind": "color", "value": "#ff0000" },
            "from": { "syntax": "inline", "text": "app", "location": location() } }] }] });
    drawn(control, &["label", "text"])
}

fn is_red(model: &SourceModel, name: &str, property: P) -> bool {
    let mut style = part(root(model), name).style.iter();
    let last = style.rfind(|one| one.property == property);
    matches!(last.map(|one| &one.value), Some(V::Color { value, .. }) if value == "#ff0000")
}

#[test]
fn a_border_color_of_the_app_reaches_every_side_that_the_look_draws() {
    for given in ["borderColor", "background"] {
        let outlined = field("outlined", given);
        for name in ["start", "gap", "end"] {
            assert!(is_red(&outlined, name, P::BorderBottomColor), "{given}");
        }
        let filled = field("filled", given);
        assert!(
            is_red(&filled, "container", P::BorderBottomColor),
            "{given}"
        );
        assert!(!is_red(&filled, "container", P::BorderTopColor), "{given}");
    }
}
