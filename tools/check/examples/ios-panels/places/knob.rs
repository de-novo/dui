use super::*;
fn place(column: usize, row: i32, width: i32, height: i32) -> Value {
    record![
        ("screen", "knobs"),
        (
            "frame",
            record![
                ("x", [20, 210][column]),
                ("y", 100 + 60 * row),
                ("width", width),
                ("height", height)
            ]
        ),
        ("margin", 8),
        ("window", [-7, -7])
    ]
}
fn slider(column: usize, states: Value) -> Value {
    record![("kind", "slider")]
        .extend(&place(column, 0, 160, 34))
        .extend(&record![
            ("states", states),
            (
                "numbers",
                record![("minimum", 0), ("maximum", 1), ("value", 0.3)]
            ),
            ("points", record![("thumb", [55, 17])])
        ])
}
fn toggle(column: usize, row: i32, states: Value) -> Value {
    let x = if states.items().iter().any(|s| s.text() == Some("checked")) {
        42
    } else {
        21
    };
    record![("kind", "switch")]
        .extend(&place(column, row, 63, 28))
        .extend(&record![
            ("states", states),
            ("points", record![("knob", [x, 14])])
        ])
}
fn segments(column: usize, row: i32, more: Value) -> Value {
    record![("kind", "segmented-control")]
        .extend(&place(column, row, 165, 32))
        .extend(&record![("points", record![("selected", [12, 5])])])
        .extend(&more)
}
fn part_off(off: usize) -> Value {
    let content = ["One", "Two", "Three"]
        .into_iter()
        .enumerate()
        .map(|(i, name)| {
            let mut item = record![
                ("kind", "segment"),
                ("slots", record![("label", [name])]),
                (
                    "numbers",
                    if i == off {
                        record![("off", 1)]
                    } else {
                        record![]
                    }
                )
            ];
            if i == 0 {
                item.set("state", ["selected"]);
            }
            item
        })
        .collect();
    record![("slots", record![("content", Value::List(content))])]
}
fn button(column: usize, variant: &str) -> Value {
    record![("kind", "button"), ("variant", variant), ("size", "medium")]
        .extend(&place(column, 6, 75, 34))
        .extend(&record![("slots", record![("label", ["Button"])])])
}
pub(crate) fn cases() -> Value {
    let names = Value::from(["One", "Two", "Three"]);
    let mut knobs = Value::object();
    knobs.set(
        "knob-slider",
        slider(0, items![]).extend(&record![("stands", "slider")]),
    );
    knobs.set(
        "knob-slider-disabled",
        slider(1, Value::from(["disabled"])).extend(&record![("stands", "slider-disabled")]),
    );
    knobs.set(
        "knob-switch-checked",
        toggle(0, 1, Value::from(["checked"])).extend(&record![("stands", "switch-checked")]),
    );
    knobs.set(
        "knob-switch",
        toggle(1, 1, items![]).extend(&record![("stands", "switch")]),
    );
    knobs.set(
        "knob-switch-checked-disabled",
        toggle(0, 2, Value::from(["checked", "disabled"]))
            .extend(&record![("stands", "switch-checked-disabled")]),
    );
    knobs.set(
        "knob-switch-disabled",
        toggle(1, 2, Value::from(["disabled"])).extend(&record![("stands", "switch-disabled")]),
    );
    knobs.set(
        "knob-segments",
        segments(
            0,
            3,
            record![
                ("texts", record![("segments", names.clone())]),
                ("numbers", record![("index", 0)])
            ],
        )
        .extend(&record![("stands", "segmented-control")]),
    );
    knobs.set(
        "knob-segments-disabled",
        segments(
            1,
            3,
            record![
                ("texts", record![("segments", names.clone())]),
                ("numbers", record![("index", 0)]),
                ("states", ["disabled"])
            ],
        )
        .extend(&record![("stands", "segmented-control-disabled")]),
    );
    knobs.set(
        "knob-segments-selected-off",
        segments(0, 4, part_off(0))
            .extend(&record![("stands", "segmented-control.selected-disabled")]),
    );
    knobs.set(
        "knob-segments-part-off",
        segments(1, 4, part_off(1)).extend(&record![("stands", "segmented-control.part-disabled")]),
    );
    knobs.set("knob-button-glass", button(0, "glass"));
    knobs.set("knob-button-prominent-glass", button(1, "prominent-glass"));
    knobs
}
