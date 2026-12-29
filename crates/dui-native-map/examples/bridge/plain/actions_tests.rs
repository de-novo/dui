//! The actions of tables, widgets and values on plain values: what they share with their caller,
//! and the callbacks that only pass through the shipped crate.
use super::*;
use serde_json::{Value as Json, json};

fn run(name: &str, args: &[Value]) -> Value {
    content_operation(name, args).unwrap_or_else(|failed| panic!("{name}: {failed}"))
}
fn failure_of(name: &str, args: &[Value]) -> Option<String> {
    content_operation(name, args).err()
}
fn of(json: Json) -> Value {
    marked(&json)
}

#[test]
fn separators_share_the_control_and_leave_short_lists_alone() {
    let (items, control) = (of(json!(["a", "b", ["c"]])), of(json!({"kind":"divider"})));
    let out = run("widgets.between", &[control.clone(), items.clone()]);
    let line = json!({"control":{"kind":"divider"}});
    assert_eq!(out.json(), json!(["a", line, "b", line, ["c"]]));
    assert!(same(&part(&out, "1.control"), &control));
    assert!(same(&part(&out, "4"), &part(&items, "2")));
    let whole = run("widgets.between", &[Value::Missing, items.clone()]);
    assert!(same(&whole, &items));
    assert_eq!(
        failure_of("widgets.between", &[control]).as_deref(),
        Some("TypeError: Cannot read properties of undefined (reading 'length')")
    );
    let none = run("widgets.declarations", &[of(json!([])), of(json!({}))]);
    assert_eq!(none.json(), json!([]));
    let platform = Value::Text("ios".into());
    let none = run("widgets.states", &[Value::Missing, platform, of(json!({}))]);
    assert_eq!(none.json(), json!([]));
}

#[test]
fn a_callback_comes_back_as_the_same_one_and_a_missing_argument_keeps_its_name() {
    let callback = Value::Operation(Operation::recorded(Ok(Value::Null)));
    let node = json!({"platform":"flutter","type":"material.Switch","kind":"switch",
        "arguments":{"value":true,"onFocusChange":{"$undefined":true}}});
    let node = of(node);
    scope(&[node.clone(), callback.clone()], |args| {
        set(args[0].field("arguments"), text("onChanged"), args[1])
    });
    let made = run("widgets.prepare", &[node]);
    assert!(same(&part(&made, "arguments.onChanged"), &callback));
    let names = part(&made, "arguments").fields();
    let missing = names.iter().find(|(name, _)| **name == *"onFocusChange");
    assert!(matches!(missing, Some((_, Value::Missing))));
}

#[test]
fn rows_without_data_fill_a_page_up_to_a_limit() {
    let row = of(json!({"control":{"kind":"table-row"},"platform":"flutter"}));
    let fill = |count: f64| {
        let content = of(json!(["first"]));
        let args = [content.clone(), Value::Number(count), row.clone()];
        content_operation("tables.fill", &args).map(|length| (length.json(), content.items()))
    };
    let (length, items) = fill(2.7).expect("two rows");
    assert_eq!((length, items.len()), (json!(3), 3));
    assert!(!same(
        &part(&items[1], "control"),
        &part(&items[2], "control")
    ));
    for count in [0., -1., f64::NAN] {
        assert_eq!(fill(count).expect("no row").1.len(), 1)
    }
    let failed = fill(1e9).err();
    let expected = "RangeError: 1000000000 empty rows are too many";
    assert_eq!(failed.as_deref(), Some(expected));
}

#[test]
fn an_unknown_operation_says_so() {
    for (name, reason) in [
        (
            "windows.other",
            "TypeError: windows.other is not an operation",
        ),
        ("other.rows", "TypeError: other.rows is not an operation"),
    ] {
        assert_eq!(failure_of(name, &[]).as_deref(), Some(reason))
    }
}
