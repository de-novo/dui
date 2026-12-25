//! The style that an app gives single parts of a control.

use super::super::parts::PartNames;
use super::*;

fn app(property: &str, value: Value) -> Value {
    json!({ "property": property, "value": value,
        "from": { "syntax": "inline", "text": "app", "location": location() } })
}

fn color(property: &str, value: &str) -> Value {
    app(property, json!({ "kind": "color", "value": value }))
}

fn dp(property: &str, value: f64) -> Value {
    app(
        property,
        json!({ "kind": "length", "value": value, "unit": "dp" }),
    )
}

fn said(part: &str, state: &[&str], style: Value) -> Value {
    let mut said = json!({ "part": part, "style": style });
    if !state.is_empty() {
        said["state"] = json!(state);
    }
    said
}

fn slider(state: &[&str], parts: Value) -> SourceModel {
    let control = json!({ "kind": "slider", "look": "flutter", "state": state,
        "numbers": { "value": 0.25 }, "parts": parts });
    drawn(control, &[])
}

/// What is open, but for the colors that a look takes from the one it extends.
fn open(model: &SourceModel) -> Vec<&str> {
    let control = root(model).control.as_ref().expect("a control");
    let open = control.open.as_deref().expect("it is drawn");
    let own = open.iter().filter(|one| !one.contains(" comes from the "));
    own.map(String::as_str).collect()
}

fn drawn_in(element: &Element, property: P) -> &str {
    match value(element, property) {
        V::Color { value, .. } => value,
        other => panic!("{property:?} is {other:?}"),
    }
}

#[test]
fn a_part_takes_the_style_of_the_app_after_that_of_the_look() {
    let red = json!([said("thumb", &[], json!([color("background", "#ff0000")]))]);
    let model = slider(&[], red);
    assert_eq!(paint(part(root(&model), "handle")), "#ff0000");
    assert_eq!(paint(part(root(&model), "active")), "#6750a4");
    assert!(open(&model).is_empty(), "{:?}", open(&model));
}

/// Look, then the theme of the app, then its style for the whole control, then the part.
#[test]
fn what_the_app_says_of_a_part_is_the_strongest() {
    let thumb = |control: Value, style: Value| {
        let mut model = model(control, &[], style);
        expand(&mut model, ColorScheme::Light).expect("the slider is drawn");
        paint(part(root(&model), "handle")).to_owned()
    };
    let mut control = json!({ "kind": "slider", "look": "flutter", "numbers": { "value": 0.25 } });
    assert_eq!(thumb(control.clone(), json!([])), "#6750a4");
    control["colors"] = json!({ "primary": { "light": "#00aa00" } });
    assert_eq!(thumb(control.clone(), json!([])), "#00aa00");
    let whole = json!([color("controlThumbColor", "#0000ff")]);
    assert_eq!(thumb(control.clone(), whole.clone()), "#0000ff");
    control["parts"] = json!([said("thumb", &[], json!([color("background", "#ff0000")]))]);
    assert_eq!(thumb(control, whole), "#ff0000");
}

fn switch_with(look: &str, style: Value, parts: Value) -> SourceModel {
    let control = json!({ "kind": "switch", "look": look, "state": ["checked"], "parts": parts });
    let mut model = model(control, &[], style);
    expand(&mut model, ColorScheme::Light).expect("the switch is drawn");
    validate(&model).expect("the switch and its parts are valid");
    model
}

