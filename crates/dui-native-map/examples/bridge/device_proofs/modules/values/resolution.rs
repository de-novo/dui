//! Which of several writes, themes and modifiers wins, and where it was said.
use super::*;

fn node(kind: &str, args: V) -> V {
    json!({"type":kind,"arguments":args})
}
fn from(line: u32) -> V {
    json!({"syntax":"inline","text":"x",
        "location":{"file":"a","line":line,"column":1,"start":0,"end":1}})
}
fn said_at(platform: &str, path: &str, value: V, line: u32, unit: V) -> V {
    json!({"platform":platform,"path":path,"value":value,"from":from(line),"unit":unit})
}
fn convert(name: &str, args: V) -> V {
    call_as(name, "offline-styles.convertElement", args)
}

#[test]
fn theme_fallback_preserves_callback_identity_false_and_zero_through_a_merged_part() {
    let rules = json!({
        "roots":{"App":{"data":"theme"}},
        "parts":{"part":{"by":"Scope","gives":["callback","n","flag"]}},
        "types":{"Button":{"part":"part"}},
    });
    let part = json!({"callback":reference("callback"),"n":8,"flag":true});
    let theme = node("Data", json!({"part":node("Part", part)}));
    let button = node("Button", json!({"callback":null,"flag":false,"n":0}));
    let child = node("Scope.merge", json!({"n":2,"child":button}));
    let app = node("App", json!({"theme":theme,"child":child}));
    let rows = run(vec![
        hold("callback", unused()),
        call_as("result", "theme-arguments.themed", json!([app, rules])),
        same(
            reference("result.arguments.child.arguments.child.arguments.callback"),
            reference("callback"),
        ),
        calls("unused"),
    ]);
    let inner = &value(&rows[1])["arguments"]["child"]["arguments"]["child"];
    assert_eq!(
        inner["arguments"],
        json!({"callback":{"$function":true},"n":0,"flag":false})
    );
    assert_eq!(rows[2], json!(true));
    assert_eq!(rows[3], json!([]));
}

#[test]
fn unknown_seed_contrasts_stay_unread_while_an_independent_color_survives() {
    let scheme = node(
        "material.ColorScheme.fromSeed",
        json!({"seedColor":"#aabbcc","contrastLevel":1}),
    );
    let rows = run(vec![call(
        "theme-colors.themeColors",
        json!(["flutter",{"colorScheme":scheme,"disabledColor":"#113355ff"},"material.ThemeData"]),
    )]);
    let result = value(&rows[0]);
    assert_eq!(result["colors"], json!({"disabledColor":"#113355"}));
    assert_eq!(result["read"], json!(["brightness", "disabledColor"]));
}

#[test]
fn ordered_and_unordered_overrides_retain_the_source_of_the_displaced_write() {
    let spacing = said_at(
        "Android",
        "R.attr.lineSpacingExtra",
        json!(3),
        2,
        json!("dp"),
    );
    let facts = json!([
        said_at("Android", "R.attr.lineHeight", json!(19), 1, json!("dp")),
        spacing
    ]);
    let rows = run(vec![
        convert("ordered", json!([facts])),
        convert("xml", json!([facts, undefined(), {"unordered":true}])),
    ]);
    let first = &value(&rows[0])["unresolvedStyle"][0];
    assert_eq!(first["location"], spacing["from"]["location"]);
    assert!(said(&first["reason"]).contains("overrides"));
    let xml = value(&rows[1]);
    assert_eq!(xml["unresolvedStyle"], json!([]));
    let properties: Vec<_> = list(&xml["style"])
        .iter()
        .map(|style| said(&style["property"]))
        .collect();
    assert_eq!(properties, ["lineHeight", "lineHeightMode"]);
}

