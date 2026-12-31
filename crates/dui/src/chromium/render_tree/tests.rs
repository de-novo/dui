use super::render_tree;
use serde_json::{Value, json};

fn style() -> Value {
    let mut style = json!({
        "color":"rgb(0, 0, 0)","backgroundColor":"rgba(0, 0, 0, 0)","fontSize":"16px",
        "fontWeight":"400","display":"block","lineHeight":"normal","fontFamily":"Inter",
        "position":"static","flexDirection":"row","justifyContent":"normal",
        "alignItems":"normal","borderRadius":"0px","gap":"normal",
    });
    for side in ["Top", "Right", "Bottom", "Left"] {
        style[format!("margin{side}")] = "0px".into();
        style[format!("padding{side}")] = "0px".into();
        style[format!("border{side}Width")] = "0px".into();
    }
    style
}

fn element(tag: &str, changes: Value) -> Value {
    let mut element = json!({
        "tag":tag,"role":null,"parent":null,"domParent":0,"busy":false,"ownTexts":[],
        "shown":null,"names":null,"rect":{"x":0,"y":0,"width":10,"height":10},
        "style":style(),"attributes":{},
    });
    for (key, value) in changes.as_object().expect("changes") {
        element[key] = value.clone();
    }
    element
}

fn tree(elements: &[Value]) -> Vec<Value> {
    render_tree(&json!({"elements":elements}))
}

fn labels(names: Value) -> Value {
    let nodes = tree(&[element("button", json!({"names":names}))]);
    nodes[0]["attributes"]["aria-label"].clone()
}

#[test]
fn an_id_comes_from_the_test_id_the_id_the_role_or_the_place() {
    let nodes = tree(&[
        element("main", json!({})),
        element(
            "div",
            json!({"parent":0,"role":"tab","attributes":{"data-testid":"a","id":"b"}}),
        ),
        element(
            "div",
            json!({"parent":0,"role":"tab","attributes":{"id":"b"}}),
        ),
        element("div", json!({"parent":2,"role":"tab"})),
        element("div", json!({"parent":3,"attributes":{"id":""}})),
        element("p", json!({"parent":4})),
    ]);
    let ids: Vec<_> = nodes.iter().map(|node| node["id"].as_str()).collect();
    assert_eq!(
        ids,
        [
            "main#0",
            "[data-testid=a]",
            "#b",
            "div[role=tab]#2",
            "div#3",
            "p#0"
        ]
        .map(Some)
    );
    let parents: Vec<_> = nodes.iter().map(|node| node["parentId"].as_str()).collect();
    assert_eq!(
        parents,
        [
            None,
            Some("main#0"),
            Some("main#0"),
            Some("#b"),
            Some("div[role=tab]#2"),
            Some("div#3")
        ]
    );
    assert_eq!(nodes[1]["role"], "tab");
    assert!(nodes[0].get("role").is_none());
}

#[test]
fn a_text_is_its_own_before_what_is_shown() {
    let long = "가".repeat(130);
    let nodes = tree(&[
        element("p", json!({"ownTexts":[" a  b ","\n","c"],"shown":"other"})),
        element("button", json!({"shown":"  two\n lines "})),
        element("p", json!({"ownTexts":[long]})),
        element("p", json!({})),
    ]);
    let texts: Vec<_> = nodes.iter().map(|node| node["text"].as_str()).collect();
    assert_eq!(
        texts,
        [
            Some("a  b c"),
            Some("two lines"),
            Some("가".repeat(120).as_str()),
            Some("")
        ]
    );
}