/// The iPhone and Catalyst hosts both leave the knob white in control-switch-thumb.
/// A style for the part itself is distinct from the tint of the whole switch.
#[test]
fn a_switch_keeps_only_the_fill_its_look_reserves() {
    let blue = color("controlThumbColor", "#0060e0ff");
    let green = color("controlTrackColor", "#208040ff");
    let plain = switch_with("uikit", json!([]), json!([]));
    let tinted = switch_with("uikit", json!([blue]), json!([]));
    let knob = |model: &SourceModel| paint(part(root(model), "knob")).to_owned();
    let track = |model: &SourceModel| paint(part(root(model), "track")).to_owned();
    assert_eq!(knob(&plain), "#ffffff");
    assert_eq!(knob(&tinted), knob(&plain));
    assert_eq!(track(&tinted), track(&plain));
    assert_eq!(drawn_in(root(&tinted), P::ControlThumbColor), "#0060e0ff");

    let both = json!([blue, green]);
    let separate = switch_with("uikit", both.clone(), json!([]));
    assert_eq!(track(&separate), "#208040ff");
    assert_eq!(knob(&separate), knob(&plain));
    let red = said("thumb", &[], json!([color("background", "#c04020ff")]));
    let explicit = switch_with("uikit", both, json!([red]));
    assert_eq!(knob(&explicit), "#c04020ff");
    assert_eq!(track(&explicit), track(&separate));
}

#[test]
fn switch_tints_still_reach_other_looks_and_slider_thumbs() {
    let blue = json!([color("controlThumbColor", "#0060e0ff")]);
    // A look that reads the tint directly, and two that use the part fallback.
    for (look, name) in [
        ("android-views", "thumb"),
        ("appkit", "knob"),
        ("flutter", "handle"),
    ] {
        let plain = switch_with(look, json!([]), json!([]));
        let tinted = switch_with(look, blue.clone(), json!([]));
        assert_ne!(paint(part(root(&plain), name)), "#0060e0ff");
        assert_eq!(paint(part(root(&tinted), name)), "#0060e0ff", "{look}");
        assert_eq!(
            paint(part(root(&tinted), "track")),
            paint(part(root(&plain), "track"))
        );
    }
    let control = json!({ "kind": "slider", "look": "uikit", "numbers": { "value": 0.4 } });
    let mut slider = model(control, &[], blue);
    expand(&mut slider, ColorScheme::Light).expect("the slider is drawn");
    assert_eq!(paint(part(root(&slider), "thumb")), "#0060e0ff");
}

#[test]
fn a_style_for_a_state_counts_in_that_state_and_a_later_one_wins() {
    let parts = json!([
        said("thumb", &[], json!([color("background", "#ff0000")])),
        said(
            "thumb",
            &["disabled"],
            json!([color("background", "#00ff00")])
        ),
        said(
            "thumb",
            &["disabled", "focused"],
            json!([color("background", "#0000ff")])
        ),
    ]);
    let thumb =
        |state: &[&str]| paint(part(root(&slider(state, parts.clone())), "handle")).to_owned();
    assert_eq!(thumb(&[]), "#ff0000");
    assert_eq!(thumb(&["disabled"]), "#00ff00");
    assert_eq!(thumb(&["disabled", "focused"]), "#0000ff");
    assert_eq!(thumb(&["focused"]), "#ff0000");
}

#[test]
fn a_tick_is_told_from_one_that_the_value_has_passed() {
    let parts = json!([
        said("tick", &[], json!([color("background", "#ff0000")])),
        said("active-tick", &[], json!([color("background", "#00ff00")])),
    ]);
    let control = json!({ "kind": "slider", "look": "flutter", "parts": parts,
        "numbers": { "value": 0.5, "steps": 3 } });
    let model = drawn(control, &[]);
    let mut ticks = Vec::new();
    named(root(&model), "tick", &mut ticks);
    named(root(&model), "from", &mut ticks);
    named(root(&model), "to", &mut ticks);
    let mut paints: Vec<_> = ticks.into_iter().map(paint).collect();
    paints.sort_unstable();
    assert_eq!(
        paints,
        ["#00ff00", "#00ff00", "#00ff00", "#ff0000", "#ff0000"]
    );
}