#[test]
fn a_swiftui_weight_modifier_overrides_an_inherited_bold_weight_in_either_order() {
    let view = "SwiftUICore.View.";
    let ios = |path: &str, value: V, line: u32| {
        said_at("iOS", &format!("{view}{path}"), value, line, undefined())
    };
    let font = merged(
        ios("font(_:)", json!({"api":"SwiftUICore.Font.body"}), 1),
        json!({"environment":{"contentSize":"large"}}),
    );
    let weight = ios("fontWeight(_:)", json!("light"), 2);
    let bold = ios("bold(_:)", json!({"isActive":{"value":true}}), 3);
    let rows = run(vec![
        convert("row", json!([[font, bold, weight]])),
        convert("row", json!([[weight, bold, font]])),
    ]);
    for row in &rows {
        let winners: Vec<_> = list(&value(row)["style"])
            .iter()
            .filter(|style| style["property"] == "fontWeight")
            .collect();
        assert_eq!(winners.len(), 1);
        assert_eq!(winners[0]["value"]["value"], 300);
        assert_eq!(winners[0]["from"]["location"], weight["from"]["location"]);
    }
}

#[test]
fn joined_modifiers_retain_the_last_source_and_keep_separated_operations_apart() {
    let effect = |index: u32| {
        json!({"input":"iOS/SwiftUICore.View.brightness(_:)","index":index,"style":{
            "from":from(index + 1),"property":"filter","value":{"kind":"filters",
                "operations":[{"kind":"brightness","amount":index + 1}]}}})
    };
    let compose = |name: &str, effects: &[&str]| {
        call_as(name, "modifiers.composeModifiers", json!([refs(effects)]))
    };
    let rows = run(vec![
        hold("first", effect(0)),
        hold("second", effect(1)),
        hold("third", effect(3)),
        compose("joined", &["first", "second"]),
        same(
            reference("joined.0.style.from"),
            reference("second.style.from"),
        ),
        compose("apart", &["first", "third"]),
    ]);
    assert_eq!(rows[4], json!(true));
    let amounts: Vec<_> = list(&value(&rows[3])[0]["style"]["value"]["operations"])
        .iter()
        .map(|operation| &operation["amount"])
        .collect();
    assert_eq!(amounts, [&json!(1), &json!(2)]);
    assert_eq!(value(&rows[5]), &json!([effect(0), effect(3)]));
}

#[test]
fn a_failed_direct_theme_seed_retains_its_brightness_and_does_not_claim_the_seed() {
    let colors = |given: V| {
        call_as(
            "result",
            "theme-colors.themeColors",
            json!(["flutter", given, "material.ThemeData"]),
        )
    };
    let mut steps = Steps::default();
    let plain = steps.add(colors(json!({"colorSchemeSeed":"unknown"})));
    let seed = steps.add(call(
        "theme-colors.seedColors",
        json!(["flutter", "unknown"]),
    ));
    let kept = [
        json!(false),
        json!(0),
        number("NaN"),
        json!({"unknown":true}),
    ]
    .map(|v| {
        let held = steps.add(hold("brightness", v));
        let given = json!({"colorSchemeSeed":"unknown","brightness":reference("brightness")});
        let result = steps.add(colors(given));
        let same = steps.add(same(reference("result.scheme"), reference("brightness")));
        (held, result, same)
    });
    let rows = steps.run();
    assert_eq!(
        value(&rows[plain]),
        &json!({"scheme":"light","colors":{},"read":["brightness"]})
    );
    assert_eq!(rows[seed]["error"]["name"], "TypeError");
    for (held, result, same) in kept {
        assert_eq!(value(&rows[result])["scheme"], rows[held]);
        // NaN is never the same as itself here. The line above compares it.
        assert_eq!(rows[same], json!(rows[held] != number("NaN")));
    }
}

#[test]
fn an_incomparable_brightness_never_selects_the_surrounding_tint() {
    let around =
        json!([{"scheme":number("NaN"),"colors":{"primary":"#334455"},"read":["colorScheme"]}]);
    let rows = run(vec![
        call_as("readers", "theme-colors.colorReaders", json!(["flutter"])),
        invoke(None, reference("readers.inside"), json!([{}, around])),
    ]);
    assert_eq!(
        value(&rows[1])["looks"],
        json!([{"scheme":number("NaN"),"colors":{}}])
    );
}
