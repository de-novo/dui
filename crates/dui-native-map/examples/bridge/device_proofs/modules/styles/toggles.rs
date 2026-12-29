//! Splash radii and label colors of Flutter 3.50.4 toggles.
//! packages/flutter/lib/src/widgets/toggleable.dart:561-569,618-650. Material
//! checkbox.dart:613, radio.dart:782 and switch.dart:1073 select the widget
//! radius before the theme radius. The painter uses it as a radius.
use super::*;

fn fact(path: &str, value: V, unit: V) -> V {
    with(
        &flutter_fact(path, value, path, "widget.dart", 1),
        "unit",
        unit,
    )
}
fn radius(owner: &str, n: V, unit: &str) -> V {
    fact(&format!("{owner}.splashRadius"), n, json!(unit))
}
fn make(kind: &str, value: bool, facts: Vec<V>) -> V {
    let mut args = vec![("value", json!(value)), ("onChanged", json!(true))];
    if kind.contains("Radio") {
        args.push(("groupValue", json!(true)));
    }
    if kind.ends_with("ListTile") {
        args.push(("title", json!("Enabled")));
    }
    control(place("widget.dart", 1), kind, object(args), facts)
}
fn sizes(n: f64, input: &V) -> V {
    V::Array(
        ["width", "height"]
            .map(|property| {
                json!({"property":property,
                    "value":{"kind":"length","value":num(2.0 * n),"unit":"dp"},
                    "from":input["from"]})
            })
            .into(),
    )
}
fn layer(node: &V) -> V {
    json!(part(node, "state-layer"))
}
fn checked(node: &V) -> bool {
    items(&node["control"], "state").contains(&json!("checked"))
}
#[derive(Clone, Copy)]
struct Toggle {
    name: &'static str,
    kind: &'static str,
    slot: &'static str,
}
const CHECKBOX: Toggle = Toggle {
    name: "Checkbox",
    kind: "checkbox",
    slot: "trailing",
};
const RADIO: Toggle = Toggle {
    name: "Radio",
    kind: "radio-button",
    slot: "leading",
};
const SWITCH: Toggle = Toggle {
    name: "Switch",
    kind: "switch",
    slot: "trailing",
};
impl Toggle {
    fn widget(self) -> String {
        format!("material.{}", self.name)
    }
    fn theme(self) -> String {
        format!("material.{}ThemeData", self.name)
    }
    fn tile(self) -> String {
        format!("material.{}ListTile", self.name)
    }
    /// The toggle itself, also when a list tile holds it.
    fn control(self, node: &V) -> &V {
        if node["control"]["kind"] == self.kind {
            return node;
        }
        assert_eq!(node["control"]["kind"], "list-row");
        let child = items(node, "children")
            .iter()
            .find(|c| c["control"]["kind"] == self.kind)
            .expect("toggle");
        assert_eq!(
            node["control"]["slots"][self.slot],
            json!([child["id"].clone()])
        );
        assert_eq!(layer(node), json!([]));
        child
    }
}

