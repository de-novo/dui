use dui_native_map::{
    FactValue as F,
    content::{bindings, compile, masks, parts::Table},
};
use serde_json::{Value as V, json};

fn read(value: V) -> F {
    serde_json::from_value(value).expect("control fixture")
}

#[test]
fn toolbar_consumes_the_size_without_losing_the_paint() -> serde_json::Result<()> {
    let result = Table::load()?.split(&read(json!({
        "platform":"android","kind":"navigation-bar","facts":[
            {"path":"R.attr.contentInsetStart","value":{"value":40,"unit":"dp"}},
            {"path":"R.attr.titleTextColor","value":[255,0,0,255]}
        ]
    })));
    assert_eq!(result.numbers["inset-start"], 40.);
    assert_eq!(result.facts, [1]);
    Ok(())
}

#[test]
fn masks_accept_named_bits_and_whole_numbers() {
    assert_eq!(
        masks::bits(&read(json!([
            "pushInCellMask",
            "NSCell.StyleMask.changeGrayCellMask"
        ]))),
        Some(6)
    );
    assert_eq!(masks::bits(&read(json!([]))), Some(0));
    assert_eq!(masks::bits(&F::numeric(14.)), Some(14));
    assert_eq!(masks::bits(&read(json!(["other"]))), None);
    assert_eq!(masks::bits(&F::numeric(16.)), None);
}

#[test]
fn alternate_content_requires_a_single_active_swap() -> Result<(), String> {
    let catalog = compile(&[])?;
    let shown = |args: V| {
        let node = read(json!({"platform":"macos","type":"AppKit.NSButton","arguments":args}));
        serde_json::to_value(catalog.prepare(&node)).expect("prepared")["arguments"].clone()
    };
    for (on, over) in [(true, false), (false, true), (false, false), (true, true)] {
        let result = shown(
            json!({"alternateTitle":"On","buttonType":"toggle","state":if on{"on"}else{"off"},"isHighlighted":over}),
        );
        assert_eq!(result.get("alternateTitle").is_some(), on != over);
    }
    let result = shown(json!({"alternateTitle":"On","buttonType":"pushOnPushOff","state":"on"}));
    assert_eq!(result, json!({"buttonType":"pushOnPushOff","state":"on"}));
    for (args, field, visible) in [
        (
            json!({"isHighlighted":true,"highlightsBy":[]}),
            "isHighlighted",
            false,
        ),
        (
            json!({"isHighlighted":true,"highlightsBy":"pushInCellMask"}),
            "isHighlighted",
            true,
        ),
        (json!({"checkboxWithTitle":"A","state":"on"}), "state", true),
        (
            json!({"bezelStyle":"disclosure","state":"on"}),
            "state",
            true,
        ),
    ] {
        assert_eq!(shown(args).get(field).is_some(), visible)
    }
    Ok(())
}

#[test]
fn content_accumulates_states_in_model_order_and_preserves_first_variant() {
    let control = read(json!({"kind":"button","state":["pressed"],"numbers":{"width":1}}));
    let facts = read(json!([
        {"states":["selected","pressed"],"numbers":{"width":4},"variant":"a"},
        {"states":["disabled"],"variant":"b"}
    ]));
    let merged = bindings::with_facts(&control, facts.items());
    assert_eq!(
        merged.to_json(),
        json!({"kind":"button","variant":"a","state":["disabled","selected","pressed"],"numbers":{"width":4}})
    )
}

fn class_rule(platform: &str, class: &str, field: &str) -> F {
    let table: F = serde_json::from_str(include_str!("../../../rules/input/content.v1.json"))
        .expect("content rules");
    table
        .at("platforms")
        .at(platform)
        .at("types")
        .at(class)
        .at(field)
        .clone()
}

#[test]
fn sheets_take_unfitted_axes_and_respect_frames() {
    use dui_native_map::content::sheet::offered;
    let rule = class_rule("macos", "SwiftUI.Sheet", "$offers");
    let size = |node: V, sizing: V| offered(&[read(node)], &rule, &read(sizing)).to_json();
    let axes = |node: V| size(node, V::Null);
    let color = json!({"type":"SwiftUICore.Color"});
    let text = json!({"type":"SwiftUICore.Text"});
    let spacer = json!({"type":"SwiftUICore.Spacer"});
    let list = json!({"type":"SwiftUI.List"});
    let both = json!({"wide":1,"high":1});
    let wide = json!({"wide":1});
    let high = json!({"high":1});
    let neither = json!({});
    assert_eq!(axes(color.clone()), both);
    assert_eq!(axes(list.clone()), both);
    assert_eq!(axes(json!({"type":"SwiftUI.TextField"})), wide);
    assert_eq!(
        axes(json!({"type":"SwiftUI.ScrollView","arguments":{"content":text}})),
        high
    );
    assert_eq!(axes(text.clone()), neither);
    assert_eq!(axes(json!({"type":"SwiftUI.Form"})), neither);
    assert_eq!(
        axes(json!({"type":"SwiftUI.Form","arguments":{"formStyle":".grouped"}})),
        both
    );
    for (layout, child, expected) in [
        ("VStack", &spacer, &high),
        ("HStack", &spacer, &wide),
        ("VStack", &json!({"type":"SwiftUI.Slider"}), &wide),
    ] {
        assert_eq!(
            &axes(json!({"type":format!("SwiftUI.{layout}"),"arguments":{"content":[text,child]}})),
            expected
        );
    }
    assert_eq!(
        axes(json!({"type":"SwiftUICore.Color","facts":[{"value":{"width":200}}]})),
        high
    );
    assert_eq!(
        axes(json!({"type":"SwiftUICore.Text","facts":[{"value":{"maxWidth":"infinity"}}]})),
        wide
    );
    assert_eq!(
        axes(json!({"type":"modified","children":[text,color]})),
        neither
    );
    assert_eq!(size(color.clone(), json!(".page")), both);
    assert_eq!(size(color, json!(".fitted")), neither);
    for (method, base, expected) in [
        ("fitted", "page", high),
        ("fitted", "fitted", neither),
        ("sticky", "page", both),
    ] {
        let sizing = json!({"type":format!("SwiftUI.PresentationSizing.{method}(horizontal:vertical:)"),"arguments":{"self":base,"horizontal":true,"vertical":false}});
        assert_eq!(size(list.clone(), sizing), expected);
    }
}