#[test]
fn a_part_that_the_look_does_not_draw_is_reported() {
    let model = slider(
        &[],
        json!([
            said("avatar", &[], json!([color("background", "#ff0000")])),
            said("knob", &[], json!([color("background", "#ff0000")])),
            said(
                "thumb",
                &[],
                json!([dp("width", 40.0), color("color", "#ff0000")])
            ),
            said("thumb", &["disabled"], json!([dp("height", 40.0)])),
        ]),
    );
    assert_eq!(
        open(&model),
        [
            "The look does not show the avatar of a slider as a part of its own",
            "The look has no way to give the thumb of a slider another color",
            "The look has no way to give the thumb of a slider another width",
            "knob is not a name of a part of a control",
        ]
    );
    // It keeps the size of the look, because its place depends on it.
    let plain = slider(&[], json!([]));
    assert_eq!(
        size(part(root(&model), "handle")),
        size(part(root(&plain), "handle"))
    );
}

#[test]
fn the_fill_of_a_ring_is_the_color_of_its_line() {
    let control = json!({ "kind": "radio-button", "look": "flutter", "state": ["checked"],
        "parts": [said("mark", &["checked"], json!([color("background", "#ff0000")]))] });
    let model = drawn(control, &[]);
    let ring = part(root(&model), "ring");
    assert_eq!(drawn_in(ring, P::BorderTopColor), "#ff0000");
    assert!(ring.style.iter().all(|one| one.property != P::Background));
    assert_eq!(paint(part(root(&model), "dot")), "#ff0000");
}

#[test]
fn the_fill_of_an_arc_is_its_ink() {
    let ring = |parts: Value| {
        drawn(
            json!({ "kind": "progress-ring", "look": "flutter", "numbers": { "value": 0.25 }, "parts": parts }),
            &[],
        )
    };
    let red = json!([color("background", "#ff0000")]);
    let model = ring(json!([said("active-track", &[], red.clone())]));
    assert_eq!(
        drawn_in(part(root(&model), "indicator"), P::Color),
        "#ff0000"
    );
    assert!(open(&model).is_empty(), "{:?}", open(&model));
    // The ring of 2023 has a track for an app that gives it a color only.
    let mut tracks = Vec::new();
    named(root(&model), "track", &mut tracks);
    assert!(tracks.is_empty());
    let model = ring(json!([said("track", &[], red)]));
    assert_eq!(drawn_in(part(root(&model), "track"), P::Color), "#ff0000");
    assert!(open(&model).is_empty(), "{:?}", open(&model));
}

/// Flutter's `trackOutlineColor` and `trackOutlineWidth`.
#[test]
fn an_outline_takes_the_place_of_the_edge_that_the_look_draws() {
    let switch = |style: Value| {
        drawn(
            json!({ "kind": "switch", "look": "flutter", "parts": [said("track", &[], style)] }),
            &[],
        )
    };
    let solid = app(
        "outlineStyle",
        json!({ "kind": "keyword", "value": "solid" }),
    );
    let colored = switch(json!([color("outlineColor", "#ff0000"), solid]));
    let track = part(root(&colored), "track");
    assert_eq!(drawn_in(track, P::BorderLeftColor), "#ff0000");
    assert!(
        track
            .style
            .iter()
            .all(|one| one.property != P::OutlineColor)
    );

    let wide = switch(json!([
        color("outlineColor", "#ff0000"),
        dp("outlineWidth", 4.0)
    ]));
    let track = part(root(&wide), "track");
    assert_eq!(drawn_in(track, P::BorderLeftColor), "#00000000");
    assert_eq!(drawn_in(track, P::OutlineColor), "#ff0000");
    let inside = V::Length {
        value: -4.0,
        unit: LengthUnit::Dp,
    };
    assert_eq!(value(track, P::OutlineOffset), &inside);
    // Its own width stays, so that the thumb does not move.
    let two = V::Length {
        value: 2.0,
        unit: LengthUnit::Dp,
    };
    assert_eq!(value(track, P::BorderTopWidth), &two);
}

