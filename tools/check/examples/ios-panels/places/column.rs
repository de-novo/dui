use super::*;
fn page(title: &str) -> Value {
    record![
        ("kind", "navigation-bar"),
        ("slots", record![("title", [title])])
    ]
}
fn split(numbers: Value, more: Value) -> Value {
    let mut base = record![
        ("kind", "split-view"),
        (
            "frame",
            record![("x", 0), ("y", 32), ("width", 1032), ("height", 1344)]
        ),
        ("page", page_colors())
    ];
    if !numbers.fields().is_empty() {
        base.set("numbers", numbers);
    }
    let slots =
        record![("pane", [page("First")]), ("content", [page("Page")])].extend(&more["slots"]);
    base.set("slots", slots);
    for (k, v) in more.fields() {
        if k != "slots" {
            base.set(k, v);
        }
    }
    base
}
fn three(numbers: Value) -> Value {
    split(
        numbers,
        record![("slots", record![("supplementary", [page("Middle")])])],
    )
}
fn tab(title: &str) -> Value {
    record![
        ("kind", "tab-bar-item"),
        ("slots", record![("label", [title])])
    ]
}
fn tabs(items: Value, more: Value) -> Value {
    let mut first = tab("One");
    first.set("state", ["selected"]);
    record![
        ("kind", "tab-bar"),
        (
            "frame",
            record![("x", 0), ("y", 32), ("width", 1032), ("height", 60)]
        ),
        ("page", page_colors()),
        ("numbers", record![("top-tabs", 1), ("sidebar-button", 1)]),
        (
            "slots",
            record![("content", concat(&[items![first], items]))]
        )
    ]
    .extend(&more)
}
pub(crate) fn cases() -> Value {
    let hidden = record![("hiddenSidebar", 1)];
    let picture = items![record![("box", [20, 20])]];
    let mut column_places = Value::object();
    column_places.set(
        "columns",
        split(
            record![],
            record![
                (
                    "points",
                    record![
                        ("panel", [170, 700]),
                        ("rim.0", [10.25, 700.]),
                        ("rim.1", [10.75, 700.])
                    ]
                ),
                ("marks", record![("toggle", [280, 8, 38, 30])])
            ],
        ),
    );
    column_places.set(
        "columns-hidden",
        split(
            hidden.clone(),
            record![
                ("points", record![("disc", [16, 22])]),
                ("marks", record![("toggle", [16, 8, 32, 28])])
            ],
        ),
    );
    column_places.set(
        "columns-over",
        split(
            record![("over", 1)],
            record![
                (
                    "points",
                    record![("panel", [170, 700]), ("page", [700, 700])]
                ),
                ("marks", record![("title", [494, 10, 42, 24])])
            ],
        ),
    );
    column_places.set(
        "columns-end",
        split(
            record![("end-sidebar", 1)],
            record![("marks", record![("toggle", [714, 8, 38, 30])])],
        ),
    );
    column_places.set(
        "columns-plain",
        split(
            record![("plain-sidebar", 1)],
            record![
                ("points", record![("line", [320.25, 700.])]),
                ("marks", record![("toggle", [272, 8, 32, 28])])
            ],
        ),
    );
    column_places.set(
        "columns-no-button",
        split(record![("no-button", 1)], record![]),
    );
    column_places.set(
        "columns-hidden-no-button",
        split(hidden.clone().extend(&record![("no-button", 1)]), record![]),
    );
    column_places.set("columns-three", three(record![]));
    column_places.set("columns-three-one", three(hidden.clone()));
    column_places.set(
        "columns-three-button",
        three(hidden.clone().extend(&record![("expand-button", 1)])),
    );
    column_places.set(
        "tabs-top",
        tabs(
            items![tab("Two"), tab("Three")],
            record![(
                "points",
                record![
                    ("fill", [430, 4]),
                    ("rim.0", [500., 0.25]),
                    ("rim.1", [500., 0.75])
                ]
            )],
        ),
    );
    column_places.set(
        "tabs-top-sidebar",
        tabs(
            items![tab("Three")],
            record![("marks", record![("toggle", [430, 10, 32, 24])])],
        ),
    );
    column_places.set(
        "tabs-top-pinned",
        tabs(
            items![
                tab("Three"),
                record![
                    ("kind", "tab-bar-item"),
                    ("variant", "pinned"),
                    ("slots", record![("icon", picture.clone())])
                ]
            ],
            record![],
        ),
    );
    column_places
}
