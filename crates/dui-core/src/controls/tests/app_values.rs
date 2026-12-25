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
                             "top": { "times": "each", "by": 100, "most": 99 },
                             "bottom": { "times": "each", "by": 100, "least": 10 } },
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
    assert_eq!(places(P::Bottom), [10.0, 36.6667, 100.0]);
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

#[test]
fn one_of_several_conditions_is_enough() {
    let look = json!({
        "schemaVersion": 1, "look": "test", "system": "none", "base": {},
        "sources": { "own": "this test" }, "colors": {},
        "controls": { "text-field": { "source": "own", "root": { "name": "root", "parts": [
            { "name": "small", "only": ["focused or slot:text or is:raised=1", "!disabled"] },
            { "name": "large", "only": ["!focused or disabled"] },
        ] } } },
    });
    let looks = Looks::parse(&[&look.to_string()]).expect("a look");
    let parts = |state: Value, slots: &[&str], numbers: Value| {
        let control =
            json!({ "kind": "text-field", "look": "test", "state": state, "numbers": numbers });
        let mut model = model(control, slots, json!([]));
        expand_with(&mut model, &looks, ColorScheme::Light).expect("the field is drawn");
        ["small", "large"].map(|name| all(&model, name).len())
    };
    assert_eq!(parts(json!([]), &[], json!({})), [0, 1]);
    assert_eq!(parts(json!(["focused"]), &[], json!({})), [1, 0]);
    assert_eq!(parts(json!([]), &["text"], json!({})), [1, 1]);
    assert_eq!(parts(json!([]), &[], json!({ "raised": 1 })), [1, 1]);
    assert_eq!(
        parts(json!(["disabled", "focused"]), &[], json!({})),
        [0, 1]
    );
}

#[test]
fn content_that_a_look_hides_in_this_state_does_not_show_elsewhere() {
    let look = json!({
        "schemaVersion": 1, "look": "test", "system": "none", "base": {},
        "sources": { "own": "this test" }, "colors": {},
        "controls": { "text-field": { "source": "own", "root": { "name": "root", "parts": [
            { "name": "hint", "only": ["focused"], "slot": "placeholder" },
        ] } } },
    });
    let looks = Looks::parse(&[&look.to_string()]).expect("a look");
    let drawn = |state: Value| {
        let control = json!({ "kind": "text-field", "look": "test", "state": state });
        let mut model = model(control, &["placeholder", "unknown"], json!([]));
        expand_with(&mut model, &looks, ColorScheme::Light).expect("the field is drawn");
        model
    };
    let hidden = |model: &SourceModel| -> Vec<bool> {
        let none = V::Keyword {
            value: "none".to_owned(),
        };
        let shows_nothing =
            |one: &StyleDeclaration| one.property == P::Display && one.value == none;
        let of = |node: &Node| matches!(node, Node::Element(element) if element.style.iter().any(shows_nothing));
        root(model).children.iter().map(of).collect()
    };
    // The hint is in the model, but no picture shows it. A slot no part ever draws stays visible.
    assert_eq!(hidden(&drawn(json!([]))), [true, false]);
    assert_eq!(hidden(&drawn(json!(["focused"]))), [false, false]);
}

#[test]
fn items_that_one_row_leaves_out_stay_for_the_other_row() {
    let row = |name: &str, only: &str| {
        json!({
            "name": name, "repeat": "slot:content", "slot": "item", "only": [only],
            "style": { "height": if name == "wide" { 40 } else { 20 } },
        })
    };
    let look = json!({
        "schemaVersion": 1, "look": "test", "system": "none", "base": {},
        "sources": { "own": "this test" }, "colors": {},
        "controls": { "text-field": { "source": "own", "root": { "name": "root", "parts": [
            row("wide", "focused"), row("small", "!focused"),
        ] } } },
    });
    let looks = Looks::parse(&[&look.to_string()]).expect("a look");
    let rows = |state: Value| {
        let control = json!({ "kind": "text-field", "look": "test", "state": state });
        let mut model = model(control, &["content"], json!([]));
        expand_with(&mut model, &looks, ColorScheme::Light).expect("the field is drawn");
        let one =
            |node: &Node| matches!(node, Node::Element(element) if element.children.len() == 1);
        let ids = root(&model)
            .children
            .iter()
            .filter(|node| one(node))
            .map(|node| node.id().to_owned());
        ids.collect::<Vec<_>>()
    };
    assert_eq!(rows(json!(["focused"])).len(), 1);
    let resting = rows(json!([]));
    assert_eq!(resting.len(), 1);
    assert!(resting[0].contains("small"), "{resting:?}");
}

#[test]
fn a_gradient_follows_the_numbers_of_the_control() {
    let end = |name: &str| json!({ "value": { "times": name }, "unit": "dp" });
    let stop = |name: &str| json!({ "color": "$ink", "start": end(name), "end": end(name) });
    let look = json!({
        "schemaVersion": 1, "look": "test", "system": "none", "base": {},
        "sources": { "own": "this test" }, "colors": { "ink": { "light": "#102030", "dark": "#102030", "source": "own" } },
        "controls": { "grid-paper": { "source": "own", "defaults": { "interval": 100, "divisions": 4 },
            "root": { "name": "root", "style": { "fillLayers": { "kind": "fillLayers", "layers": [
                { "paint": { "kind": "linearGradient", "angle": 90, "stops": [
                    stop("interval/divisions"), stop("interval"),
                ] } },
            ] } } } } },
    });
    let looks = Looks::parse(&[&look.to_string()]).expect("a look");
    let ends = |numbers: Value| {
        let control = json!({ "kind": "grid-paper", "look": "test", "numbers": numbers });
        let mut model = model(control, &[], json!([]));
        expand_with(&mut model, &looks, ColorScheme::Light).expect("the paper is drawn");
        let layers = root(&model)
            .style
            .iter()
            .find(|one| one.property == P::FillLayers);
        let value = serde_json::to_value(&layers.expect("the layers").value).expect("a value");
        let stop = |at: usize| value["layers"][0]["paint"]["stops"][at]["end"]["value"].as_f64();
        (stop(0), stop(1))
    };
    assert_eq!(ends(json!({})), (Some(25.0), Some(100.0)));
    assert_eq!(
        ends(json!({ "interval": 60, "divisions": 3 })),
        (Some(20.0), Some(60.0))
    );
}

