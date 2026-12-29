//! Control resolution: state blocks, selection, slots, dates and dialogs.
use super::*;

/// A callback that also logs its own name, for calls that share one log.
fn named(name: &str, value: V) -> V {
    json!({"$log":"calls","as":name,"returns":value})
}

#[test]
fn a_state_callback_decides_before_the_key_and_still_visits_the_nested_facts_in_place() {
    let rules: V = serde_json::from_str(include_str!(
        "../../../../../../../rules/input/native-surroundings.v1.json"
    ))
    .expect("rules");
    let table = &rules["platforms"]["Compose"]["states"];
    let mut paths = 0;
    // JSON objects lose their order here, so check every path with a key.
    for (path, _) in table["blocks"]
        .as_object()
        .expect("blocks")
        .iter()
        .filter(|(_, block)| block["byKey"] == true)
    {
        paths += 1;
        let block = |active: V| {
            json!({"platform":"Compose","path":path,"from":reference("from"),
                "value":{"active":active,"facts":[{"path":"item","value":0}]}})
        };
        let rows = run(vec![
            hold("from", json!({"line":1})),
            call_as(
                "out",
                "surroundings.withStateBlocks",
                json!([
                    [
                        block(json!({"result":false})),
                        block(json!({"result":true})),
                        block(undefined())
                    ],
                    [],
                    returns("tables", table.clone())
                ]),
            ),
            calls("tables"),
            same(reference("out.0.from"), reference("from")),
            same(reference("out.1.from"), reference("from")),
        ]);
        assert_eq!(keys(&rows[2]), ["Compose"; 4]);
        let out = value(&rows[1]);
        assert_eq!(out[0]["value"], 0);
        assert_eq!(rows[3..], [json!(true), json!(true)]);
        let problem = out[1]["problem"].as_str().expect("problem");
        assert!(problem.contains("key of the state"), "{problem}");
    }
    assert!(paths > 0);
}

#[test]
fn an_unchosen_segment_still_wraps_its_original_content_and_looks_up_the_kind_before_selection() {
    let item = json!({"type":"Title"});
    let rows = run(vec![
        hold("item", item.clone()),
        call_as(
            "out",
            "content-host.withSelected",
            json!([[reference("item")],
                {"rule":{"item":"segment"},"is":named("is",json!(false))},
                named("kind",json!("label"))]),
        ),
        calls("calls"),
        same(reference("out.0.content.0"), reference("item")),
    ]);
    let asked = list(&rows[2]);
    assert_eq!(keys(&rows[2]), ["kind", "is"]);
    assert_eq!(asked[1][1], item);
    assert_eq!(rows[3], true);
    assert_eq!(value(&rows[1])[0]["control"], json!({"kind":"segment"}));
}

#[test]
fn a_control_enumerates_slots_in_utf_16_order_and_keeps_invalid_row_locations() {
    let row = json!({"file":"row","line":8});
    let rows = checked(vec![
        call_as(
            "tree",
            "controls.controlTree",
            json!([{
                "platform":"gtk","type":"ExampleWidget","location":{"file":"root","line":1},
                "control":{"kind":"text-field"},
                "slots":{"text":[""],"\u{e000}":["after"],"🌍":["before"]},
                "invalidRowLocations":[row],"unread":["x"]
            }, unused()]),
        ),
        text(reference("tree.control.slots")),
        same(
            reference("tree.unresolvedStyle.1.location"),
            reference("tree.location"),
        ),
    ]);
    let tree = value(&rows[0]);
    let slots = tree["control"]["slots"].as_object().expect("slots");
    let mut names: Vec<_> = slots.keys().map(String::as_str).collect();
    let written = rows[1].as_str().expect("text");
    names.sort_by_key(|name| written.find(&format!("\"{name}\":")).expect("a slot"));
    assert_eq!(names, ["🌍", "\u{e000}"]);
    assert_eq!(tree["unresolvedStyle"][0]["location"], row);
    assert_eq!(rows[2], true);
    let reason = tree["unresolvedStyle"][1]["reason"]
        .as_str()
        .expect("reason");
    assert!(reason.contains("What x does"), "{reason}");
}

#[test]
fn calendar_fields_preserve_missing_null_zero_and_the_identity_of_dates() {
    let parts =
        |kind: &str, value: V| call_as(kind, "calendar-values.calendarParts", json!([kind, value]));
    let rows = run(vec![
        hold("date", json!({"$date":0})),
        set(reference("date"), "self", reference("date")),
        parts("range", json!([reference("date")])),
        same(reference("range.selected"), reference("date")),
        parts("time", json!({"arguments":{"hour":0,"minute":null}})),
        parts("limits", json!(false)),
        parts("selected", json!([])),
    ]);
    assert_eq!(rows[3], true);
    // The member exists and holds `undefined`.
    assert_eq!(value(&rows[2]).get("end"), Some(&undefined()));
    assert_eq!(value(&rows[4]), &json!({"hour":0,"minute":0}));
    assert_eq!(value(&rows[5]), &json!({"first":null}));
    assert_eq!(value(&rows[6]), &json!({"selected":null,"others":[]}));
}

