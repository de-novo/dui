//! The highlight that a look gives the text selected in a part.

use super::*;
use crate::source_model::Highlight;

fn field(selection: Value, state: Value) -> Result<SourceModel, String> {
    let look = json!({ "schemaVersion": 1, "look": "test", "sources": { "own": "this test" },
    "colors": { "tint": { "light": "#0000ff", "source": "own", "author": "accentColor" } },
    "controls": { "field": { "source": "own", "root": { "parts": [
        { "name": "text", "slot": "text", "style": { "color": "#000000" },
          "when": [{ "if": ["focused"], "selection": selection }] }] } } } });
    let looks = Looks::parse(&[&look.to_string()]).expect("a look");
    let mut model = model(
        json!({ "kind": "field", "look": "test", "state": state }),
        &["text"],
        json!([]),
    );
    expand_with(&mut model, &looks, ColorScheme::Light)?;
    validate(&model).expect("the parts are a valid model");
    Ok(model)
}

fn highlighted(model: &SourceModel) -> Vec<&StyleDeclaration> {
    let is_highlight = |one: &&StyleDeclaration| {
        one.when.as_ref().and_then(|when| when.highlight) == Some(Highlight::Selection)
    };
    part(root(model), "text")
        .style
        .iter()
        .filter(is_highlight)
        .collect()
}

#[test]
fn the_highlight_of_a_part_holds_for_selected_text_alone() {
    let model = field(json!({ "background": "$tint/0.2" }), json!(["focused"])).expect("drawn");
    let [found] = highlighted(&model)[..] else {
        panic!("one declaration")
    };
    assert_eq!(found.property, P::Background);
    assert!(format!("{:?}", found.value).contains("#0000ff33"));
    let away = field(json!({ "background": "$tint/0.2" }), json!([])).expect("drawn");
    assert!(highlighted(&away).is_empty());
}

#[test]
fn a_length_does_not_style_selected_text() {
    let reason = field(json!({ "height": 4 }), json!(["focused"])).expect("a placeholder");
    let open = reason.components[0].root.children();
    assert!(format!("{open:?}").contains("Height does not style selected text"));
}