/// The title of an expansion tile is that of the row it is made of, and the label of a row of
/// destinations that of each destination, unless the app says something of one itself.
#[test]
fn a_part_of_a_control_inside_gets_its_style_from_the_one_around() {
    let control = json!({ "kind": "expander", "look": "flutter",
        "parts": [said("title", &[], json!([color("color", "#ff0000")]))] });
    let model = drawn(control, &["title"]);
    assert_eq!(drawn_in(part(root(&model), "title"), P::Color), "#ff0000");
    assert!(open(&model).iter().all(|one| !one.contains("title")));

    let item = |id: &str, own: Value| {
        json!({ "kind": "element", "id": id, "tag": "Item", "location": location(),
            "control": { "kind": "tab-bar-item", "look": "flutter", "slots": { "label": [format!("{id}-label")] },
                "state": if id == "one" { json!(["selected"]) } else { json!([]) }, "parts": own },
            "children": [{ "kind": "text", "id": format!("{id}-label"), "location": location(),
                "parts": [{ "kind": "literal", "value": id }] }] })
    };
    let mut bar = model_of_bar(json!([
        said("label", &["selected"], json!([color("color", "#ff0000")])),
        said("label", &[], json!([dp("letterSpacing", 2.0)])),
    ]));
    let Node::Element(row) = &mut bar.components[0].root else {
        panic!("the bar is an element");
    };
    let blue = json!([said("label", &[], json!([color("color", "#0000ff")]))]);
    row.children = serde_json::from_value(json!([
        item("one", json!([])),
        item("two", json!([])),
        item("three", blue)
    ]))
    .expect("three items");
    expand(&mut bar, ColorScheme::Light).expect("the bar is drawn");
    let mut labels = Vec::new();
    named(root(&bar), "label", &mut labels);
    let colors: Vec<_> = labels.iter().map(|one| drawn_in(one, P::Color)).collect();
    assert_eq!(colors[0], "#ff0000");
    assert!(!["#ff0000", "#0000ff"].contains(&colors[1]), "{colors:?}");
    assert_eq!(colors[2], "#0000ff");
    assert!(
        labels
            .iter()
            .all(|one| one.style.iter().any(|one| one.property == P::LetterSpacing))
    );
}

fn model_of_bar(parts: Value) -> SourceModel {
    model(
        json!({ "kind": "tab-bar", "look": "flutter", "parts": parts }),
        &[],
        json!([]),
    )
}

/// The pill of a chosen row of a drawer is the row itself.
#[test]
fn a_part_can_be_the_box_of_the_control() {
    let row = |state: Value| {
        let parts = json!([said(
            "indicator",
            &[],
            json!([color("background", "#ff0000")])
        )]);
        json!({ "kind": "navigation-drawer-item", "look": "flutter", "state": state, "parts": parts })
    };
    assert_eq!(
        paint(root(&drawn(row(json!(["selected"])), &[]))),
        "#ff0000"
    );
    let other = drawn(row(json!([])), &[]);
    assert!(
        root(&other)
            .style
            .iter()
            .all(|one| one.property != P::Background)
    );
}

#[test]
fn a_part_has_a_name_and_a_style() {
    for wrong in [
        said("Thumb", &[], json!([color("background", "#ff0000")])),
        said("thumb", &[], json!([])),
        said("thumb", &[], json!([color("width", "#ff0000")])),
    ] {
        let mut model = model_of_bar(json!([]));
        let Node::Element(root) = &mut model.components[0].root else {
            panic!("the root is an element");
        };
        root.control.as_mut().expect("a control").parts =
            serde_json::from_value(json!([wrong])).expect("the shape is right");
        assert!(validate(&model).is_err(), "{wrong}");
    }
}

/// All names of the parts of a part tree, and those that stand for a control.
fn part_names<'a>(part: &'a Part, found: &mut BTreeMap<&'a str, bool>) {
    if let Some(name) = &part.name {
        *found.entry(name).or_default() |= part.control.is_some();
    }
    for inner in &part.parts {
        part_names(inner, found);
    }
}

