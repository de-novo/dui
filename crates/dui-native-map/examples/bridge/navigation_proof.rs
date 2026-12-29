//! Regression cases of the navigation rules, on plain values.
use crate::plain;
use serde_json::{Value, json};
/// Run each action on an empty record. A row holds the answer and the record.
fn run(cases: Value) -> Vec<Value> {
    let cases = cases.as_array().expect("cases");
    let rows = cases.iter().map(|case| {
        let found = json!({"numbers":{},"slots":{},"style":[],"states":[],"children":[]});
        let context = json!({"rule":case[2],"given":case[3]});
        let action = case[0].as_str().expect("action");
        let [found, read, context] = [&found, &case[1], &context].map(plain::marked);
        let (found, answer) = plain::added(action, &found, &read, &context)
            .unwrap_or_else(|failed| panic!("{case}: {failed}"));
        json!([answer.json(), found.json()])
    });
    rows.collect()
}
#[test]
fn outline_requires_expanded_ancestors_and_valid_hidden_descendants() {
    let row = |s: &str, children: Value| json!({"item":s,"cell":s,"items":children});
    let fruit = row(
        "Fruit",
        json!([row("Citrus", json!([row("Lemon", json!([]))]))]),
    );
    let request = |items: Value, expanded: Value| json!(["outline",{"arguments":{"rows":items,"open":expanded}},{"outline":"rows","expanded":"open"},{}]);
    let items = json!([fruit, row("Bread", json!([]))]);
    let cases = run(json!([
        request(items.clone(), json!([])),
        request(items.clone(), json!(["Citrus"])),
        request(items.clone(), json!(["Fruit"])),
        request(items, json!(["Fruit", "Citrus"])),
        request(json!([row("Fruit", json!([{"item":"Apple"}]))]), json!([])),
        request(json!("closure"), json!([]))
    ]));
    for i in [0, 1] {
        assert_eq!(cases[i][1]["children"], json!(["Fruit", "Bread"]))
    }
    assert_eq!(cases[2][1]["children"], json!(["Fruit", "Citrus", "Bread"]));
    assert_eq!(
        cases[3][1]["children"],
        json!(["Fruit", "Citrus", "Lemon", "Bread"])
    );
    for i in [4, 5] {
        assert_eq!(cases[i][0], false)
    }
}
fn node(kind: &str, args: Value) -> Value {
    json!({"type":format!("UIKit.UICellAccessory.{kind}"),"arguments":args})
}
fn system(kind: &str) -> Value {
    node(kind, json!({}))
}
fn custom(id: &str, place: Value) -> Value {
    node(
        "customView",
        json!({"id":id,"configuration":node("CustomViewConfiguration",json!({"placement":place}))}),
    )
}
fn position(label: &str, other: &str) -> Value {
    node(
        "Placement.trailing",
        json!({"at":node("Placement.position",json!({(label):system(other)}))}),
    )
}
#[test]
fn accessories_keep_system_order_header_placement_and_custom_positions() {
    let request = |value: Value| json!(["accessories",value,{"accessories":{"leading":["delete","outlineDisclosure"],"trailing":["label","checkmark","disclosureIndicator","outlineDisclosure"]}},{}]);
    let placed = |label: &str, other: &str| {
        request(json!([
            custom("a", position(label, other)),
            system("checkmark"),
            system("disclosureIndicator")
        ]))
    };
    let rows = run(json!([
        request(json!(
            [
                "disclosureIndicator",
                "label",
                "outlineDisclosure",
                "checkmark"
            ]
            .map(system)
        )),
        request(json!([node(
            "outlineDisclosure",
            json!({"options":node("OutlineDisclosureOptions",json!({"style":".header"}))})
        )])),
        request(json!([
            system("checkmark"),
            custom("a", json!(".trailing()")),
            custom("b", json!(".trailing()")),
            custom("c", json!("leading")),
            system("delete")
        ])),
        placed("before", "disclosureIndicator"),
        placed("after", "checkmark"),
        placed("after", "label"),
        placed("before", "label"),
        request(json!([custom(
            "a",
            node("Placement.trailing", json!({"at":"closure"}))
        )])),
        request(json!([custom("a", Value::Null)]))
    ]));
    let names = |i: usize, key: &str| {
        rows[i][1]["slots"][key]
            .as_array()
            .expect("side")
            .iter()
            .map(|item| {
                item["arguments"]["id"].as_str().unwrap_or_else(|| {
                    item["type"]
                        .as_str()
                        .expect("type")
                        .rsplit('.')
                        .next()
                        .expect("name")
                })
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(names(0, "leading"), ["outlineDisclosure"]);
    assert_eq!(
        names(0, "trailing"),
        ["label", "checkmark", "disclosureIndicator"]
    );
    assert_eq!(names(1, "trailing"), ["outlineDisclosure"]);
    assert_eq!(names(2, "leading"), ["delete", "c"]);
    assert_eq!(names(2, "trailing"), ["a", "b", "checkmark"]);
    for i in [3, 4] {
        assert_eq!(
            names(i, "trailing"),
            ["checkmark", "a", "disclosureIndicator"]
        )
    }
    assert_eq!(
        names(5, "trailing"),
        ["checkmark", "disclosureIndicator", "a"]
    );
    assert_eq!(
        names(6, "trailing"),
        ["a", "checkmark", "disclosureIndicator"]
    );
    for i in [7, 8] {
        assert_eq!(rows[i][0], false)
    }
}
fn page(name: &str) -> Value {
    json!({"type":"Page","arguments":{"title":name,"content":format!("{name} content")}})
}
fn titles(v: &Value) -> Vec<&str> {
    v.as_array()
        .expect("entries")
        .iter()
        .map(|item| item["arguments"]["title"].as_str().expect("title"))
        .collect()
}
#[test]
fn search_accessories_and_sidebar_group_selection() {
    let rule = json!({"type":"Page","same":["Group","Search"],"selected":"chosen","by":["title"],"search":{"type":"Search"},"accessory":"above","groups":["Group"],"group":"children","split":["Group"],"sidebar":{"when":{"wide":true},"items":"rows","parts":{"header":"top"}}});
    let group =
        json!({"type":"Group","arguments":{"title":"More","children":[page("Two"),page("Three")]}});
    let cases = run(json!([
    ["tabs",[page("One"),{"type":"Search","arguments":{"title":"Find"}}],rule,{"above":"Playing"}],
    ["tabs",[page("One")],rule,{"above":"Playing","isAccessoryEnabled":false}],
    ["tabs",[page("One"),group],rule,{"wide":true,"chosen":"Three","top":"Header"}],
    ["tabs",[group],rule,{}],
    ["tabs",[page("One")],rule,{"wide":true,"rows":[{"type":"Row","arguments":{"content":page("One"),"contentConfiguration":"own","accessories":["New"]}}]}]
    ]));
    let slots = &cases[0][1]["slots"];
    let bar = &slots["tab-bar"][0];
    assert_eq!(titles(&bar["content"]), ["One"]);
    assert_eq!(bar["content"][0]["arguments"]["isSelected"], true);
    assert_eq!(titles(&bar["slots"]["search"]), ["Find"]);
    assert_eq!(bar["slots"]["accessory"], json!(["Playing"]));
    assert_eq!(slots["content"], json!(["One content"]));
    assert!(
        cases[1][1]["slots"]["tab-bar"][0]["slots"]
            .get("accessory")
            .is_none()
    );
    let side = &cases[2][1]["slots"]["sidebar"][0];
    assert_eq!(titles(&side["content"]), ["One", "More", "Two", "Three"]);
    assert_eq!(side["content"][1]["control"]["variant"], "section");
    assert_eq!(side["content"][3]["control"]["state"][0], "selected");
    for i in [0, 2] {
        assert!(side["content"][i]["control"].get("state").is_none())
    }
    assert_eq!(side["slots"]["header"][0]["content"], json!(["Header"]));
    assert_eq!(cases[2][1]["slots"]["content"], json!(["Three content"]));
    assert_eq!(cases[3][0], false);
    assert_eq!(
        cases[4][1]["slots"]["sidebar"][0]["content"][0]["arguments"],
        json!({"contentConfiguration":"own","accessories":["New"]})
    );
}
#[test]
fn top_tabs_hide_sidebar_entries_and_pin_last() {
    let mut pages = json!([page("One"), page("Two"), page("Three")]);
    pages[0]["arguments"]["place"] = json!("Placement.pinned");
    pages[1]["arguments"]["place"] = json!("Placement.sidebarOnly");
    let rule = json!({"type":"Page","selected":"chosen","by":["title"],"top":{"when":{"width":"regular"},"place":"place","hidden":["sidebarOnly"],"opens":{"mode":"sidebar"}}});
    let rows = run(json!([
    ["tabs",pages,rule,{"width":"regular","chosen":"Three","mode":"sidebar"}],
    ["tabs",pages,rule,{"width":"regular"}],
    ["tabs",pages,rule,{"width":"compact"}]
    ]));
    let wide = &rows[0][1]["slots"];
    let bar = &wide["top-tabs"][0];
    assert!(wide.get("tab-bar").is_none());
    assert_eq!(titles(&bar["content"]), ["Three", "One"]);
    assert_eq!(bar["content"][0]["arguments"]["isSelected"], true);
    assert!(bar["content"][0].get("control").is_none());
    assert!(bar["content"][1]["arguments"].get("isSelected").is_none());
    assert_eq!(bar["content"][1]["control"]["variant"], "pinned");
    assert_eq!(
        bar["control"]["numbers"],
        json!({"top-tabs":1,"sidebar-button":1})
    );
    assert_eq!(wide["content"], json!(["Three content"]));
    assert_eq!(
        rows[1][1]["slots"]["top-tabs"][0]["control"]["numbers"],
        json!({"top-tabs":1})
    );
    let narrow = &rows[2][1]["slots"];
    assert!(narrow.get("top-tabs").is_none());
    assert_eq!(
        titles(&narrow["tab-bar"][0]["content"]),
        ["One", "Two", "Three"]
    );
}
