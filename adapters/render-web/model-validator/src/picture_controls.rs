//! Ordered user-agent declarations for the web picture fixtures.
//! The empty key is the fallback for types without a distinct box.
use serde_json::{Map, Value, json};

fn sides(name: &str, values: [u8; 4]) -> Map<String, Value> {
    ["Top", "End", "Bottom", "Start"]
        .into_iter()
        .zip(values)
        .map(|(side, n)| (format!("{name}{side}"), json!(format!("{n}px"))))
        .collect()
}

fn bordered(button: bool) -> Value {
    let mut style = Map::new();
    style.insert("borderWidth".into(), json!("2px"));
    style.insert(
        "borderStyle".into(),
        json!(if button { "outset" } else { "inset" }),
    );
    style.insert("borderColor".into(), json!("#767676"));
    let pad = if button { 6 } else { 2 };
    style.extend(sides("padding", [1, pad, 1, pad]));
    if button {
        style.insert("boxSizing".into(), json!("border-box"));
        style.insert("textAlign".into(), json!("center"));
    } else {
        style.insert("background".into(), json!("#ffffff"));
    }
    Value::Object(style)
}

fn checkable(margin: [u8; 4]) -> Value {
    let mut style = sides("margin", margin);
    style.insert("boxSizing".into(), json!("border-box"));
    Value::Object(style)
}

pub(super) fn styles() -> Value {
    json!({
        "button": {"": bordered(true)},
        "progress": {"": {"boxSizing": "border-box", "verticalAlign": "-0.2em"}},
        "input": {
            "": bordered(false),
            "checkbox": checkable([3, 3, 3, 4]),
            "radio": checkable([3, 3, 0, 5]),
            "range": sides("margin", [2; 4]),
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn control_boxes_keep_the_extraction_order() {
        let styles = styles();
        assert_eq!(
            styles["button"][""].to_string(),
            concat!(
                r##"{"borderWidth":"2px","borderStyle":"outset","borderColor":"#767676","##,
                r#""paddingTop":"1px","paddingEnd":"6px","paddingBottom":"1px","paddingStart":"6px","#,
                r#""boxSizing":"border-box","textAlign":"center"}"#
            )
        );
        assert_eq!(styles["progress"][""]["verticalAlign"], "-0.2em");
        let input = &styles["input"];
        assert_eq!(input[""]["borderStyle"], "inset");
        assert_eq!(input[""]["background"], "#ffffff");
        assert_eq!(input["checkbox"]["marginStart"], "4px");
        assert_eq!(input["radio"]["marginStart"], "5px");
        assert_eq!(input["radio"]["marginBottom"], "0px");
        assert_eq!(
            input["range"].to_string(),
            r#"{"marginTop":"2px","marginEnd":"2px","marginBottom":"2px","marginStart":"2px"}"#
        );
    }
}
