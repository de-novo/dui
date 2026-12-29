//! Appearance rules ask only for the surroundings that their value needs.
use super::*;

fn failure(reply: &V, part: &str) {
    assert!(message(reply).contains(part), "{reply}");
}
/// The model entry that a rule wrote through its `like` callback.
fn model(log: &V, index: usize) -> &V {
    &log[index][2]["model"]
}
fn like() -> V {
    returns("like", json!("written"))
}

#[test]
fn a_tint_reset_yields_to_the_surrounding_tint_only_for_a_lower_priority_source() {
    let tint = |name, widget: V| {
        call_as(
            name,
            "app-tint.tintAt",
            json!(["ios", widget, reference("around")]),
        )
    };
    let path = "SwiftUICore.View.tint(_:)";
    let rows = run(vec![
        hold("around", json!({"said":"tint","colors":{"label":{}}})),
        tint("reset", json!({"arguments":{"accentColor":null}})),
        same(reference("reset"), reference("around")),
        tint("gone", json!({"arguments":{"tint":null}})),
        tint(
            "next",
            json!({"arguments":{"tint":"#abcdef"},
                "facts":[{"path":path,"value":"#010203"},{"path":path,"value":undefined()}]}),
        ),
        same(
            reference("next.colors.label"),
            reference("around.colors.label"),
        ),
        show(reference("next.colors.tint.dark")),
    ]);
    value(&rows[1]);
    assert_eq!(rows[2], true);
    assert_eq!(value(&rows[3]), &undefined());
    value(&rows[4]);
    assert_eq!(rows[5], true);
    assert_eq!(rows[6], "#010203");
}

#[test]
fn failed_geometry_and_non_axial_gradients_do_not_ask_for_size() {
    let context = |read: V| {
        json!([{"rule":{"size":"parent","types":{"gradient":"gradient"}},
            "like":unused(),"around":unused(),"read":[read]}])
    };
    let radial = json!({"type":"gradient","arguments":{"type":"radial"}});
    let rows = run(vec![
        call(
            "appearance.appleSizeRules.ratioFrame",
            context(json!({"value":{"aspectRatio":0}})),
        ),
        call(
            "modifiers.appleMaskRules.layerMask",
            context(json!({"value":radial,"platform":"iOS"})),
        ),
        calls("unused"),
    ]);
    failure(&rows[0], "Without a ratio");
    failure(&rows[1], "no straight gradient");
    assert_eq!(rows[2], json!([]));
}

#[test]
fn cap_dimensions_are_read_in_side_order_and_an_unscaled_image_needs_none() {
    let read = |mode: &str| {
        call(
            "appearance.appleImageRules.capInsets",
            json!([{
                "rule":{"size":"size","mode":"stretch",
                    "scaling":{"near":"scale","fills":"fit","unscaled":["center"]}},
                "like":like(),"read":[{"value":{"top":1,"right":2}}],
                "given":returns("given", undefined()),
                "around":returns("around", json!({"width":10,"height":4})),
                "near":returns("near", json!(mode))
            }]),
        )
    };
    let rows = run(vec![
        read("center"),
        calls("around"),
        read("fit"),
        calls("around"),
        calls("like"),
    ]);
    assert_eq!(value(&rows[0])["gives"][0], "written");
    assert_eq!(value(&rows[2])["gives"][0], "written");
    let log = &rows[4];
    assert_eq!(list(log).len(), 2);
    assert_eq!(model(log, 0)["value"]["value"], "none");
    assert_eq!(rows[1], json!([]));
    assert_eq!(model(log, 1)["value"]["slice"]["right"]["value"], 20);
    let asked: Vec<_> = list(&rows[3]).iter().map(|args| &args[0]).collect();
    assert_eq!(asked, ["size", "size"]);
}

#[test]
fn a_framed_item_bypasses_an_invalid_grid_while_an_empty_collection_rejects_it() {
    let layout = json!({"type":"NSCollectionViewGridLayout",
        "arguments":{"minimumItemSize":[32,16]}});
    let laid_out = || {
        call(
            "collections.collectionActions.laidOut",
            json!([reference("found"), layout, {"given":{}}]),
        )
    };
    let rows = run(vec![
        hold("view", json!({"type":"Item","arguments":{"frame":[1,2]}})),
        hold("found", json!({"style":[],"children":[]})),
        laid_out(),
        // Add the view to the same list that the first call saw.
        call(
            "rich-text.textPorts.push",
            json!([reference("found.children"), [reference("view")]]),
        ),
        laid_out(),
        same(reference("found.children.0"), reference("view")),
        show(reference("found.style")),
    ]);
    assert_eq!(value(&rows[2]), false);
    assert_eq!(value(&rows[3]), 1);
    assert_eq!(value(&rows[4]), &undefined());
    assert_eq!(rows[5], true);
    assert_eq!(rows[6], json!([]));
}

