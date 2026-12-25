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
