use super::*;
fn sheet(more: Value) -> Value {
    let mut out = record![
        ("kind", "bottom-sheet"),
        (
            "frame",
            record![("x", 0), ("y", 0), ("width", 402), ("height", 874)]
        ),
        ("statusBar", 62),
        ("page", page_colors())
    ]
    .extend(&more);
    out.set(
        "points",
        record![("scrim", [201, 100])].extend(&more["points"]),
    );
    out
}
fn action(args: &Value) -> Value {
    let args = args.items();
    let mut out = record![("kind", "dialog-action")];
    if let Some(variant) = args.get(1) {
        out.set("variant", variant);
    }
    if let Some(state) = args.get(2) {
        out.set("state", [state]);
    }
    out.set("slots", record![("label", [&args[0]])]);
    out
}
fn alert(height: f64, actions: Value, more: Value) -> Value {
    let slots = record![
        ("title", ["Title"]),
        ("text", ["Message"]),
        (
            "actions",
            Value::List(actions.items().iter().map(action).collect())
        )
    ];
    record![
        ("kind", "alert-dialog"),
        (
            "frame",
            record![
                ("x", 41),
                ("y", 451. - height / 2.),
                ("width", 320),
                ("height", height)
            ]
        ),
        ("margin", 40),
        ("page", page_colors()),
        ("slots", slots)
    ]
    .extend(&more)
}
pub(crate) fn cases() -> Value {
    let white = record![("light", "#ffffff"), ("dark", "#ffffff")];
    let corner = record![(
        "slots",
        record![(
            "content",
            items![record![
                ("at", [40, 60]),
                (
                    "block",
                    record![("color", "#000000"), ("width", 20), ("height", 20)]
                )
            ]]
        )]
    )];
    let middle = record![
        ("page", white.clone()),
        (
            "slots",
            record![(
                "content",
                items![record![(
                    "block",
                    record![("color", "#000000"), ("width", 120), ("height", 80)]
                )]]
            )]
        )
    ];
    let rim = record![
        ("rim.0", [201., 865.83]),
        ("rim.1", [201., 865.5]),
        ("rim.2", [201., 865.17])
    ];
    let pair = items![["Cancel", "default"], ["OK"]];
    let mut sheets = Value::object();
    sheets.set(
        "sheet-large",
        sheet(
            corner
                .clone()
                .extend(&record![("numbers", record![("full", 1)])])
                .extend(&record![("points", record![("sheet", [201, 300])])]),
        ),
    );
    sheets.set(
        "sheet-large-grabber",
        sheet(
            corner
                .clone()
                .extend(&record![("numbers", record![("full", 1), ("grabber", 1)])])
                .extend(&record![("marks", record![("grabber", [170, 64, 62, 12])])]),
        ),
    );
    sheets.set(
        "sheet-medium",
        sheet(
            corner
                .clone()
                .extend(&record![(
                    "numbers",
                    record![("full", 1), ("fraction", 0.56)]
                )])
                .extend(&record![(
                    "points",
                    record![("sheet", [201, 640])].extend(&rim.clone())
                )]),
        ),
    );
    sheets.set(
        "sheet-height",
        sheet(
            corner
                .clone()
                .extend(&record![("numbers", record![("full", 1), ("height", 300)])]),
        ),
    );
    sheets.set(
        "sheet-both",
        sheet(corner.clone().extend(&record![(
            "numbers",
            record![("full", 1), ("fraction", 0.56)]
        )])),
    );
    sheets.set(
        "sheet-swiftui-both",
        sheet(middle.clone().extend(&record![(
            "numbers",
            record![("fraction", 0.56), ("grabber", 1)]
        )])),
    );
    sheets.set(
        "sheet-height-low",
        sheet(
            corner
                .clone()
                .extend(&record![("numbers", record![("full", 1), ("height", 120)])]),
        ),
    );
    sheets.set(
        "sheet-height-half",
        sheet(
            corner
                .clone()
                .extend(&record![("numbers", record![("full", 1), ("height", 500)])]),
        ),
    );
    sheets.set(
        "sheet-height-tall",
        sheet(
            corner
                .clone()
                .extend(&record![("numbers", record![("full", 1), ("height", 620)])]),
        ),
    );
    sheets.set(
        "sheet-fraction",
        sheet(corner.clone().extend(&record![(
            "numbers",
            record![("full", 1), ("fraction", 0.25)]
        )])),
    );
    sheets.set(
        "sheet-grabber",
        sheet(
            corner
                .clone()
                .extend(&record![(
                    "numbers",
                    record![("full", 1), ("fraction", 0.56), ("grabber", 1)]
                )])
                .extend(&record![(
                    "marks",
                    record![("grabber", [170, 417, 62, 11])]
                )]),
        ),
    );
    sheets.set(
        "sheet-filled",
        sheet(
            record![(
                "numbers",
                record![("full", 1), ("fraction", 0.56), ("grabber", 1)]
            )]
            .extend(&record![
                (
                    "slots",
                    record![("background", items![record![("cover", "#3366ff")]])]
                        .extend(&corner["slots"].clone())
                ),
                ("marks", record![("grabber", [170, 417, 62, 11])])
            ]),
        ),
    );
    sheets.set(
        "sheet-corner",
        sheet(
            record![(
                "numbers",
                record![("full", 1), ("fraction", 0.56), ("corner", 10)]
            )]
            .extend(&record![(
                "slots",
                record![("background", items![record![("cover", "#3366ff")]])]
                    .extend(&corner["slots"].clone())
            )]),
        ),
    );
    sheets.set(
        "sheet-undimmed",
        sheet(
            corner
                .clone()
                .extend(&record![(
                    "numbers",
                    record![("full", 1), ("fraction", 0.56), ("undimmed", 1)]
                )])
                .extend(&record![(
                    "points",
                    record![("sheet", [201, 640])].extend(&rim.clone())
                )]),
        ),
    );
    sheets.set(
        "sheet-swiftui",
        sheet(
            middle
                .clone()
                .extend(&record![("points", record![("sheet", [201, 300])])]),
        ),
    );
    sheets.set(
        "sheet-swiftui-medium",
        sheet(
            middle
                .clone()
                .extend(&record![("numbers", record![("fraction", 0.56)])])
                .extend(&record![(
                    "points",
                    record![("sheet", [201, 800])].extend(&rim.clone())
                )]),
        ),
    );
    sheets.set(
        "sheet-swiftui-fraction",
        sheet(
            middle
                .clone()
                .extend(&record![("numbers", record![("fraction", 0.25)])]),
        ),
    );
    sheets.set(
        "sheet-swiftui-height",
        sheet(
            middle
                .clone()
                .extend(&record![("numbers", record![("height", 300)])]),
        ),
    );
    let mut alerts = Value::object();
    alerts.set(
        "alert",
        alert(
            152.,
            pair.clone(),
            record![
                (
                    "points",
                    record![
                        ("surface", [160, 10]),
                        ("button", [30, 112]),
                        ("rim.0", [160., 0.17]),
                        ("rim.1", [160., 0.5]),
                        ("rim.2", [160., 0.83])
                    ]
                ),
                (
                    "words",
                    record![
                        ("title", [28, 20, 60, 22]),
                        ("message", [28, 48, 80, 22]),
                        ("cancel", [56, 100, 60, 24])
                    ]
                )
            ],
        ),
    );
    alerts.set(
        "alert-destructive",
        alert(
            152.,
            items![["Cancel", "default"], ["Delete", "destructive"]],
            record![("words", record![("delete", [205, 100, 60, 24])])],
        ),
    );
    alerts.set(
        "alert-preferred",
        alert(
            152.,
            items![["Cancel", "default"], ["OK", "preferred"]],
            record![
                ("points", record![("preferred", [180, 112])]),
                ("words", record![("ok", [216, 100, 40, 24])])
            ],
        ),
    );
    alerts.set(
        "alert-many",
        alert(
            264.,
            items![["One"], ["Two"], ["Delete", "destructive"]],
            record![(
                "marks",
                record![("button", [6, 84, 20, 56]), ("tall", [200, 30, 10, 112])]
            )],
        ),
    );
    alerts.set(
        "alert-disabled",
        alert(
            152.,
            items![
                ["Cancel", "default", "disabled"],
                ["Delete", "destructive", "disabled"]
            ],
            record![(
                "words",
                record![
                    ("cancel", [56, 100, 60, 24]),
                    ("delete", [205, 100, 60, 24])
                ]
            )],
        ),
    );
    alerts.set(
        "alert-preferred-disabled",
        alert(
            152.,
            items![
                ["Cancel", "default", "disabled"],
                ["OK", "preferred", "disabled"]
            ],
            record![
                ("points", record![("preferred", [180, 112])]),
                ("words", record![("ok", [216, 100, 40, 24])])
            ],
        ),
    );
    alerts.set(
        "alert-title",
        alert(
            126.,
            items![["OK"]],
            record![(
                "slots",
                record![
                    ("title", ["Title"]),
                    ("actions", items![action(&["OK"].into())])
                ]
            )],
        ),
    );
    alerts.set("alert-order", alert(152., pair.clone(), record![]));
    alerts.set(
        "alert-many-order",
        alert(
            264.,
            items![["One"], ["Two"], ["Cancel", "default"]],
            record![],
        ),
    );
    alerts.set(
        "action-sheet-order",
        alert(
            264.,
            items![["One"], ["Two"], ["Cancel", "default"]],
            record![("kind", "action-sheet")],
        ),
    );
    alerts.set(
        "action-sheet",
        alert(
            264.,
            items![["One"], ["Delete", "destructive"], ["Cancel", "default"]],
            record![("kind", "action-sheet")],
        ),
    );
    alerts.set(
        "confirmation-dialog",
        alert(
            208.,
            items![["One"], ["Delete", "destructive"]],
            record![
                ("kind", "action-sheet"),
                (
                    "frame",
                    record![("x", 81), ("y", 215), ("width", 240), ("height", 208)]
                ),
                ("margin", 0),
                ("page", white.clone()),
                ("numbers", record![("anchored", 1)]),
                (
                    "points",
                    record![
                        ("surface", [120, 85]),
                        ("button", [60, 95]),
                        ("rim.0", [120., 0.17]),
                        ("rim.1", [120., 0.5]),
                        ("rim.2", [120., 0.83])
                    ]
                ),
                (
                    "words",
                    record![
                        ("title", [28, 22, 60, 22]),
                        ("message", [28, 48, 80, 22]),
                        ("one", [90, 98, 60, 28]),
                        ("delete", [85, 154, 70, 28])
                    ]
                )
            ],
        ),
    );
    alerts.set(
        "confirmation-dialog-cancel",
        alert(
            208.,
            items![["One"], ["Delete", "destructive"]],
            record![
                ("kind", "action-sheet"),
                (
                    "frame",
                    record![("x", 81), ("y", 215), ("width", 240), ("height", 208)]
                ),
                ("margin", 0),
                ("page", white.clone()),
                ("numbers", record![("anchored", 1)]),
                (
                    "words",
                    record![
                        ("title", [28, 22, 60, 22]),
                        ("message", [28, 48, 80, 22]),
                        ("one", [90, 98, 60, 28]),
                        ("delete", [85, 154, 70, 28])
                    ]
                )
            ],
        ),
    );
    let mut sheet_places = Value::object();
    sheet_places = sheet_places.extend(&sheets.clone());
    sheet_places = sheet_places.extend(&alerts.clone());
    sheet_places
}