#[test]
fn picture_admission_validates_the_whole_list_before_recursively_reading_the_first() {
    let first = |pictures: V, context: V| {
        call(
            "content-actions.ACTIONS.firstPicture",
            json!([reference("found"), pictures, context]),
        )
    };
    let view = json!({"type":"Image"});
    let rows = run(vec![
        hold("found", json!({"style":[],"unresolved":[]})),
        first(json!([view, {}]), json!({"read":unused()})),
        calls("unused"),
        hold("style", json!(["color", {}])),
        first(
            json!([null, view]),
            json!({"rule":{"asIcon":true},"read":returns("read", json!({
                "style":[["fontSize",10], reference("style")],
                "image":"icon","unresolved":["width"]
            }))}),
        ),
        same(reference("found.style.0"), reference("style")),
        show(reference("found.unresolved")),
    ]);
    assert_eq!(value(&rows[1]), false);
    assert_eq!(rows[2], json!([]));
    value(&rows[4]);
    assert_eq!(rows[5], true);
    assert_eq!(rows[6], json!(["width"]));
}

#[test]
fn absent_null_and_explicitly_undefined_members_survive_the_observation_boundary() {
    let width = |held: V| {
        call(
            "appearance.appleSizeRules.buttonWidth",
            json!([{"rule":{},"read":[{"value":held}],"like":unused()}]),
        )
    };
    let rows = run(vec![
        width(undefined()),
        width(V::Null),
        call(
            "appearance.appleImageRules.capInsets",
            json!([{
                "rule":{"size":"image","mode":"tile"},"like":like(),
                "given":returns("given", undefined()),
                "around":returns("around", json!({"width":8,"height":4})),
                "read":[{"value":{"top":undefined(),"right":2}}]
            }]),
        ),
        calls("like"),
        calls("unused"),
    ]);
    for (row, name) in rows.iter().zip(["undefined", "null"]) {
        assert_eq!(
            message(row),
            format!("The size {name} of a button is not known")
        );
    }
    assert_eq!(value(&rows[2])["gives"][0], "written");
    let cap = &model(&rows[3], 0)["value"];
    assert_eq!(cap["slice"]["right"], json!({"value":25,"unit":"percent"}));
    // The member exists, and its value is `undefined`.
    assert_eq!(cap.get("repeat"), Some(&undefined()));
    assert_eq!(rows[4], json!([]));
}

#[test]
fn an_empty_inner_image_does_not_inspect_an_unchosen_style_list() {
    let inner = json!({"style":{"$getter":unused()}});
    let rows = run(vec![
        call(
            "content-actions.ACTIONS.image",
            json!([{}, {"type":"Picture"}, {"read":returns("read", inner)}]),
        ),
        calls("unused"),
    ]);
    assert_eq!(value(&rows[0]), false);
    assert_eq!(rows[1], json!([]));
}

#[test]
fn an_apple_layer_mask_uses_only_alpha_on_a_supported_axis_and_retains_explicit_stops() {
    let colors = json!([[200, 100, 10, 255], [2, 4, 8, 32]]);
    let mask = |extra: V| {
        let mut given = json!({"frame":{"x":0,"y":0,"width":32,"height":16},"colors":colors});
        for (key, value) in extra.as_object().expect("extra arguments") {
            given[key] = value.clone();
        }
        call(
            "modifiers.appleMaskRules.layerMask",
            json!([{
                "rule":{"size":"parent","types":{"gradient":"gradient"}},"like":like(),
                "read":[{"value":{"type":"gradient","arguments":given},"platform":"iOS"}],
                "around":returns("around", json!({"width":32,"height":16}))
            }]),
        )
    };
    let rows = run(vec![
        mask(json!({})),
        mask(json!({"locations":[0.25,0.75]})),
        calls("like"),
        mask(json!({"locations":[0.9,0.1]})),
        mask(json!({"startPoint":{"x":0,"y":0}})),
        mask(json!({"colors":[colors[0]]})),
    ]);
    assert_eq!(value(&rows[0])["gives"][0], "written");
    assert_eq!(value(&rows[1])["gives"][0], "written");
    let log = &rows[2];
    assert_eq!(list(log).len(), 2);
    let stops = |index| &model(log, index)["value"]["layers"][0]["paint"]["stops"];
    assert_eq!(model(log, 0)["property"], "maskLayers");
    assert_eq!(
        stops(0),
        &json!([{"color":"#000000ff"},{"color":"#00000020"}])
    );
    let starts: Vec<_> = list(stops(1))
        .iter()
        .map(|stop| member(&stop["start"], "value"))
        .collect();
    assert_eq!(starts, [25, 75]);
    for row in &rows[3..] {
        failure(row, "gradient of the mask has no form");
    }
}