#[test]
fn every_kept_fill_names_a_real_fallback_in_that_look() {
    let names = PartNames::built_in().expect("the table is valid");
    let looks = Looks::built_in().expect("the looks are valid");
    let applies = |look: &str, kind: &str, property: &str| {
        let Some(part) = names.fills.get(property) else {
            return false;
        };
        let Some(control) = looks
            .tables
            .get(look)
            .and_then(|table| table.controls.get(kind))
        else {
            return false;
        };
        let mut found = BTreeMap::new();
        part_names(&control.root, &mut found);
        names
            .places(look, kind, part)
            .any(|place| found.contains_key(place.name.as_str()))
    };
    for kept in &names.keep_look_fill {
        assert!(applies(&kept.look, &kept.kind, &kept.property), "{kept:?}");
    }
    assert!(!applies("uikt", "switch", "controlThumbColor"));
    assert!(!applies("uikit", "swtich", "controlThumbColor"));
    assert!(!applies("uikit", "switch", "controlThumColor"));
}

#[test]
fn every_place_of_a_part_is_in_the_looks_that_the_table_says() {
    let names = PartNames::built_in().expect("the table is valid");
    let looks = Looks::built_in().expect("the looks are valid");
    let mut wrong = Vec::new();
    let mut used = BTreeSet::new();
    for (kind, parts) in &names.kinds {
        let trees: BTreeMap<&str, BTreeMap<&str, bool>> = LOOKS
            .iter()
            .filter_map(|look| {
                let mut found = BTreeMap::new();
                part_names(&looks.tables[*look].controls.get(kind)?.root, &mut found);
                Some((*look, found))
            })
            .collect();
        for (part, places) in parts {
            used.insert(part);
            for place in places {
                let at = format!("{kind} {part} {}", place.name);
                if let Some(inside) = place.name.strip_prefix("content:") {
                    let gives = place.gives.as_ref();
                    if !gives.is_some_and(|gives| {
                        names
                            .kinds
                            .get(inside)
                            .is_some_and(|parts| parts.contains_key(gives))
                    }) {
                        wrong.push(format!("{at} gives nothing"));
                    }
                } else if place.looks.is_empty() {
                    if !trees
                        .values()
                        .any(|tree| tree.contains_key(place.name.as_str()))
                    {
                        wrong.push(format!("{at} is in no look"));
                    }
                } else {
                    for look in &place.looks {
                        match trees
                            .get(look.as_str())
                            .and_then(|tree| tree.get(place.name.as_str()))
                        {
                            None => wrong.push(format!("{at} is not in {look}")),
                            Some(is_control) if place.gives.is_some() && !is_control => {
                                wrong.push(format!("{at} is no control in {look}"));
                            }
                            Some(_) => {}
                        }
                    }
                }
            }
        }
    }
    let described: BTreeSet<_> = names.parts.keys().collect();
    wrong.extend(
        used.symmetric_difference(&described)
            .map(|name| format!("{name} is unused or not described")),
    );
    wrong.extend(
        names
            .fills
            .values()
            .filter(|part| !described.contains(part))
            .cloned(),
    );
    assert!(wrong.is_empty(), "{wrong:#?}");
}

fn length(element: &Element, property: P) -> f64 {
    match value(element, property) {
        V::Length { value, .. } => *value,
        other => panic!("{property:?} is {other:?}"),
    }
}

/// Flutter's line height is a multiple of the size of the text, and that of Compose a size of its own.
#[test]
fn a_larger_text_has_higher_lines_where_they_follow_its_size() {
    let line = |look: &str, style: Value| {
        let control = json!({ "kind": "chip", "look": look, "slots": { "label": ["label"] },
            "parts": [said("label", &[], style)] });
        let model = drawn(control, &["label"]);
        length(part(root(&model), "label"), P::LineHeight)
    };
    let large = || json!([dp("fontSize", 21.0)]);
    assert_eq!(line("flutter", large()), 30.0);
    assert_eq!(line("compose", large()), 20.0);
    let both = json!([dp("fontSize", 21.0), dp("lineHeight", 22.0)]);
    assert_eq!(line("flutter", both), 22.0);
}

