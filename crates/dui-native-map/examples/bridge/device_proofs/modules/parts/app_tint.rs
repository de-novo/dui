//! The tint of an app or a view reaches the controls that draw with it.
use super::*;

const GREEN: &str = "#2e7d32";

fn both(color: &str) -> V {
    json!({"light":color,"dark":color})
}
fn view(name: &str, given: V) -> V {
    json!({"type":format!("SwiftUI.{name}"),"arguments":given})
}
fn modified(name: &str, content: V, value: V) -> V {
    let mut stack = view("VStack", json!({"content":content}));
    stack["modifiers"] = json!([{"name":name,"arguments":{"_":value}}]);
    stack
}
fn tinted(content: V, tint: V) -> V {
    modified("tint", content, tint)
}
fn slider() -> V {
    view("Slider", json!({"value":0.3}))
}
/// The controls of this kind in an iOS view, parents first.
fn controls_of(root: V, kind: &str) -> Vec<V> {
    let mut root = root;
    root["platform"] = json!("ios");
    root["location"] = json!({"file":"app","line":1,"column":1});
    let rows = run(vec![tree(root, returns("convert", json!({})))]);
    nodes(value(&rows[0]))
        .into_iter()
        .map(|node| &node["control"])
        .filter(|control| control["kind"] == kind)
        .cloned()
        .collect()
}
/// The tint of each control, or `undefined` for one without colors.
fn tints(controls: &[V]) -> Vec<V> {
    controls
        .iter()
        .map(|control| match control.get("colors") {
            Some(colors) if colors != &undefined() => member(colors, "tint"),
            Some(_) | None => undefined(),
        })
        .collect()
}

#[test]
fn the_tint_of_a_view_reaches_the_controls_inside_it_and_the_nearest_one_wins() {
    let sliders = controls_of(
        tinted(
            json!([
                slider(),
                tinted(json!([slider()]), json!("#ff0000")),
                tinted(json!([slider()]), V::Null)
            ]),
            json!(GREEN),
        ),
        "slider",
    );
    assert_eq!(tints(&sliders), [both(GREEN), both("#ff0000"), undefined()]);
}

#[test]
fn a_tint_around_an_accent_color_wins_over_it_and_one_inside_it_does_too() {
    let accent = |content: V| modified("accentColor", json!([content]), json!("#ff0000"));
    let green = |content: V| tinted(json!([content]), json!(GREEN));
    let sliders = controls_of(
        view(
            "VStack",
            json!({"content":[green(accent(slider())), accent(green(slider())), accent(slider())]}),
        ),
        "slider",
    );
    assert_eq!(tints(&sliders), [both(GREEN), both(GREEN), both("#ff0000")]);
}

#[test]
fn a_control_has_only_the_colors_that_its_look_draws_it_with() {
    let toggle = view("Toggle", json!({"isOn":true,"label":["Label"]}));
    let switches = controls_of(tinted(json!([toggle]), json!(GREEN)), "switch");
    assert_eq!(
        switches.first().expect("a switch")["colors"],
        json!({"switchTrackOn":both(GREEN),"switchTrackOnInactive":both(GREEN)})
    );
}

fn tint_at(name: &str, platform: &str, given: V, around: Option<V>) -> V {
    let mut args = vec![json!(platform), json!({"arguments":given})];
    args.extend(around);
    call_as(name, "actions.moments.tint", json!(args))
}
fn tokens(reply: &V) -> Vec<&str> {
    value(reply)["colors"]
        .as_object()
        .expect("colors")
        .keys()
        .map(String::as_str)
        .collect()
}

#[test]
fn a_tint_of_uikit_leaves_a_switch_and_a_ring_alone() {
    let rows = run(vec![
        tint_at("uikit", "ios", json!({"tintColor":GREEN}), None),
        tint_at("swiftui", "ios", json!({"tint":GREEN}), None),
    ]);
    let uikit = tokens(&rows[0]);
    let mut more = tokens(&rows[1]);
    more.retain(|name| !uikit.contains(name));
    more.sort_unstable();
    assert_eq!(
        more,
        [
            "borderedAccentFill",
            "destructiveFill",
            "gaugeMark",
            "ringTick",
            "switchTrackOn",
            "switchTrackOnInactive"
        ]
    );
}

#[test]
fn on_macos_each_way_to_say_a_color_reaches_its_own_controls() {
    let at = |name, given, around| tint_at(name, "macos", given, around);
    let rows = run(vec![
        at("accent", json!({"NSAccentColorName":GREEN}), None),
        at("own", json!({"accentColor":GREEN}), None),
        at("tint", json!({"tint":GREEN}), None),
        at("around", json!({"NSAccentColorName":"#ff0000"}), None),
        at("inner", json!({"tint":GREEN}), Some(reference("around"))),
        show(reference("inner.colors.selectedContent")),
        show(reference("around.colors.selectedContent")),
        at(
            "last",
            json!({"accentColor":"#ff0000"}),
            Some(reference("tint")),
        ),
        show(reference("last.colors.defaultFill")),
    ]);
    let (accent, own, tint) = (tokens(&rows[0]), tokens(&rows[1]), tokens(&rows[2]));
    for token in ["selectedContent", "checkOn", "toggleOn"] {
        assert!(accent.contains(&token), "{token}");
    }
    assert!(!accent.contains(&"borderedFill"));
    assert!(own.contains(&"toggleOn"));
    assert!(!own.contains(&"checkOn") && !own.contains(&"selectedContent"));
    for token in ["borderedFill", "checkOn", "gaugeMark"] {
        assert!(tint.contains(&token), "{token}");
    }
    assert!(!tint.contains(&"selectedContent"));
    assert!(rows[6]["light"].is_string(), "{}", rows[6]);
    assert_eq!(rows[5], rows[6]);
    assert_eq!(rows[8], both(GREEN));
}

#[test]
fn every_color_of_the_rules_is_one_of_the_look() {
    let platforms = rules("input/app-tint.v1.json")["platforms"].clone();
    let mut names = Vec::new();
    for (platform, look) in [("ios", "uikit"), ("macos", "appkit")] {
        let rule = &platforms[platform];
        let groups = rule["groups"].as_object().into_iter().flatten();
        let before = names.len();
        for source in std::iter::once(rule)
            .chain(groups.map(|(_, group)| group))
            .chain(list(&rule["says"]))
        {
            let shades = list(&optional(source, "shades"))
                .iter()
                .flat_map(|shade| list(&shade["tokens"]).clone())
                .collect::<Vec<_>>();
            for name in list(&optional(source, "tokens")).iter().chain(&shades) {
                names.push((look, written(name)));
            }
        }
        assert!(names.len() > before, "no colors of {platform}");
    }
    let rows = run(names
        .iter()
        .map(|(look, name)| call("actions.looks.color", json!([look, name, "light"])))
        .collect());
    for ((_, name), row) in names.iter().zip(&rows) {
        let color = value(row);
        assert!(
            ![undefined(), V::Null, json!(false), json!(""), json!(0)].contains(color),
            "{name}: {color}"
        );
    }
}
