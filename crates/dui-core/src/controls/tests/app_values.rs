//! Parts that follow the marks and the color the app gives a control.

use super::*;

/// A slider of a small table that draws the marks after its trough.
fn marked(numbers: Value, slots: &[&str]) -> SourceModel {
    let look = json!({
        "schemaVersion": 1, "look": "test", "system": "none", "base": {},
        "sources": { "own": "this test" }, "colors": {},
        "controls": { "slider": { "source": "own", "root": {
            "name": "root",
            "when": [{ "if": ["slot:each:mark-after"], "style": { "height": 40 } }],
            "parts": [
                { "name": "none", "only": ["!has:mark-after-1|mark-before-1"] },
                { "name": "mark", "repeat": "each:mark-after",
                  "style": { "left": { "times": "each", "by": 100, "floor": true },
                             "top": { "times": "each", "by": 100, "most": 99 } },
                  "parts": [{ "name": "words", "only": ["slot:each"], "slot": "each" }] },
            ],
        } } },
    });
    let looks = Looks::parse(&[&look.to_string()]).expect("a look");
    let control = json!({ "kind": "slider", "look": "test", "numbers": numbers });
    let mut model = model(control, slots, json!([]));
    expand_with(&mut model, &looks, ColorScheme::Light).expect("the slider is drawn");
    model
}

fn all<'a>(model: &'a SourceModel, name: &str) -> Vec<&'a Element> {
    let mut found = Vec::new();
    named(root(model), name, &mut found);
    found
}

#[test]
fn a_slider_draws_each_of_its_marks_with_the_text_of_that_mark() {
    let numbers = json!({ "minimum": 10, "maximum": 40, "mark-after-1": 10, "mark-after-2": 21, "mark-after-3": 40 });
    let model = marked(numbers, &["mark-after-2"]);
    let marks = all(&model, "mark");
    let places = |property: P| -> Vec<f64> {
        let place = |mark: &&Element| match value(mark, property) {
            V::Length { value, .. } => *value,
            other => panic!("{other:?} is no length"),
        };
        marks.iter().map(place).collect()
    };
    assert_eq!(places(P::Left), [0.0, 36.0, 100.0]);
    assert_eq!(places(P::Top), [0.0, 36.6667, 99.0]);
    let written: Vec<usize> = marks.iter().map(|mark| mark.children.len()).collect();
    assert_eq!(written, [0, 1, 0]);
    let mut found = Vec::new();
    texts(&model.components[0].root, &mut found);
    assert_eq!(found, ["mark-after-2"]);
    assert_eq!(all(&model, "none").len(), 0);
    assert!(
        root(&model)
            .style
            .iter()
            .any(|one| one.property == P::Height)
    );
}

/// A gauge of whole steps: blocks of whole points, and the first ones get what is left.
#[test]
fn a_length_that_only_the_layout_knows_is_rounded_there() {
    let look = json!({
        "schemaVersion": 1, "look": "test", "system": "none", "base": {},
        "sources": { "own": "this test" }, "colors": {},
        "controls": { "gauge": { "source": "own", "root": { "name": "root", "parts": [{
            "name": "block", "repeat": "maximum",
            "style": { "width": { "times": "unit", "percent": 100, "plus": { "times": "later", "plus": -2 }, "floor": true } },
            "when": [{ "if": ["current:wide"], "style": { "height": 9 } }],
        }] } } },
    });
    let looks = Looks::parse(&[&look.to_string()]).expect("a look");
    let numbers = json!({ "value": 3, "maximum": 4, "wide": 0, "wide-2": 2 });
    let control = json!({ "kind": "gauge", "look": "test", "numbers": numbers });
    let mut model = model(control, &[], json!([]));
    expand_with(&mut model, &looks, ColorScheme::Light).expect("the gauge is drawn");
    let blocks = all(&model, "block");
    let wanted = json!({ "kind": "lengthExpression", "expression": {
        "kind": "round", "strategy": "down",
        "value": { "kind": "sum", "terms": [
            { "kind": "dimension", "value": 25, "unit": "percent" },
            { "kind": "dimension", "value": -1.25, "unit": "dp" }] },
        "step": { "kind": "dimension", "value": 1, "unit": "dp" } } });
    assert_eq!(
        serde_json::to_value(value(blocks[0], P::Width)).expect("json"),
        wanted
    );
    // `wide` and `wide-2` name two of the four blocks.
    let high = |block: &&Element| block.style.iter().any(|one| one.property == P::Height);
    let high: Vec<bool> = blocks.iter().map(high).collect();
    assert_eq!(high, [true, false, true, false]);
}