/// `View.controlSize(_:)` of SwiftUI sets the size of every control in a view.
#[test]
fn a_size_class_is_the_size_of_a_control_that_states_none() {
    let class = |value: &str| {
        json!([{ "property": "controlSize", "value": { "kind": "keyword", "value": value },
                 "from": { "syntax": "inline", "text": "own", "location": location() } }])
    };
    let taken = |look: &str, kind: &str, own: Option<&str>, value: &str| {
        let mut control = json!({ "kind": kind, "look": look });
        if let Some(own) = own {
            control["size"] = json!(own);
        }
        let mut model = model(control, &[], class(value));
        expand(&mut model, ColorScheme::Light).expect("the control is drawn");
        root(&model)
            .control
            .as_ref()
            .and_then(|one| one.size.clone())
    };
    assert_eq!(
        taken("appkit", "switch", None, "mini").as_deref(),
        Some("mini")
    );
    assert_eq!(
        taken("appkit", "switch", Some("large"), "mini").as_deref(),
        Some("large")
    );
    // UIKit has a button of a middle size and no size of a switch.
    assert_eq!(
        taken("uikit", "button", None, "regular").as_deref(),
        Some("medium")
    );
    assert_eq!(
        taken("uikit", "button", None, "extra-large").as_deref(),
        Some("large")
    );
    assert_eq!(taken("uikit", "switch", None, "large"), None);
    assert_eq!(taken("appkit", "switch", None, "auto"), None);
}

/// `NSSlider.numberOfTickMarks` is a style, and the looks count the marks of the control.
#[test]
fn the_tick_marks_of_a_style_are_those_of_a_control_that_states_none() {
    let marks = |value: f64| {
        json!([{ "property": "tickMarks", "value": { "kind": "number", "value": value },
                 "from": { "syntax": "inline", "text": "own", "location": location() } }])
    };
    let taken = |look: &str, numbers: Value, style: Value| {
        let control = json!({ "kind": "slider", "look": look, "numbers": numbers });
        let mut model = model(control, &[], style);
        expand(&mut model, ColorScheme::Light).expect("the control is drawn");
        let control = root(&model).control.clone().expect("a control");
        (
            control.numbers.get("tickMarks").copied(),
            control.variant.clone(),
        )
    };
    let ticks = Some("ticks".to_owned());
    assert_eq!(taken("appkit", json!({}), marks(5.0)), (Some(5.0), ticks));
    assert_eq!(taken("uikit", json!({}), marks(3.0)), (Some(3.0), None));
    assert_eq!(taken("appkit", json!({}), marks(0.0)), (None, None));
    let own = json!({ "tickMarks": 2 });
    assert_eq!(taken("uikit", own, marks(3.0)), (Some(2.0), None));
}

/// `UISlider.TrackConfiguration.ticks` says where the marks stand: a look has them as numbers in
/// the range of the control.
#[test]
fn the_places_of_marks_are_numbers_in_the_range_of_the_control() {
    let taken = |numbers: Value, side: &str| {
        let word = |property: &str, value: &str| {
            json!({ "property": property, "value": { "kind": "keyword", "value": value },
                    "from": { "syntax": "inline", "text": "own", "location": location() } })
        };
        let style = json!([
            word("tickMarkPositions", "\"0.25 1\""),
            word("tickMarkSide", side)
        ]);
        let control = json!({ "kind": "slider", "look": "uikit", "numbers": numbers });
        let mut model = model(control, &[], style);
        expand(&mut model, ColorScheme::Light).expect("the control is drawn");
        let numbers = root(&model).control.clone().expect("a control").numbers;
        ["mark-before-1", "mark-after-1", "mark-after-2"].map(|name| numbers.get(name).copied())
    };
    assert_eq!(taken(json!({}), "auto"), [None, Some(0.25), Some(1.0)]);
    let range = json!({ "minimum": 10, "maximum": 30 });
    assert_eq!(taken(range, "both"), [Some(15.0), Some(15.0), Some(30.0)]);
    let own = json!({ "mark-after-1": 0.5 });
    assert_eq!(taken(own, "auto"), [None, Some(0.5), None]);
}

#[test]
fn gtk_label_keeps_the_authored_cut_and_flushes_the_suffix_in_either_slot() {
    for look in ["adwaita", "gtk"] {
        for slot in ["content", "text"] {
            for (given, applied) in [
                ("start", "start-flush"),
                ("middle", "middle-flush"),
                ("end", "end"),
            ] {
                let label = json!({ "kind": "text-label", "look": look });
                let style = json!([{
                    "property": "truncationPosition", "value": keyword(given),
                    "from": { "syntax": "inline", "text": "own", "location": location() }
                }]);
                let mut model = model(label, &[slot], style);
                expand(&mut model, ColorScheme::Light).expect("draw label");
                validate(&model).expect("valid label");
                let label = root(&model);
                assert_eq!(value(label, P::TruncationPosition), &keyword(given));
                assert_eq!(
                    value(part(label, slot), P::TruncationPosition),
                    &keyword(applied)
                );
            }
        }
    }
}
