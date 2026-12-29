use dui_native_map::{
    FactValue as F,
    content::{
        compile,
        widgets::{layout::scroll, selection::ranges},
    },
};
use serde_json::{Value, json};

fn fact(v: Value) -> F {
    serde_json::from_value(v).expect("widget fact")
}

#[test]
fn only_a_complete_include_replaces_both_dimensions() {
    let catalog = compile(&[serde_json::from_str(include_str!(
        "../../../rules/input/content/android-parts.v1.json"
    ))
    .expect("android rules")])
    .expect("base rules");
    let original = json!({"layout_width":10,"layout_height":20,"layout_margin":4,"padding":2});
    let mut args = json!({"layout":{"type":"FrameLayout","arguments":original},"layout_width":50,"layout_gravity":"end"});
    let at = |args: &Value| {
        catalog
            .tree("android")
            .layout(&fact(json!({"type":"include","arguments":args})))
            .at("arguments")
            .to_json()
    };
    assert_eq!(at(&args), original);
    args["layout_height"] = json!(60);
    args["visibility"] = json!("gone");
    assert_eq!(
        at(&args),
        json!({"layout_width":50,"layout_height":60,"layout_gravity":"end","padding":2,"visibility":"gone"})
    )
}

#[test]
fn swift_selection_can_hold_several_ranges() {
    let read = |args: Value| {
        ranges(&fact(
            json!({"type":"SwiftUI.TextSelection","arguments":args}),
        ))
    };
    assert_eq!(read(json!({"range":[0,5]})), Some(vec![[0, 5]]));
    assert_eq!(
        read(json!({"ranges":[[0,1],[2,4]]})),
        Some(vec![[0, 1], [2, 4]])
    );
    assert_eq!(read(json!({"insertionPoint":3})), None)
}

#[test]
fn reversed_offsets_are_ordered_but_a_caret_is_not_a_range() {
    let read = |args: Value| ranges(&fact(json!({"type":"TextRange","arguments":args})));
    assert_eq!(read(json!({"start":4,"end":1})), Some(vec![[1, 4]]));
    assert_eq!(
        read(json!({"baseOffset":0,"extentOffset":2})),
        Some(vec![[0, 2]])
    );
    assert_eq!(read(json!({"index":2})), None)
}

#[test]
fn only_elements_without_explicit_shrink_keep_their_length_along_the_scroll_axis() {
    let children = fact(
        json!([{"kind":"element"},{"kind":"text"},{"kind":"element","style":[{"property":"shrink","value":{"value":1}}]}]),
    );
    let check = |direction: &str, axis: &str, overflow: &str| {
        let style = fact(
            json!([{"property":"direction","value":{"value":direction}},{"property":axis,"value":{"value":overflow}}]),
        );
        scroll(children.items(), &style, &F::Null).map(|patch| patch.to_json())
    };
    for patch in [
        check("column", "overflowY", "scroll"),
        check("row-reverse", "overflowX", "auto"),
    ] {
        let result = patch.expect("scrolling along the container");
        assert_eq!(result["indices"], json!([0]));
        assert_eq!(result["declaration"]["value"]["value"], 0);
    }
    assert!(check("column", "overflowX", "scroll").is_none());
    assert!(check("column", "overflowY", "hidden").is_none());
    assert!(check("", "overflowY", "auto").is_none());
}

#[test]
fn an_include_keeps_source_order_and_only_overrides_complete_dimensions() -> Result<(), String> {
    let rules = fact(
        serde_json::from_str(include_str!(
            "../../../rules/input/content/android-parts.v1.json"
        ))
        .expect("android layout rules"),
    );
    let catalog = compile(&[rules])?;
    let tree = catalog.tree("android");
    let item = |width: Value| {
        fact(json!({
            "type":"include", "location":{"file":"screen.xml","line":12},
            "arguments":{
                "layout":{"result":{"type":"FrameLayout","arguments":{"layout_width":10,"layout_height":20},
                    "facts":[{"path":"R.attr.layout_margin","value":4},{"path":"R.attr.padding","value":2}]}},
                "layout_width":width
            },
            "facts":[{"path":"R.attr.layout_height","value":60},{"path":"R.attr.layout_margin","value":7}]
        }))
    };
    let missing = tree.layout(&item(json!({"\u{0000}undefined":true})));
    assert_eq!(
        missing.at("arguments").at("layout_width").number(),
        Some(10.)
    );
    assert_eq!(
        missing.at("facts").items()[0].at("value").number(),
        Some(4.)
    );
    let complete = tree.layout(&item(json!(50)));
    assert_eq!(complete.at("location").string("file"), Some("screen.xml"));
    assert_eq!(
        complete.at("arguments").at("layout_width").number(),
        Some(50.)
    );
    let paths = complete
        .at("facts")
        .items()
        .iter()
        .filter_map(|f| f.string("path"))
        .collect::<Vec<_>>();
    assert_eq!(
        paths,
        [
            "R.attr.padding",
            "R.attr.layout_height",
            "R.attr.layout_margin"
        ]
    );
    Ok(())
}

#[test]
fn flutter_app_diagnostics_depend_on_supplied_facts_not_their_length() -> Result<(), String> {
    let catalog = compile(&[])?;
    let tree = catalog.tree("flutter");
    let mut node = fact(json!({"type":"AccountBadge","platform":"flutter"}));
    assert_eq!(
        tree.unknown(&node, false).as_deref(),
        Some("What AccountBadge of the app builds is not known")
    );
    assert_eq!(tree.unknown(&node, true), None);
    node.put("facts", F::List(vec![]));
    assert_eq!(tree.unknown(&node, false), None);
    Ok(())
}