#[test]
fn marks_count_from_one_without_a_hole() {
    let model = marked(json!({ "mark-after-2": 0.5 }), &[]);
    assert_eq!(
        (all(&model, "mark").len(), all(&model, "none").len()),
        (0, 1)
    );
}

#[test]
fn the_editor_of_a_color_chooser_shows_where_the_color_lies() {
    let chooser = json!({ "kind": "color-picker", "look": "adwaita", "variant": "editor" });
    let accent = json!([{ "property": "accentColor", "value": { "kind": "color", "value": "#123456" },
        "from": { "syntax": "inline", "text": "app", "location": location() } }]);
    let draw = |style| {
        let mut model = model(chooser.clone(), &[], style);
        expand(&mut model, ColorScheme::Light).expect("the editor is drawn");
        model
    };
    let model = draw(accent);
    // The plane has the purest color of the same hue, and its lines cross at the color.
    assert_eq!(paint(all(&model, "plane")[0]), "#0080ff");
    let at = |name, property| value(all(&model, name)[0], property).clone();
    let dp = |value| V::Length {
        value,
        unit: LengthUnit::Dp,
    };
    assert_eq!(at("across", P::Top), dp(62.0));
    assert_eq!(at("down", P::Left), dp(101.0));
    let entry = serde_json::to_string(all(&model, "entry")[0]).expect("json");
    assert!(
        entry.contains(r##""parts":[{"kind":"literal","value":"#123456"}]"##),
        "{entry}"
    );
    // Without a color there is none to point at.
    let empty = draw(json!([]));
    assert_eq!(
        (all(&empty, "across").len(), all(&empty, "knob").len()),
        (0, 0)
    );
}

#[test]
fn a_well_shows_black_and_white_only_under_a_color_that_lets_something_through() {
    for (chosen, under) in [("#123456", 0), ("#123456ff", 0), ("#12345680", 1)] {
        let accent = json!([{ "property": "accentColor", "value": { "kind": "color", "value": chosen },
            "from": { "syntax": "inline", "text": "app", "location": location() } }]);
        let well = json!({ "kind": "color-button", "look": "appkit" });
        let mut model = model(well, &[], accent);
        expand(&mut model, ColorScheme::Light).expect("the well is drawn");
        assert_eq!(all(&model, "under").len(), under, "{chosen}");
    }
}

/// The color panel of macOS with the color that the app gives it, if it gives one: the sides that
/// hold the cross of the wheel, how the cross mixes, and whether the panel says `share`.
fn color_panel(color: Option<&str>, share: &str) -> ([bool; 4], String, bool) {
    let own = color.map(|color| {
        json!({ "property": "accentColor", "value": { "kind": "color", "value": color },
                "from": { "syntax": "inline", "text": "app", "location": location() } })
    });
    let control = json!({ "kind": "color-picker", "look": "appkit" });
    let mut panel = model(control, &[], json!(own.into_iter().collect::<Vec<_>>()));
    expand(&mut panel, ColorScheme::Light).expect("the panel is drawn");
    let cross = all(&panel, "cross")[0];
    let holds = [P::Left, P::Right, P::Top, P::Bottom]
        .map(|side| cross.style.iter().any(|one| one.property == side));
    let V::Keyword { value: blend } = value(cross, P::BlendMode) else {
        panic!("the cross mixes");
    };
    let words = serde_json::to_string(all(&panel, "share")[0]).expect("json");
    (holds, blend.clone(), words.contains(&format!("{share:?}")))
}

#[test]
fn a_color_panel_shows_the_opacity_and_the_place_of_its_color() {
    let darker = |sides| (sides, "plus-darker".to_owned(), true);
    // Red lies at the right end, and its cross is cut toward the middle from the left.
    let red = color_panel(Some("#ff0000"), "100%");
    assert_eq!(red, darker([true, false, true, false]));
    // Cyan lies at the left end.
    let cyan = color_panel(Some("#00ffff80"), "50%");
    assert_eq!(cyan, darker([false, true, true, false]));
    // On the dark half of the brightness the cross is light.
    assert_eq!(color_panel(Some("#400000"), "100%").1, "plus-lighter");
    // A new panel has white, in the middle.
    let new = color_panel(None, "100%");
    assert_eq!(new, darker([true, false, true, false]));
}

#[test]
fn a_look_counts_a_part_of_the_range_and_draws_a_square_end() {
    let look = json!({
        "schemaVersion": 1, "look": "test", "system": "none", "base": {},
        "sources": { "own": "this test" }, "colors": {},
        "controls": { "slider": { "source": "own", "root": {
            "name": "root",
            "parts": [
                { "name": "before", "style": { "width": { "times": "whole-start", "by": 100 } } },
                { "name": "after", "style": { "width": { "times": "start-rest", "by": 100 } } },
                { "name": "ring", "arc": { "size": 40, "stroke": 4, "square": true, "from": 0, "to": 0.5 } },
            ],
        } } },
    });
    let looks = Looks::parse(&[&look.to_string()]).expect("a look");
    let width = |start: f64, name: &str| {
        let control = json!({ "kind": "slider", "look": "test", "numbers": { "start": start, "minimum": 0, "maximum": 8 } });
        let mut model = model(control, &[], json!([]));
        expand_with(&mut model, &looks, ColorScheme::Light).expect("the slider is drawn");
        let ring = json!(all(&model, "ring")[0]).to_string();
        assert!(ring.contains(r#""square""#), "{ring}");
        match value(all(&model, name)[0], P::Width) {
            V::Length { value, .. } => *value,
            other => panic!("{other:?} is no length"),
        }
    };
    assert_eq!((width(2.0, "before"), width(2.0, "after")), (400.0, 75.0));
    // None of the range never fits into it.
    assert_eq!((width(0.0, "before"), width(0.0, "after")), (0.0, 100.0));
}

/// A look asks whether the app gives a style, and takes a color of the app as thin as it wants.
#[test]
fn a_look_follows_the_styles_that_the_app_gives() {
    let look = json!({
        "schemaVersion": 1, "look": "test", "system": "none", "base": {},
        "sources": { "own": "this test" }, "colors": {},
        "controls": { "switch": { "source": "own", "root": { "name": "root", "parts": [
            { "name": "track", "style": { "background": { "author": "controlTrackColor", "else": "#112233", "opacity": 0.5 } } },
            { "name": "any", "only": ["given:controlTrackColor"] },
            { "name": "whole", "only": ["!given:trackGap=none"] },
        ] } } },
    });
    let looks = Looks::parse(&[&look.to_string()]).expect("a look");
    let drawn = |style: Value| {
        let mut model = model(json!({ "kind": "switch", "look": "test" }), &[], style);
        expand_with(&mut model, &looks, ColorScheme::Light).expect("the switch is drawn");
        let track = serde_json::to_value(value(all(&model, "track")[0], P::Background));
        let color = track.expect("json")["value"].clone();
        (color, all(&model, "any").len(), all(&model, "whole").len())
    };
    let given = |property: &str, value: Value| json!([{ "property": property, "value": value, "from": { "syntax": "inline", "text": "a", "location": location() } }]);
    assert_eq!(drawn(json!([])), (json!("#112233"), 0, 1));
    let color = given(
        "controlTrackColor",
        json!({ "kind": "color", "value": "#ff0000" }),
    );
    assert_eq!(drawn(color), (json!("#ff000080"), 1, 1));
    let gap = given("trackGap", json!({ "kind": "keyword", "value": "none" }));
    assert_eq!(drawn(gap), (json!("#112233"), 0, 0));
}