fn diameter(toggle: Toggle) {
    let tile = toggle.tile();
    let mut checks = Checks::default();
    for on in [false, true] {
        for owner in [
            toggle.widget(),
            toggle.theme(),
            tile.clone(),
            "widgets.ToggleablePainter".to_owned(),
        ] {
            let in_tile = owner == tile;
            let kind = if in_tile {
                tile.clone()
            } else {
                toggle.widget()
            };
            checks.then(vec![make(&kind, on, vec![])], move |r| {
                let target = toggle.control(&r[0]);
                assert_eq!(layer(target), json!([]));
                assert!(absent(target, "unresolvedStyle"));
            });
            for n in [0.0, 0.25, 17.0] {
                let input = radius(&owner, num(n), "dp");
                let owner = owner.clone();
                checks.then(vec![make(&kind, on, vec![input.clone()])], move |r| {
                    let target = toggle.control(&r[0]);
                    assert_eq!(checked(target), on);
                    assert_eq!(layer(target), sizes(n, &input), "{owner}");
                    assert!(absent(target, "unresolvedStyle"));
                    assert!(absent(&r[0], "unresolvedStyle"));
                });
            }
            for invalid in [
                radius(&owner, json!(-1), "dp"),
                radius(&owner, json!(5), "px"),
                radius(&owner, json!("5"), "dp"),
            ] {
                checks.then(vec![make(&kind, on, vec![invalid.clone()])], move |r| {
                    let target = toggle.control(&r[0]);
                    assert_eq!(layer(target), json!([]));
                    let texts: Vec<_> = items(target, "unresolvedStyle")
                        .iter()
                        .map(|d| &d["text"])
                        .collect();
                    assert_eq!(texts, [&invalid["path"]]);
                    if in_tile {
                        assert!(absent(&r[0], "unresolvedStyle"));
                    }
                });
            }
        }
    }
    checks.finish();
}
fn interaction_states(toggle: Toggle) {
    let mut checks = Checks::default();
    for state in ["hovered", "focused", "pressed"] {
        let input = with(&radius(&toggle.tile(), json!(14), "dp"), "state", state);
        checks.then(
            vec![make(&toggle.tile(), true, vec![input.clone()])],
            move |r| {
                assert_eq!(
                    toggle.control(&r[0])["control"]["parts"],
                    json!([{"part":"state-layer","state":[state],"style":sizes(14.0, &input)}])
                )
            },
        );
    }
    checks.finish();
}
fn preference(toggle: Toggle) {
    let a = radius(&toggle.theme(), json!(22), "dp");
    let b = radius(&toggle.widget(), json!(11), "dp");
    let mut checks = Checks::default();
    for pair in [[&a, &b], [&b, &a]] {
        let own = b.clone();
        checks.then(
            vec![make(&toggle.widget(), true, pair.map(V::clone).into())],
            move |r| {
                let writes = part(&r[0], "state-layer");
                let last = &writes[writes.len().saturating_sub(2)..];
                assert_eq!(json!(last), sizes(11.0, &own));
                assert!(absent(&r[0], "unresolvedStyle"));
            },
        );
    }
    let own = radius(&toggle.tile(), json!(10), "dp");
    let title = fact(
        "material.ListTileThemeData.textColor",
        json!([0, 0, 255, 255]),
        undefined(),
    );
    checks.then(
        vec![make(&toggle.tile(), true, vec![own.clone(), title.clone()])],
        move |r| {
            assert_eq!(layer(toggle.control(&r[0])), sizes(10.0, &own));
            let part = items(&r[0]["control"], "parts")
                .iter()
                .find(|p| p["part"] == "title")
                .expect("title");
            let color = &part["style"][0];
            assert_eq!(color["value"], json!({"kind":"color","value":"#0000ffff"}));
            assert_eq!(color["from"], title["from"]);
        },
    );
    checks.finish();
}
#[test]
fn checkbox_sends_its_reaction_diameter_only_to_the_toggle() {
    diameter(CHECKBOX);
}
#[test]
fn radio_sends_its_reaction_diameter_only_to_the_toggle() {
    diameter(RADIO);
}
#[test]
fn switch_sends_its_reaction_diameter_only_to_the_toggle() {
    diameter(SWITCH);
}
#[test]
fn checkbox_keeps_the_list_tile_reaction_on_the_child_in_each_state() {
    interaction_states(CHECKBOX);
}
#[test]
fn radio_keeps_the_list_tile_reaction_on_the_child_in_each_state() {
    interaction_states(RADIO);
}
#[test]
fn switch_keeps_the_list_tile_reaction_on_the_child_in_each_state() {
    interaction_states(SWITCH);
}
#[test]
fn checkbox_prefers_its_own_splash_radius_to_a_theme_in_either_order() {
    preference(CHECKBOX);
}
#[test]
fn radio_prefers_its_own_splash_radius_to_a_theme_in_either_order() {
    preference(RADIO);
}
#[test]
fn switch_prefers_its_own_splash_radius_to_a_theme_in_either_order() {
    preference(SWITCH);
}

// Flutter 3.50.4, packages/flutter/lib/src/cupertino/switch.dart:687-693,1180-1217.
// The labels are separate marks, gated by the MediaQuery preference. Neither
// has a control part, so neither color belongs on the track.
#[test]
fn cupertino_switch_label_colors_keep_distinct_targets_and_explicit_gaps() {
    let kind = "cupertino.CupertinoSwitch";
    let color = |member: &str, rgba: V| fact(&format!("{kind}.{member}"), rgba, undefined());
    let on = color("onLabelColor", json!([255, 0, 0, 255]));
    let off = color("offLabelColor", json!([0, 0, 255, 255]));
    let mut checks = Checks::default();
    for state in [false, true] {
        checks.then(vec![make(kind, state, vec![])], |r| {
            assert!(absent(&r[0], "unresolvedStyle"))
        });
        for (input, label, color) in [
            (&on, "onLabel", "#ff0000ff"),
            (&off, "offLabel", "#0000ffff"),
        ] {
            let input = input.clone();
            checks.then(
                vec![
                    convert(vec![vec![input.clone()]]),
                    make(kind, state, vec![input.clone()]),
                ],
                move |r| {
                    assert_eq!(r[0][0]["style"], json!([]));
                    assert_eq!(
                        r[0][0]["parts"],
                        json!([{"on":label,"unresolvedStyle":[],"style":[
                            {"property":"color","value":{"kind":"color","value":color},"from":input["from"]}
                        ]}])
                    );
                    assert_eq!(checked(&r[1]), state);
                    assert!(absent(&r[1]["control"], "parts"));
                    let gaps: Vec<_> = items(&r[1], "unresolvedStyle")
                        .iter()
                        .map(|d| json!([d["reason"], d["text"]]))
                        .collect();
                    let reason =
                        format!("The color of {label} of {kind} has no place in the model");
                    assert_eq!(gaps, [json!([reason, input["path"]])]);
                },
            );
        }
        checks.then(
            vec![make(kind, state, vec![on.clone(), off.clone()])],
            move |r| {
                let mut texts: Vec<_> = items(&r[0], "unresolvedStyle")
                    .iter()
                    .map(|d| d["text"].as_str().expect("text"))
                    .collect();
                texts.sort_unstable();
                assert_eq!(
                    texts,
                    [
                        format!("{kind}.offLabelColor"),
                        format!("{kind}.onLabelColor")
                    ]
                );
            },
        );
    }
    checks.finish();
}