#[test]
fn a_dialog_speaks_once_and_a_supplied_leading_widget_suppresses_that_request() {
    let kind = "cupertino.CupertinoNavigationBar";
    let bar = |arguments: Option<V>| {
        let mut node = json!({
            "type":kind,
            "environment":{"route":reference("route")},
            "speaker":{"say":returns("says",json!("Cancel"))}
        });
        if let Some(arguments) = arguments {
            node["arguments"] = arguments;
        }
        node
    };
    let implied = |name: &str, node: V| {
        call_as(
            name,
            "device.withImpliedParts",
            json!([
                reference("rules.routeBars"),
                node,
                looks_up("names", json!({kind:kind}))
            ]),
        )
    };
    let rows = run(vec![
        call_as("rules", "content.changeRules", json!(["flutter"])),
        hold("title", json!({"type":"Title"})),
        set(reference("title"), "self", reference("title")),
        hold(
            "route",
            json!({"isDialog":true,"canPop":true,"isPage":true,"isTitled":true,
                "title":reference("title")}),
        ),
        implied("out", bar(None)),
        same(reference("out.arguments.middle"), reference("title")),
        implied("own", bar(Some(json!({"leading":reference("title")})))),
        same(reference("own.arguments.leading"), reference("title")),
        calls("says"),
        calls("names"),
    ]);
    assert_eq!(rows[5], true);
    assert_eq!(
        value(&rows[4])["arguments"]["leading"]["arguments"]["child"],
        "Cancel"
    );
    value(&rows[6]);
    assert_eq!(rows[7], true);
    let word = &value(&rows[0])["routeBars"]["bars"][kind]["cancel"]["word"];
    assert!(word.is_string());
    assert_eq!(keys(&rows[8]), [word]);
    // The name callback is the identity, and only this type asks for it.
    assert!(keys(&rows[9]).iter().all(|name| **name == kind));
}

#[test]
fn sidebar_preferences_override_the_default_and_an_unknown_visibility_stays_unresolved() {
    let shown = |name: &str, visibility: &str| {
        call_as(
            name,
            "navigation.pagesInSidebar",
            json!([
                [reference("page")],
                {"tabViewCustomization":{"arguments":{"sidebarVisibility":{"item":visibility}}}},
                reference("rules.exact.content")
            ]),
        )
    };
    let rows = run(vec![
        call_as(
            "rules",
            "content.contentRules",
            json!(["ios", "SwiftUI.TabView"]),
        ),
        hold(
            "page",
            json!({"type":reference("rules.exact.content.type"),
                "arguments":{"defaultVisibility":"hidden","customizationID":"item"}}),
        ),
        shown("visible", "visible"),
        same(reference("visible.0"), reference("page")),
        shown("hidden", "hidden"),
        shown("bad", "bad"),
    ]);
    assert_eq!(rows[3], true);
    assert_eq!(value(&rows[4]), &json!([]));
    assert_eq!(value(&rows[5]), &undefined());
}

#[test]
fn a_custom_accessory_with_unknown_placement_leaves_both_sides_untouched() {
    let placement = json!({"type":"leading","arguments":{"at":"callback"}});
    let configuration = json!({"type":"Configuration","arguments":{"placement":placement}});
    let rows = run(vec![
        hold("found", json!({"slots":{}})),
        call(
            "content-actions.ACTIONS.accessories",
            json!([
                reference("found"),
                [{"type":"first"},{"type":"customView","arguments":{"configuration":configuration}}],
                {"rule":{"accessories":{"leading":["first"],"trailing":["last"]}}}
            ]),
        ),
        show(reference("found.slots")),
    ]);
    assert_eq!(value(&rows[1]), false);
    assert_eq!(rows[2], json!({}));
}

#[test]
fn physical_sides_bind_direction_lazily_and_keep_the_sdk_member() {
    let rows = run(vec![
        hold("member", dp(3)),
        call_as(
            "sides",
            "visual-context.directionRules.ownSides",
            json!([{"rule":{"physical":true},"given":returns("given",json!("rtl"))}]),
        ),
        calls("given"),
        json!(["$call",["fact",reference("sides.change"),
            [{"path":"r","value":{"bottomEnd.y":reference("member")}}]]]),
        same(
            json!({"$ref":["fact","value","bottomLeft.y"]}),
            reference("member"),
        ),
        calls("given"),
    ]);
    value(&rows[1]);
    assert_eq!(rows[2], json!([]));
    value(&rows[3]);
    assert_eq!(rows[4], true);
    assert_eq!(keys(&rows[5]), ["textDirection"]);
}