#[test]
fn a_control_without_text_takes_the_first_name_that_is_not_blank() {
    let mut names = json!({
        "labelledBy":[" By  ",null,"id"],"labels":["\u{a0} One ","Two\n2"],"linkedLabels":["Linked"],
        "wrappingLabel":" Wrapping  label ","buttonValue":" Send ",
        "description":{"ariaLabel":"","alt":"Icon","text":"unused"},
    });
    for (name, expected) in [
        ("labelledBy", "By id"),
        ("labels", "One Two 2"),
        ("linkedLabels", "Linked"),
        ("wrappingLabel", "Wrapping label"),
        ("buttonValue", "Send"),
        ("description", "Icon"),
    ] {
        assert_eq!(labels(names.clone()), expected, "{name}");
        names[name] = Value::Null;
    }
    assert_eq!(labels(names), Value::Null);
    assert_eq!(
        labels(json!({"buttonValue":"x".repeat(130)})),
        "x".repeat(120)
    );

    let named = json!({"labels":["Label"]});
    for attribute in ["aria-label", "title", "placeholder"] {
        let nodes = tree(&[element(
            "input",
            json!({"names":named,"attributes":{attribute:"Own"}}),
        )]);
        assert_ne!(nodes[0]["attributes"]["aria-label"], "Label");
    }
    let nodes = tree(&[element("button", json!({"names":named,"shown":"Text"}))]);
    assert!(nodes[0]["attributes"].get("aria-label").is_none());
}

#[test]
fn attributes_leave_out_what_is_empty_except_disabled() {
    let nodes = tree(&[
        element(
            "input",
            json!({"domParent":3,"attributes":{
                "id":"","type":"text","href":"h".repeat(130),"disabled":"","class":format!("  {} ", "c".repeat(170)),
            }}),
        ),
        element("p", json!({"domParent":null,"attributes":{"class":"  "}})),
        element("p", json!({"attributes":{"disabled":"disabled"}})),
    ]);
    assert_eq!(
        nodes[0]["attributes"].to_string(),
        json!({"type":"text","href":"h".repeat(120),"disabled":"true","data-dui-dom-parent":"p3","class":"c".repeat(160)})
            .to_string()
    );
    assert!(nodes[1].get("attributes").is_none());
    assert_eq!(nodes[2]["attributes"]["disabled"], "disabled");
}

#[test]
fn a_node_has_whole_pixels_and_only_the_styles_that_say_something() {
    let mut styled = style();
    for (property, value) in [
        ("display", "inline-flex"),
        ("lineHeight", "24px"),
        ("position", "absolute"),
        ("alignItems", "center"),
        ("borderRadius", "8px"),
        ("gap", "4px 2px"),
        ("marginTop", "-2.5px"),
        ("marginRight", "auto"),
        ("paddingLeft", "10.5%"),
        ("borderLeftWidth", "1.4px"),
    ] {
        styled[property] = value.into();
    }
    styled["fontFamily"] = "f".repeat(90).into();
    let nodes = tree(&[
        element(
            "div",
            json!({"style":styled,"textLines":2,"rect":{"x":-0.5,"y":2.5,"width":10.4,"height":1.6}}),
        ),
        element("div", json!({})),
    ]);
    let node = &nodes[0];
    assert_eq!(node["textLines"], 2);
    assert_eq!(node["rect"], json!({"x":0,"y":3,"width":10,"height":2}));
    assert_eq!(
        node["style"].to_string(),
        json!({
            "color":"rgb(0, 0, 0)","backgroundColor":"rgba(0, 0, 0, 0)","fontSize":"16px",
            "fontWeight":"400","display":"inline-flex","lineHeight":"24px",
            "fontFamily":"f".repeat(80),"position":"absolute","flexDirection":"row",
            "alignItems":"center",
        })
        .to_string()
    );
    assert_eq!(
        node["boxModel"],
        json!({
            "margin":{"top":-2,"right":0,"bottom":0,"left":0},
            "padding":{"top":0,"right":0,"bottom":0,"left":11},
            "border":{"top":0,"right":0,"bottom":0,"left":1},
            "borderRadius":"8px","gap":"4px 2px",
        })
    );
    assert!(nodes[1]["boxModel"].get("borderRadius").is_none());
    assert!(nodes[1]["boxModel"].get("gap").is_none());
    assert!(nodes[1]["style"].get("flexDirection").is_none());
    assert!(nodes[1].get("textLines").is_none());
    assert_eq!(render_tree(&Value::Null), Vec::<Value>::new());
}
