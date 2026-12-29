use super::*;
fn halves(height: i32, width: f64) -> Value {
    Value::List(
        ["#ff0000", "#3366ff"]
            .map(|color| {
                let mut block = record![("color", color), ("width", width)];
                if height != 0 {
                    block.set("height", height);
                }
                record![("block", block)]
            })
            .into(),
    )
}
fn home(slots: Value) -> Value {
    record![
        ("kind", "back-button"),
        ("slots", record![("label", ["Home"])].extend(&slots))
    ]
}
fn bar(slots: Value, more: Value) -> Value {
    let base = record![
        ("title", ["Title"]),
        (
            "leading",
            [record![("kind", "toolbar-button"), ("label", "Edit")]]
        )
    ];
    record![
        ("kind", "navigation-bar"),
        (
            "frame",
            record![("x", 0), ("y", 62), ("width", 402), ("height", 60)]
        ),
        ("page", page_colors()),
        ("slots", base.extend(&slots))
    ]
    .extend(&more)
}
fn tabs(numbers: Value) -> Value {
    let mut content = Vec::new();
    for label in ["One", "Two", "Three"] {
        let mut tab = record![
            ("kind", "tab-bar-item"),
            (
                "slots",
                record![("icon", [record![("box", [20, 20])]]), ("label", [label])]
            )
        ];
        if label == "One" {
            tab.set("state", ["selected"]);
        }
        content.push(tab);
    }
    record![
        ("kind", "tab-bar"),
        (
            "frame",
            record![("x", 0), ("y", 791), ("width", 402), ("height", 72)]
        ),
        ("page", page_colors()),
        ("numbers", numbers),
        ("slots", record![("content", Value::List(content))])
    ]
}
pub(crate) fn cases() -> Value {
    let arrow = halves(20, 6.);
    let mut bar_places = Value::object();
    bar_places.set(
        "tab-bar",
        tabs(Value::Missing).extend(&record![
            (
                "points",
                record![
                    ("selected", [75, 31]),
                    ("chosen", [115, 24]),
                    ("item", [200, 24])
                ]
            ),
            ("marks", record![("selected.end", [140, 36, 56, 2])])
        ]),
    );
    bar_places.set("tab-bar-inline", tabs(record![("inline-items", 1)]));
    bar_places.set("tab-bar-compact", tabs(record![("compact-items", 1)]));
    bar_places.set(
        "navigation-bar-opaque",
        bar(
            record![],
            record![
                ("numbers", record![("opaque", 1), ("line", 1)]),
                ("points", record![("line", [201., 54.17])])
            ],
        ),
    );
    bar_places.set(
        "navigation-bar-opaque-page",
        bar(
            record![],
            record![
                ("numbers", record![("opaque", 1), ("line", 1)]),
                ("page", record![("light", "#3366ff"), ("dark", "#3366ff")]),
                ("points", record![("line", [201., 54.17])])
            ],
        ),
    );
    bar_places.set(
        "navigation-bar-color",
        bar(
            record![("background", items![record![("cover", "#3366ff")]])],
            record![("points", record![("glass", [28, 36])])],
        ),
    );
    bar_places.set(
        "navigation-bar-image",
        bar(record![("background", halves(0, 201.))], record![]),
    );
    bar_places.set(
        "navigation-bar-line",
        bar(
            record![("line", items![record![("cover", "#ff0000")]])],
            record![("points", record![("glass", [28, 36])])],
        ),
    );
    bar_places.set(
        "navigation-bar-shadow",
        bar(record![("shadow", halves(6, 201.))], record![]),
    );
    bar_places.set(
        "navigation-bar-back",
        bar(
            record![(
                "leading",
                items![record![
                    ("kind", "back-button"),
                    ("slots", record![("icon", arrow.clone())])
                ]]
            )],
            record![],
        ),
    );
    bar_places.set(
        "navigation-bar-back-named",
        bar(
            record![("leading", items![home(record![])])],
            record![("marks", record![("arrow", [24, 6, 24, 32])])],
        ),
    );
    bar_places.set(
        "navigation-bar-back-named-image",
        bar(
            record![("leading", items![home(record![("icon", arrow.clone())])])],
            record![("marks", record![("picture", [24, 8, 20, 28])])],
        ),
    );
    bar_places.set(
        "navigation-bar-back-ground",
        bar(
            record![(
                "leading",
                items![home(record![("background", halves(30, 37.5))])]
            )],
            record![],
        ),
    );
    bar_places.set(
        "navigation-bar-button-ground",
        bar(
            record![(
                "leading",
                items![record![
                    ("kind", "toolbar-button"),
                    (
                        "slots",
                        record![("label", ["Edit"]), ("background", halves(30, 20.))]
                    )
                ]]
            )],
            record![],
        ),
    );
    bar_places
}