#[test]
fn unselected_values_need_no_control_or_node_lookup() {
    let rows = checked(vec![
        hold("item", json!({"control":{"$getter":unused()}})),
        call_as(
            "selected",
            "content-host.withSelected",
            json!([[null, undefined(), reference("item")],
                {"rule":{},"is":returns("is",json!(false))}, unused()]),
        ),
        same(reference("selected.2"), reference("item")),
    ]);
    let selected = value(&rows[1]);
    assert_eq!(selected[0], json!(null));
    assert_eq!(selected[1], undefined());
    assert_eq!(rows[2], true);
}

#[test]
fn the_first_letter_of_a_field_or_a_mark_before_it_decides_its_side() {
    // (text, whether it runs from right to left)
    let texts = [
        ("Hello", false),
        ("\u{5e9}\u{5dc}", true),
        ("123 - \u{627}", true),
        ("a \u{5e9}", false),
        ("\u{5e9} a", true),
        // A Hebrew point is no letter, but it belongs to the script.
        ("\u{5b0}a", true),
        ("\u{7ca}", true),
        ("\u{710}", true),
        ("\u{780}", true),
        ("\u{1e900}", true),
        // Arabic letters that Unicode 17 does not have.
        ("\u{10ec9}", true),
        ("\u{10ecf}", true),
        ("\u{65e5} \u{5e9}", false),
        ("12:30", false),
        ("", false),
    ];
    let batch = texts
        .iter()
        .map(|(written, _)| {
            json!(["convertCase", [{"platform":"macOS",
                "facts":[["AppKit.NSTextField.resolvesNaturalAlignmentWithBaseWritingDirection",
                    true,{"direction":"ltr"}]],
                "around":[["AppKit.NSControl.stringValue",written]]}]])
        })
        .collect();
    for ((written, right), row) in texts.iter().zip(run(batch)) {
        let side = if *right { "end" } else { "start" };
        assert_eq!(
            row[0]["style"],
            json!([["textAlign",{"kind":"keyword","value":side}]]),
            "{written:?}: {row}"
        );
    }
}

#[test]
fn a_host_exception_gives_the_wasm_stack_back() {
    // These used to break every later call after about 7,000 exceptions.
    let found = || json!({"style":[],"slots":{},"numbers":{}});
    let broken = call(
        "content-items.edgeActions.offsets",
        json!([found(), 1, {"rule":{"offsets":{"b":1},"by":"x"},"given":undefined()}]),
    );
    let mut batch = vec![broken; 16_384];
    batch.push(call(
        "content-items.plainButtonActions.insets",
        json!([found(), {"top":dp(3)}, {"rule":{},"given":{}}]),
    ));
    let rows = run(batch);
    let (last, failed) = rows.split_last().expect("rows");
    for row in failed {
        assert_eq!(
            message(row),
            "Cannot read properties of undefined (reading 'x')"
        );
    }
    value(last);
}

#[test]
fn a_wheel_whose_delegate_is_no_widget_does_not_stop_the_conversion() {
    let delegates = [json!(null), json!(7), json!("zz"), json!([])];
    let wheel = |kind: &str, delegate: &V| {
        call(
            "proof-host.convertWidget",
            json!(["flutter", {"type":kind,"arguments":{"childDelegate":delegate}}]),
        )
    };
    let batch = ["cupertino.CupertinoPicker", "widgets.ListWheelScrollView"]
        .iter()
        .flat_map(|kind| delegates.iter().map(move |delegate| wheel(kind, delegate)))
        .collect();
    let rows = run(batch);
    let shown = [json!(null), json!(["7"]), json!(["zz"]), json!(null)];
    for (row, content) in rows.iter().zip(shown.iter().cycle()) {
        assert_eq!(&value(row)["content"], content);
    }
    for row in &rows[..delegates.len()] {
        assert_eq!(value(row)["control"]["kind"], "picker-wheel");
    }
}

#[test]
fn a_key_name_starts_with_a_whole_capital_letter() {
    // This small letter takes two UTF-16 units.
    let key = json!({"type":"widgets.SingleActivator",
        "arguments":{"trigger":"LogicalKeyboardKey.\u{10428}a"}});
    let rows = run(vec![
        call(
            "shortcut-host.shortcutText",
            json!([key, {"say":{"$log":"say","returns":"spoken"}}]),
        ),
        json!(["$calls", ["say"]]),
    ]);
    assert_eq!(value(&rows[0]), &json!("spoken"));
    assert_eq!(rows[1], json!([["material.keyboardKey\u{10400}a"]]));
}