/// The edge of a switch or a checkbox that is on shows nothing of its own.
#[test]
fn a_filled_control_of_flutter_has_no_edge_in_another_color() {
    for (kind, name, given) in [("switch", "track", "track"), ("checkbox", "box", "box")] {
        let control = json!({ "kind": kind, "look": "flutter", "state": ["checked"],
            "parts": [said(given, &[], json!([color("background", "#ff0000")]))] });
        let model = drawn(control, &[]);
        let edge = part(root(&model), name);
        assert_eq!(drawn_in(edge, P::BorderTopColor), "#00000000", "{kind}");
    }
}

/// A divider of Flutter is a line in the middle of its space.
#[test]
fn a_divider_of_flutter_stands_in_its_space() {
    for (variant, along, across) in [
        (None, P::Width, P::Height),
        (Some("vertical"), P::Height, P::Width),
    ] {
        let control = json!({ "kind": "divider", "look": "flutter", "variant": variant });
        let model = drawn(control, &[]);
        assert_eq!(length(root(&model), across), 16.0);
        assert!(matches!(value(root(&model), along), V::Keyword { value } if value == "fill"));
        assert_eq!(length(part(root(&model), "line"), across), 1.0);
    }
}

#[test]
fn a_radio_button_of_flutter_is_smaller_than_that_of_the_material_look() {
    let sides = |look: &str| {
        let model = drawn(
            json!({ "kind": "radio-button", "look": look, "state": ["checked"] }),
            &[],
        );
        ["ring", "dot"].map(|name| length(part(root(&model), name), P::Width))
    };
    assert_eq!(sides("flutter"), [18.0, 9.0]);
    assert_eq!(sides("material3"), [20.0, 10.0]);
}

/// A person who points at a switch or a segment sees a veil, in the color that the app gives it.
#[test]
fn a_switch_and_a_segment_of_flutter_show_a_veil_under_a_pointer() {
    let veil = said(
        "state-layer",
        &["hovered"],
        json!([color("background", "#ff0000")]),
    );
    for (kind, variant) in [("switch", ""), ("segment", ""), ("segment", "toggle")] {
        let mut control = json!({ "kind": kind, "look": "flutter", "state": ["hovered"] });
        if !variant.is_empty() {
            control["variant"] = json!(variant);
        }
        let own = drawn(control.clone(), &[]);
        assert!(
            paint(part(root(&own), "hover")).starts_with("#1d1b20"),
            "{kind}"
        );
        control["parts"] = json!([veil]);
        let dressed = drawn(control, &[]);
        assert_eq!(paint(part(root(&dressed), "hover")), "#ff0000", "{kind}");
    }
}

/// The boxes beside the label of a chip are as wide and as high as its lines, also when the app
/// gives the label another size.
#[test]
fn the_boxes_beside_the_label_of_a_chip_have_the_size_of_its_lines() {
    let chip = |parts: Value| {
        let control = json!({ "kind": "chip", "look": "flutter", "state": ["selected"],
            "variant": "filter", "parts": parts });
        let model = drawn(control, &["label"]);
        let check = part(root(&model), "check").clone();
        let is_a_line = |property| matches!(value(&check, property), V::Length { value: 1.0, unit } if *unit == LengthUnit::Lh);
        assert!(
            is_a_line(P::Width) && is_a_line(P::Height),
            "{:?}",
            check.style
        );
        let lines = check
            .style
            .iter()
            .rfind(|one| one.property == P::LineHeight);
        match lines.map(|one| &one.value) {
            Some(V::Length { value, .. }) => *value,
            other => panic!("{other:?}"),
        }
    };
    assert_eq!(chip(json!([])), 20.0);
    let large = said(
        "label",
        &[],
        json!([dp("fontSize", 28.0), color("color", "#ff0000")]),
    );
    assert_eq!(chip(json!([large])), 40.0);
}