#[test]
fn dialog_default_cancel_and_destructive_buttons() {
    use dui_native_map::content::dialog::slots;
    let shown = |class: &str, actions: V| {
        let rule = class_rule("macos", class, "$dialog");
        let slots = slots(&read(json!({"actions":actions})), &rule, &[true; 4]);
        slots
            .at("actions")
            .items()
            .iter()
            .map(|button| {
                let args = button.at("arguments");
                assert_eq!(args.string("controlSize"), Some("large"));
                let title = args
                    .string("_")
                    .or_else(|| args.string("title"))
                    .expect("title");
                let mark = match args.string("dialogRole") {
                    Some("default") => "*",
                    Some("destructive") => "!",
                    _ => "",
                };
                format!("{title}{mark}")
            })
            .collect::<Vec<_>>()
    };
    let alert = |items| shown("SwiftUI.Alert", items);
    let a = json!({"type":"SwiftUI.Button","arguments":{"_":"A"}});
    let b = json!({"type":"SwiftUI.Button","arguments":{"_":"B"}});
    let c = json!({"type":"SwiftUI.Button","arguments":{"_":"C","role":"cancel"}});
    let d = json!({"type":"SwiftUI.Button","arguments":{"_":"D","role":"destructive"}});
    assert_eq!(alert(json!([])), ["OK*"]);
    assert_eq!(alert(json!([a, b])), ["A*", "B"]);
    assert_eq!(alert(json!([a, d])), ["A*", "D!", "Cancel"]);
    assert_eq!(alert(json!([d, b])), ["D!", "B", "Cancel"]);
    assert_eq!(alert(json!([c, b])), ["B*", "C"]);
    assert_eq!(alert(json!([c])), ["C"]);
    assert_eq!(alert(json!([d, c, b])), ["D!", "B", "C"]);
    let shortcut = json!({"type":"SwiftUI.Button","arguments":{"_":"B","keyboardShortcut":"KeyboardShortcut.defaultAction"}});
    assert_eq!(alert(json!([a, shortcut])), ["A", "B*"]);
    assert_eq!(
        shown("SwiftUI.ActionSheet", json!([a, b])),
        ["A*", "B", "Cancel"]
    );
    assert_eq!(shown("SwiftUI.ActionSheet", json!([a, c])), ["A*", "C"]);
    assert_eq!(shown("SwiftUI.ActionSheet", json!([])), ["OK*"]);
    assert_eq!(
        shown("AppKit.NSAlert", json!(["A", "Cancel", "B"])),
        ["A*", "B", "Cancel"]
    );
    assert_eq!(
        shown("AppKit.NSAlert", json!(["Cancel", "A", "B"])),
        ["A", "B", "Cancel"]
    );
    assert_eq!(shown("AppKit.NSAlert", json!([])), ["OK*"]);
    let rule = class_rule("macos", "SwiftUI.Alert", "$dialog");
    let field = json!({"type":"SwiftUI.TextField","arguments":{}});
    let result = slots(&read(json!({"actions":[field,a]})), &rule, &[false, true]);
    assert_eq!(result.at("content").to_json(), json!([field]));
    assert_eq!(result.at("actions").items().len(), 1);
}

#[test]
fn pages_take_only_button_labels() {
    use dui_native_map::content::dialog::slots;
    let table: F = serde_json::from_str(include_str!(
        "../../../rules/input/content/apple-document-launch.v1.json"
    ))
    .expect("document launch");
    let rule = table
        .at("platforms")
        .at("ios")
        .at("types")
        .at("SwiftUI.DocumentLaunchView")
        .at("$dialog");
    let picture = json!({"type":"SwiftUI.Label","arguments":{"_":"New"}});
    let actions = json!([{"type":"SwiftUI.Button","arguments":{"_":"Open"}},{"type":"SwiftUI.Button","arguments":{"label":[picture]}}]);
    assert_eq!(
        slots(&read(json!({"actions":actions})), rule, &[]).to_json(),
        json!({"actions":["Open",picture]})
    );
    let title = read(json!({"title":["Notes"]}));
    assert_eq!(slots(&title, rule, &[]), title);
}
