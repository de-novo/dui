//! Preserve the ownership of row and section appearance across nesting.
use super::*;
fn modified(mut v: V, modifiers: V) -> V {
    v["modifiers"] = modifiers;
    v
}
fn content(v: &V) -> &[V] {
    v["content"].as_array().expect("content")
}
fn kinds(v: &V) -> V {
    V::Array(
        content(v)
            .iter()
            .map(|n| n["control"].get("kind").unwrap_or(&n["content"]).clone())
            .collect(),
    )
}
#[test]
fn form_labels_group_boundaries_and_control_sizes() {
    let toggle = |s: &str| node("SwiftUI.Toggle", json!({"_":s,"isOn":true}));
    let field = node("SwiftUI.TextField", json!({"_":"Name","text":"Ada"}));
    let form = |style: &str, items: V| {
        modified(
            node("SwiftUI.Form", json!({"content":items})),
            json!([{"name":"formStyle","arguments":{"_":style}}]),
        )
    };
    let section = node(
        "SwiftUI.Section",
        json!({"_":"Net","content":[toggle("Wifi")]}),
    );
    let large = modified(
        toggle("Wifi"),
        json!([{"name":"controlSize","arguments":{"_":"large"}}]),
    );
    let rows = shown(
        "macos",
        vec![
            form("columns", json!([toggle("Wifi")])),
            form("columns", json!([field, toggle("Wifi")])),
            form("grouped", json!([section, toggle("Sound"), field])),
            form("grouped", json!([large])),
        ],
    );
    assert_eq!(kinds(&rows[0]), json!(["checkbox"]));
    assert_eq!(
        kinds(&rows[1]),
        json!([["Name"], "text-field", [""], "checkbox"])
    );
    assert_eq!(rows[2]["control"]["numbers"], json!({"sections":1}));
    let groups = content(&rows[2]);
    assert_eq!(groups.len(), 2);
    assert_eq!(kinds(&groups[0]), json!(["list-row"]));
    assert_eq!(kinds(&groups[1]), json!(["list-row", "list-row"]));
    for group in groups {
        assert_eq!(group["control"]["variant"], "grouped");
        let control = &group["content"][0]["content"][0]["control"];
        assert_eq!(control["kind"], "switch");
        assert_eq!(control["size"], "mini")
    }
    assert_eq!(
        rows[3]["content"][0]["content"][0]["content"][0]["control"]["size"],
        "large"
    )
}
fn text(s: &str, args: V) -> V {
    modified(node("SwiftUICore.Text", json!({"_":s})), args)
}
fn list(items: V) -> V {
    node("SwiftUI.List", json!({"content":items}))
}
fn modifier(name: &str, args: V) -> V {
    json!({"name":name,"arguments":args})
}
#[test]
fn tint_and_visibility_resolve_to_the_owning_edge() {
    let tint = |args: V| modifier("listRowSeparatorTint", args);
    let group = modified(
        node(
            "SwiftUI.Section",
            json!({"content":[text("A",json!([])),text("B",json!([modifier("listRowSeparator",json!({"_":"hidden"}))]))]}),
        ),
        json!([modifier(
            "listRowSeparator",
            json!({"_":"hidden","edges":"top"})
        )]),
    );
    let rows = ios(vec![
        list(json!([
            text("A", json!([])),
            text("B", json!([tint(json!({"_":"#ff0000"}))])),
            text("C", json!([])),
            text("D", json!([tint(json!({"_":"#0000ff","edges":"top"}))])),
            text("E", json!([tint(json!({"_":"#00ff00","edges":"bottom"}))]))
        ])),
        list(json!([group])),
    ]);
    let colors = content(&rows[0]["content"][0])
        .iter()
        .map(|v| v["style"].get("rowDividerColor"))
        .collect::<Vec<_>>();
    assert_eq!(
        json!(colors),
        json!(["#ff0000", "#ff0000", "#0000ff", null, "#00ff00"])
    );
    let numbers = content(&rows[1]["content"][0])
        .iter()
        .map(|v| &v["control"]["numbers"])
        .collect::<Vec<_>>();
    assert_eq!(
        json!(numbers),
        json!([{"no-line-above":1},{"no-line-above":1,"no-line-below":1}])
    )
}
#[test]
fn guides_backgrounds_and_badges() {
    let guide = |edge: &str, n: i32| {
        modifier(
            "alignmentGuide",
            json!({"_":format!("listRowSeparator{edge}"),"result":n}),
        )
    };
    let background = |v: V| modifier("listRowBackground", json!({"_":v}));
    let section = modified(
        node(
            "SwiftUI.Section",
            json!({"content":[text("A",json!([])),text("B",json!([background(node("SwiftUICore.Text",json!({"_":"G"})))]))]}),
        ),
        json!([background(json!("#ff0000"))]),
    );
    let badge = |n: i32| modifier("badge", json!({"_":n}));
    let prominence = |s: &str| modifier("badgeProminence", json!({"_":s}));
    let rows = shown(
        "macos",
        vec![
            list(json!([text(
                "A",
                json!([guide("Leading", 40), guide("Trailing", 60)])
            )])),
            list(json!([section])),
            list(json!([
                text("A", json!([badge(3)])),
                text("B", json!([badge(4), prominence("increased")])),
                text("C", json!([badge(0), prominence("decreased")]))
            ])),
        ],
    );
    assert_eq!(
        rows[0]["content"][0]["control"]["numbers"],
        json!({"line-start":40,"line-end":60})
    );
    let group = content(&rows[1]["content"][0]);
    assert_eq!(
        group[0]["slots"]["background"][0]["style"]["background"],
        "#ff0000"
    );
    assert_eq!(group[1]["slots"]["background"][0]["content"], json!(["G"]));
    let badges = content(&rows[2]);
    assert_eq!(badges.len(), 3);
    assert_eq!(badges[0]["slots"]["badge"], json!(["3"]));
    assert_eq!(badges[1]["slots"]["badge"], json!(["4"]));
    assert!(badges[2]["slots"].get("badge").is_none());
    assert_eq!(badges[1]["control"]["numbers"], json!({"prominentBadge":1}));
    for i in [0, 2] {
        assert!(badges[i]["control"].get("numbers").is_none())
    }
}
