// Separate panels leave the original comparisons at their original positions.
use super::{CORAL, GOLD, INK, Item, Probe};
use serde_json::{Value, json};

pub(super) const COUNT: usize = 8;

pub(super) fn panels(w: i32, h: i32) -> [Probe; COUNT] {
    let child = || Item::new(GOLD).at(24, 12).size(w - 64, h - 24);
    let parent = || Item::new(INK).at(16, 8).size(w - 64, h - 24);
    let overlap = || parent().child(child());
    let faded = || overlap().set("opacity", 0.5);
    let layer = |item| Probe::new("layer.enabled", true, item);
    [
        Probe::new(
            "transform",
            json!([
                {"type":"Scale","origin":{"x":8,"y":4},"xScale":2,"yScale":1},
                {"type":"Rotation","angle":90},
                {"type":"Translate","x":32,"y":12}
            ]),
            Item::new(CORAL).at(32, 24).size(36, 20),
        ),
        Probe::new("opacity", 0.5, overlap()),
        Probe::new("clip", true, faded()),
        layer(overlap().set("clip", false)),
        layer(
            parent()
                .set("opacity", 0.5)
                .child(child().set("opacity", 0.5)),
        ),
        Probe {
            ancestor: Some(("rotation", json!(180))),
            ..layer(faded().set("clip", true))
        },
        Probe::new("opacity", 0.5, overlap().set("layer.enabled", true)),
        Probe {
            ancestor: Some(("opacity", json!(0.5))),
            ..layer(faded())
        },
    ]
}

pub(super) fn qml_list(ops: &[Value]) -> String {
    let mut list = vec![];
    for op in ops {
        let kind = op["type"].as_str().expect("QML transform type");
        let mut args = vec![];
        for (name, value) in op.as_object().expect("transform") {
            if let Some(fields) = value.as_object() {
                for (key, v) in fields {
                    args.push(format!("{name}.{key}: {v}"));
                }
            } else if name != "type" {
                args.push(format!("{name}: {value}"));
            }
        }
        list.push(format!("{kind} {{ {} }}", args.join("; ")));
    }
    format!("[{}]", list.join(", "))
}
