use super::*;
fn item(label: &str, more: Value) -> Value {
    record![
        ("kind", "menu-item"),
        ("slots", record![("label", [label])].extend(&more["slots"])),
        ("states", &more["states"]),
        ("variant", &more["variant"]),
        ("numbers", &more["numbers"])
    ]
}
fn header(label: &str, variant: &str) -> Value {
    item(label, record![("variant", variant)])
}
fn in_columns(names: Value, rows: Value) -> Value {
    let mut columns = Value::object();
    for name in names.items() {
        columns.set(
            if name.text() == Some("states") {
                "state-column"
            } else {
                "icon-column"
            },
            1,
        );
    }
    Value::List(
        rows.items()
            .iter()
            .map(|row| {
                row.clone().extend(&record![(
                    "numbers",
                    record![].extend(&row["numbers"]).extend(&columns)
                )])
            })
            .collect(),
    )
}
fn block(width: i32, height: i32) -> Value {
    record![("icon", [record![("block", [width, height])]])]
}
fn side(numbers: Value, items: Value) -> Value {
    let content = Value::List(
        items
            .items()
            .iter()
            .map(|v| record![("kind", "menu-swatch")].extend(v))
            .collect(),
    );
    record![
        ("kind", "menu-palette"),
        ("numbers", numbers),
        ("slots", record![("content", content)])
    ]
}
fn medium_items() -> Value {
    Value::List(
        ["Copy", "Share", "Mark"]
            .map(|name| record![("slots", block(20, 16).extend(&record![("label", [name])]))])
            .into(),
    )
}
fn swatches() -> Value {
    Value::List(
        (0..5)
            .map(|i| {
                let mut v = record![("slots", block(16, 16))];
                if i == 1 {
                    v.set("states", ["checked"]);
                }
                v
            })
            .collect(),
    )
}
fn menu(height: f64, content: Value, more: Value) -> Value {
    let mid = height / 2.;
    record![
        ("kind", "menu"),
        (
            "frame",
            record![("x", 40), ("y", 140), ("width", 250), ("height", height)]
        ),
        ("margin", 30),
        ("window", [-29., mid]),
        ("page", page_colors()),
        ("slots", record![("content", content)]),
        (
            "points",
            record![
                ("surface", [200, 14]),
                ("rim.0", [0.17, mid]),
                ("rim.1", [0.5, mid]),
                ("rim.2", [0.83, mid])
            ]
        )
    ]
    .extend(&more)
}
fn row(top: f64, x: f64, width: f64) -> [f64; 4] {
    [x, top + 10., width, 24.]
}
pub(crate) fn cases() -> Value {
    let line = record![("kind", "menu-separator")];
    let icon = block(20, 16);
    let mut menu_places = Value::object();
    menu_places.set(
        "menu-plain",
        menu(
            146.,
            Value::List(
                ["One", "Two", "Three"]
                    .map(|label| item(label, record![]))
                    .into(),
            ),
            record![("words", record![("label", row(10., 24., 60.))])],
        ),
    );
    menu_places.set(
        "menu-titled",
        menu(
            144.3333,
            items![
                header("Title", "title"),
                item("One", record![]),
                item("Two", record![])
            ],
            record![("words", record![("title", [24, 14, 60, 26])])],
        ),
    );
    menu_places.set(
        "menu-items",
        menu(
            332.,
            in_columns(
                Value::from(["states", "icons"]),
                items![
                    item("Image", record![("slots", icon.clone())]),
                    item(
                        "Subtitle",
                        record![("slots", record![("subtitle", ["Second line"])])]
                    ),
                    item("Checked", record![("states", ["checked"])]),
                    item("Mixed", record![("states", ["mixed"])]),
                    item(
                        "Delete",
                        record![("slots", icon.clone()), ("variant", "destructive")]
                    ),
                    item("Off", record![("states", ["disabled"])]),
                    item("More", record![("numbers", record![("submenu", 1)])])
                ],
            ),
            record![
                (
                    "marks",
                    record![
                        ("check", row(112., 18., 24.)),
                        ("mixed", row(154., 18., 24.)),
                        ("arrow", row(280., 210., 24.)),
                        ("icon", row(10., 40., 30.))
                    ]
                ),
                (
                    "words",
                    record![
                        ("label", row(10., 74., 90.)),
                        ("subtitle", [74, 84, 100, 18]),
                        ("destructive", row(196., 74., 90.)),
                        ("disabled", row(238., 74., 90.))
                    ]
                )
            ],
        ),
    );
    menu_places.set(
        "menu-sections",
        menu(
            195.3333,
            items![
                header("Section", "section-header"),
                item("One", record![]),
                item("Two", record![]),
                line.clone(),
                item("Three", record![])
            ],
            record![
                ("words", record![("header", [24, 11, 100, 18])]),
                ("marks", record![("line", [10, 126, 230, 14])])
            ],
        ),
    );
    menu_places.set(
        "menu-icons",
        menu(
            206.,
            in_columns(
                Value::from(["icons"]),
                items![
                    item("Image", record![("slots", icon.clone())]),
                    item("Tall", record![("slots", block(16, 24))]),
                    item("Plain", record![]),
                    item(
                        "More",
                        record![
                            (
                                "slots",
                                icon.clone().extend(&record![("subtitle", ["Second line"])])
                            ),
                            ("numbers", record![("submenu", 1)])
                        ]
                    )
                ],
            ),
            record![],
        ),
    );
    menu_places.set(
        "menu-checks",
        menu(
            188.,
            in_columns(
                Value::from(["states"]),
                items![
                    item("Checked", record![("states", ["checked"])]),
                    item("Off", record![("states", ["checked", "disabled"])]),
                    item("Plain", record![]),
                    item("Delete", record![("variant", "destructive")])
                ],
            ),
            record![],
        ),
    );
    menu_places.set(
        "menu-headers",
        menu(
            222.,
            concat(&[
                items![item(
                    "Title",
                    record![("variant", "title"), ("numbers", record![("line", 1)])]
                )],
                items![header("First", "section-header")],
                items![item("One", record![])],
                items![line.clone()],
                items![header("Second", "section-header")],
                in_columns(
                    Value::from(["icons"]),
                    items![item("Two", record![("slots", icon.clone())])],
                ),
            ]),
            record![("marks", record![("line", [10, 34, 230, 10])])],
        ),
    );
    menu_places.set(
        "menu-long",
        menu(
            180.,
            items![
                item(
                    "A title that is much longer than the menu is wide",
                    record![(
                        "slots",
                        record![(
                            "subtitle",
                            ["And a second line that is longer than the menu, too"]
                        )]
                    )]
                ),
                item("One", record![])
            ],
            record![],
        ),
    );
    menu_places.set(
        "menu-small",
        menu(
            114.6667,
            items![
                side(
                    record![("small", 1)],
                    Value::List(vec![record![("slots", block(20, 16))]; 4])
                ),
                line.clone(),
                item("One", record![])
            ],
            record![],
        ),
    );
    menu_places.set(
        "menu-medium",
        menu(
            140.,
            items![
                side(record![("medium", 1)], medium_items()),
                line.clone(),
                item("One", record![])
            ],
            record![("words", record![("name", [30, 44, 34, 16])])],
        ),
    );
    menu_places.set(
        "menu-palette",
        menu(
            116.,
            items![side(record![], swatches()), item("One", record![])],
            record![("marks", record![("swatch", [49, 5, 23, 44])])],
        ),
    );
    menu_places.set(
        "edit-menu",
        record![
            ("kind", "text-selection-toolbar"),
            (
                "frame",
                record![
                    ("x", 103.6667),
                    ("y", 415),
                    ("width", 202.6667),
                    ("height", 44)
                ]
            ),
            ("margin", 30),
            ("window", [100, -29]),
            ("page", page_colors()),
            ("slots", record![("content", ["Cut", "Copy", "Paste"])]),
            (
                "points",
                record![
                    ("surface", [100, 6]),
                    ("rim.0", [100., 0.17]),
                    ("rim.1", [100., 0.5]),
                    ("rim.2", [100., 0.83])
                ]
            ),
            ("marks", record![("line", [57, 8, 8, 28])]),
            ("words", record![("label", [16, 12, 34, 22])])
        ],
    );
    menu_places
}
