//! The rules around an element on plain values, against the answers that the bridge gave for
//! JavaScript objects. A case in around_cases.txt has the facts, the facts around and the answer.
use super::*;
use dui_native_map::FactValue;

/// The answer as the recording writes it: members in order, and a missing value under a name.
fn written(v: &Value) -> String {
    let quoted = |text: &str| serde_json::Value::from(text).to_string();
    match v {
        Value::Missing => quoted("$undefined"),
        Value::Null => "null".to_owned(),
        Value::Bool(truth) => truth.to_string(),
        Value::Number(0.) => "0".to_owned(),
        Value::Number(_) => scope(std::slice::from_ref(v), |args| string_value(args[0])),
        Value::Text(text) => quoted(text),
        Value::List(_) => {
            let items = v.items().iter().map(written).collect::<Vec<_>>();
            format!("[{}]", items.join(","))
        }
        Value::Record(_) => {
            let fields = v.fields();
            let members = fields
                .iter()
                .map(|(name, member)| format!("{}:{}", quoted(name), written(member)));
            format!("{{{}}}", members.collect::<Vec<_>>().join(","))
        }
        Value::Instant(_) | Value::Operation(_) => panic!("no date and no operation is an answer"),
    }
}

#[test]
fn facts_around_an_element_give_the_recorded_answers() {
    let cases = include_str!("around_cases.txt");
    let lines: Vec<&str> = cases.lines().filter(|line| !line.is_empty()).collect();
    assert_eq!((lines.len() % 3, lines.len() / 3), (0, 459));
    let read = |line: &str| serde_json::from_str::<FactValue>(line).expect("a fact");
    for case in lines.chunks(3) {
        let (given, context) = (read(case[0]), read(case[1]));
        let answer = scope(&[], |_| {
            match around::facts(super::facts::live(&given), super::facts::live(&context)) {
                Ok(made) => format!("ok {}", written(&value(made))),
                Err(failed) => format!("err {}", string_value(failed)),
            }
        });
        assert_eq!(answer, case[2], "{} around {}", case[0], case[1]);
    }
}

#[test]
fn a_grid_with_more_cells_than_the_limit_is_an_error() {
    let grid = |size: f64| {
        let columns = serde_json::json!({"api":
            "androidx.compose.foundation.lazy.grid.GridCells.FixedSize",
            "args":{"size":{"value":size,"unit":"dp"}}});
        let path = "androidx.compose.foundation.lazy.grid.LazyGridDslKt.LazyVerticalGrid";
        let fact = serde_json::json!([{"platform":"Compose","path":path,
            "value":{"columns":{"value":columns}}}]);
        let room = serde_json::json!([{"platform":"Compose",
            "path":"androidx.compose.ui.unit.Constraints.maxWidth","value":100000}]);
        scope(&[marked(&fact), marked(&room)], |args| {
            around::facts(args[0], args[1])
                .map(|made| written(&value(made)))
                .map_err(string_value)
        })
    };
    let three = r#""sizes":[{"value":30000,"unit":"dp"},{"value":30000,"unit":"dp"},{"value":30000,"unit":"dp"}]"#;
    assert!(grid(30000.).is_ok_and(|made| made.contains(three)));
    assert_eq!(
        grid(1.).err().as_deref(),
        Some("RangeError: 100000 items are too many")
    );
}

#[test]
fn a_text_in_the_place_of_the_arguments_keeps_the_layout_and_stays_one_unread_argument() {
    let layout = |args: &str| {
        let fact = serde_json::json!([{"platform":"GTK","path":"Widget.layout-manager",
            "value":{"api":"Gtk.BoxLayout","args":args}}]);
        scope(&[marked(&fact)], |args| {
            around::facts(args[0], NONE).map(|made| written(&value(made)))
        })
    };
    let kept = r#""model":{"property":"display","value":{"kind":"keyword","value":"flex"}}"#;
    let unread = r#""path":"BoxLayout.args","platform":"GTK","value":"-0""#;
    for (args, named) in [("-0", true), ("", false)] {
        let made = layout(args).unwrap_or_default();
        assert!(made.contains(kept), "{made}");
        assert_eq!(made.contains(unread), named, "{made}");
        assert_eq!(made.contains("BoxLayout."), named, "{made}");
    }
}

#[test]
fn a_rule_that_no_table_has_says_so() {
    let refused = scope(&[], |_| {
        around::rule("modifiers", "sorted").map_or_else(string_value, |_| String::new())
    });
    let reason = "Error: The rules around an element have no modifiers.sorted";
    assert_eq!(refused, reason);
}
