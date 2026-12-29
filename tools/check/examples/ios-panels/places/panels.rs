use super::*;
fn formats(height: f64) -> Value {
    record![
        ("x", 8),
        ("y", 866. - height),
        ("width", 386),
        ("height", height)
    ]
}
fn around(x: f64, y: f64, w: f64, h: f64) -> [f64; 4] {
    [x - w / 2., y - h / 2., w, h]
}
fn circle(name: &str, [x, y]: [f64; 2], radius: f64) -> Value {
    let mut out = Value::object();
    for i in 0..24 {
        let angle = f64::from(i) * std::f64::consts::TAU / 24.;
        out.set(
            format!("{name}.{i}"),
            [x + radius * angle.sin(), y - radius * angle.cos()],
        );
    }
    out
}
fn rim(y: f64, x: f64, name: &str) -> Value {
    let mut out = Value::object();
    for i in 0..3 {
        out.set(format!("{name}.{i}"), [x + (f64::from(i) + 0.5) / 3., y]);
    }
    out
}
fn format_rows(rows: Value) -> Value {
    Value::List(
        rows.items()
            .iter()
            .map(|row| {
                let content = Value::List(
                    row.items()
                        .iter()
                        .map(|pair| {
                            record![
                                ("kind", "text-format-item"),
                                ("variant", &pair.items()[0]),
                                ("size", &pair.items()[1])
                            ]
                        })
                        .collect(),
                );
                record![
                    ("kind", "text-format-row"),
                    ("slots", record![("content", content)])
                ]
            })
            .collect(),
    )
}
fn cells() -> Value {
    let mut out = Value::object();
    for row in 0..10 {
        for col in 0..12 {
            out.set(
                format!("cell.{row}.{col}"),
                [
                    16. + 31. * (f64::from(col) + 0.5),
                    102. + 30.83 * (f64::from(row) + 0.5),
                ],
            );
        }
    }
    out
}
fn offered() -> Value {
    let mut out = Value::object();
    for i in 0..5 {
        out.set(format!("offered.{i}"), [128 + 48 * i, 544]);
    }
    out
}
fn files(middle: f64, end: f64, s: f64) -> Value {
    let rect =
        |x: f64, y: f64, w: f64, h: f64| [201. + (x - 201.) * s - 1., y, w * s + 2., h * s + 2.];
    let tab = |from: f64| end - from * s;
    let marks = record![
        ("clock", rect(172., middle - 28. * s, 58., 56.)),
        ("recents", rect(102., tab(75.), 27., 26.5)),
        ("shared", rect(185., tab(75.), 36., 26.)),
        ("browse", rect(271., tab(75.), 31., 26.))
    ];
    let words = record![
        ("none", rect(138., middle + 42. * s, 126., 22.)),
        ("told", rect(40., middle + 70. * s, 322., 20.)),
        ("tab.0", rect(96., tab(44.5), 42., 11.)),
        ("tab.1", rect(184., tab(44.5), 38., 11.)),
        ("tab.2", rect(266., tab(44.5), 40., 11.))
    ];
    let points = record![
        ("chosen", [201. - 126. * s, tab(52.)]),
        ("tabs", [201. - 23. * s, tab(52.)]),
        ("tint", [201. - 93. * s, tab(55.)]),
        ("ink", [201. - 2. * s, tab(55.)])
    ];
    record![("marks", marks), ("words", words), ("points", points)]
}
fn launch(middle: f64, sheet: f64, title: f64, even: bool, more: Value) -> Value {
    let shown = files(middle, 804., 386. / 402.);
    let mut out = record![
        ("kind", "document-launch-screen"),
        (
            "frame",
            record![("x", 0), ("y", 62), ("width", 402), ("height", 812)]
        ),
        ("window", [3, 3])
    ];
    for (k, v) in more.fields() {
        if !matches!(k.as_str(), "points" | "words") {
            out.set(k, v);
        }
    }
    let points = record![
        ("sheet", [201., sheet + 60.]),
        ("page", [201, 40]),
        ("beside", [25, 240]),
        ("window", [3, 3]),
        ("button", [201., sheet + 37.]),
        ("tool", [299., sheet + 37.])
    ];
    out.set(
        "points",
        shown["points"]
            .clone()
            .extend(&points)
            .extend(&more["points"]),
    );
    let mut marks = record![
        ("clock", &shown["marks"]["clock"]),
        ("more", [290., sheet + 29., 28., 16.])
    ];
    if even {
        marks.set("magnifier", [342., sheet + 20., 29., 30.]);
    }
    out.set("marks", marks);
    out.set(
        "words",
        shown["words"]
            .clone()
            .extend(&record![("title", [100., title, 200., 62.])])
            .extend(&more["words"]),
    );
    out
}
pub(crate) fn cases() -> Value {
    let rows = [87.2, 143.8, 200.5];
    let picker = files(393.33, 802., 1.);
    let browsed = files(416.33, 812., 1.);
    let format = record![
        ("kind", "text-format-panel"),
        ("frame", formats(270.)),
        ("window", [1, 1])
    ];
    let sheet = record![("x", 0), ("y", 72), ("width", 402), ("height", 802)];
    let colors = record![
        ("kind", "color-picker"),
        ("frame", sheet.clone()),
        ("window", [200, -4]),
        ("words", record![("title", [170, 16, 70, 24])])
    ];
    let close = record![
        (
            "points",
            record![("close", [348, 38])].extend(&rim(38., 342., "rim"))
        ),
        ("marks", record![("cross", [350, 28, 24, 22])])
    ];
    let share = record![
        ("kind", "share-sheet"),
        (
            "frame",
            record![("x", 9), ("y", 498), ("width", 384), ("height", 367)]
        ),
        ("window", [200, -4])
    ];
    let recents = Value::from([
        "No Recents",
        "Recently opened documents will appear here.",
        "Recents",
        "Shared",
        "Browse",
    ]);
    let screen = record![("x", 0), ("y", 62), ("width", 402), ("height", 812)];
    let browser = record![
        ("kind", "file-picker"),
        ("variant", "browser"),
        ("slots", record![("title", ["Panels Recents"])]),
        ("frame", screen.clone()),
        ("window", [200, 300]),
        (
            "texts",
            record![("fixed", concat(&[items!["Search"], recents.clone()]))]
        ),
        (
            "points",
            browsed["points"]
                .clone()
                .extend(&record![("page", [200, 300]), ("field", [200, 129])])
        ),
        (
            "marks",
            browsed["marks"].clone().extend(&record![
                ("plus", [297, 10, 24, 24]),
                ("more", [350, 14, 26, 16]),
                ("magnifier", [28, 116, 22, 24])
            ])
        ),
        (
            "words",
            browsed["words"].clone().extend(&record![
                ("title", [14, 60, 250, 36]),
                ("search", [53, 118, 64, 24])
            ])
        )
    ];
    let actions = Value::from(["Start Writing"]);
    let mut panels = Value::object();
    panels.set(
        "color-picker",
        colors.clone().extend(&record![
            (
                "texts",
                record![(
                    "fixed",
                    ["Colors", "Grid", "Spectrum", "Sliders", "OPACITY", "100%"]
                )]
            ),
            (
                "points",
                record![("sheet", [201, 40]), ("ways", [140, 60]), ("way", [20, 71])]
                    .extend(&cells())
                    .extend(&record![
                        ("cellRing", [357, 117]),
                        ("square", [20., 457.5]),
                        ("field", [316, 467]),
                        ("line", [201., 507.17])
                    ])
                    .extend(&offered())
                    .extend(&record![("add", [358, 537])])
            ),
            (
                "marks",
                record![
                    ("cross", [362, 14, 26, 26]),
                    ("plus", [359.5, 536., 17., 17.]),
                    ("pipette", [14, 12, 32, 32])
                ]
            ),
            (
                "words",
                colors["words"].clone().extend(&record![
                    ("heading", [15, 426, 65, 18]),
                    ("share", [320, 450, 58, 34]),
                    ("grid", [60, 60, 34, 22]),
                    ("spectrum", [165, 60, 72, 22]),
                    ("sliders", [298, 60, 52, 22])
                ])
            )
        ]),
    );
    panels.set(
        "color-picker-chosen",
        colors.clone().extend(&record![
            ("given", record![("accentColor", "#ff401380")]),
            ("texts", record![("fixed", ["50%"])]),
            ("words", record![("share", [320, 450, 58, 34])])
        ]),
    );
    panels.set(
        "color-picker-opaque",
        colors.clone().extend(&record![
            ("given", record![("accentColor", "#008080")]),
            ("numbers", record![("opaque", 1)]),
            ("texts", record![("fixed", ["Colors"])])
        ]),
    );
    panels.set(
        "text-format-panel",
        format.clone().extend(&record![
            ("texts", record![("fixed", ["Format", "Default Font"])]),
            (
                "points",
                record![("sheet", [200, 30])]
                    .extend(&rim(135., 0., "rim"))
                    .extend(&record![("group", [50, 105]), ("close", [349, 18])])
                    .extend(&circle("hue", [346.632, 87.242], 18.))
                    .extend(&circle("pale", [346.632, 87.242], 14.5))
            ),
            (
                "words",
                record![("title", [14, 18, 90, 30]), ("font", [36, 130, 95, 28])]
            ),
            (
                "marks",
                record![
                    ("cross", [338, 24, 22, 22]),
                    ("bold", around(51., rows[0], 24., 26.)),
                    ("italic", around(125., rows[0], 24., 26.)),
                    ("underline", around(199., rows[0], 24., 26.)),
                    ("strike", around(272.5, rows[0], 24., 26.)),
                    ("open", [156, 130, 18, 28]),
                    ("smaller", around(226.5, rows[1], 24., 10.)),
                    ("larger", around(282.5, rows[1], 24., 26.)),
                    ("pen", [335., 130., 24., 21.3]),
                    ("penLine", [335., 151.6, 24., 5.]),
                    ("start", around(43., rows[2], 32., 26.)),
                    ("middle", around(100.7, rows[2], 32., 26.)),
                    ("end", around(158., rows[2], 32., 26.)),
                    ("discs", [216, 190, 6, 22]),
                    ("discLines", [223, 190, 17, 22]),
                    ("dashes", [273, 190, 6, 22]),
                    ("dashLines", [280, 190, 17, 22]),
                    ("numbers", [331, 190, 6, 22]),
                    ("numberLines", [337.5, 190., 17., 22.])
                ]
            )
        ]),
    );
    panels.set(
        "text-format-panel-marked",
        format.clone().extend(&record![
            ("texts", record![("fixed", ["Format", "Default Font"])]),
            (
                "numbers",
                record![("bold", 1), ("underline", 1), ("alignment", 1), ("list", 0)]
            ),
            ("given", record![("accentColor", "#ff0000")]),
            (
                "points",
                record![("chosen", [30, 87]), ("mark", [96.5, 87.])]
            ),
            (
                "words",
                record![("title", [14, 18, 90, 30]), ("font", [36, 130, 95, 28])]
            ),
            (
                "marks",
                record![
                    ("bold", around(51., rows[0], 24., 26.)),
                    ("discLines", [223, 190, 16, 22])
                ]
            )
        ]),
    );
    panels.set(
        "text-format-panel-styles",
        format.clone().extend(&record![
            ("frame", formats(214.)),
            ("texts", record![("fixed", ["Format"])]),
            (
                "slots",
                record![(
                    "content",
                    items![
                        record![
                            ("kind", "text-format-row"),
                            (
                                "slots",
                                record![(
                                    "content",
                                    items![
                                        record![
                                            ("kind", "text-format-style"),
                                            (
                                                "numbers",
                                                record![("font-size", 28), ("font-weight", 600)]
                                            ),
                                            ("label", "Title")
                                        ],
                                        record![
                                            ("kind", "text-format-style"),
                                            ("states", ["selected"]),
                                            ("label", "Body")
                                        ]
                                    ]
                                )]
                            )
                        ],
                        record![
                            ("kind", "text-format-row"),
                            (
                                "slots",
                                record![(
                                    "content",
                                    items![
                                        record![
                                            ("kind", "text-format-item"),
                                            ("variant", "font-attributes"),
                                            ("size", "small"),
                                            ("numbers", record![("bold", 1), ("underline", 1)])
                                        ],
                                        record![
                                            ("kind", "text-format-item"),
                                            ("variant", "font-size"),
                                            ("size", "small")
                                        ]
                                    ]
                                )]
                            )
                        ]
                    ]
                )]
            ),
            (
                "words",
                record![
                    ("title", [14, 18, 90, 30]),
                    ("heading", [36, 72, 60, 30]),
                    ("body", [116, 76, 46, 24])
                ]
            )
        ]),
    );
    panels.set(
        "text-format-panel-others",
        format.clone().extend(&record![
            ("texts", record![("fixed", ["Format"])]),
            (
                "slots",
                record![(
                    "content",
                    format_rows(items![
                        items![
                            ["alignment-and-justification", "regular"],
                            ["indentation", "small"]
                        ],
                        items![["line-height", "regular"], ["font-point-size", "small"]],
                        items![["highlight", "regular"], ["highlight-picker", "small"]]
                    ])
                )]
            ),
            ("words", record![("title", [14, 18, 90, 30])]),
            (
                "marks",
                record![
                    ("justified", around(197., rows[0], 32., 26.)),
                    ("lessLines", [256., 76., 16.6, 24.]),
                    ("less", [273.6, 80., 10., 16.]),
                    ("more", [324, 80, 9, 16]),
                    ("moreLines", [335, 76, 16, 24]),
                    ("spacing", [30, 130, 10, 28]),
                    ("spacingLines", [41, 130, 20, 28]),
                    ("up", [194, 130, 14, 14]),
                    ("down", [194, 144, 14, 12]),
                    ("dot", around(337.3, rows[2], 32., 26.))
                ]
            )
        ]),
    );
    panels.set(
        "font-picker",
        record![
            ("kind", "font-picker"),
            ("frame", sheet.clone()),
            ("window", [200, -4]),
            ("texts", record![("fixed", ["Choose Font", "Search", "A"])]),
            (
                "points",
                close["points"]
                    .clone()
                    .extend(&record![("sheet", [10, 240]), ("field", [200, 93])])
                    .extend(&rim(93., 16., "field"))
                    .extend(&record![("group", [30, 230]), ("line", [200., 237.83])])
            ),
            (
                "marks",
                close["marks"].clone().extend(&record![
                    ("magnifier", [26, 82, 24, 24]),
                    ("microphone", [350, 80, 24, 28])
                ])
            ),
            (
                "words",
                record![
                    ("title", [140, 26, 120, 26]),
                    ("search", [52, 82, 70, 24]),
                    ("letter", [30, 160, 24, 18])
                ]
            )
        ],
    );
    panels.set(
        "dictionary-panel",
        record![
            ("kind", "dictionary-panel"),
            (
                "frame",
                record![("x", 0), ("y", 62), ("width", 402), ("height", 812)]
            ),
            ("window", [200, -4]),
            ("slots", record![("title", ["apple"])]),
            (
                "texts",
                record![(
                    "fixed",
                    ["No Content Found", "Search Web", "Manage Dictionaries"]
                )]
            ),
            (
                "points",
                close["points"]
                    .clone()
                    .extend(&record![("sheet", [40, 300])])
            ),
            ("marks", close["marks"].clone()),
            (
                "words",
                record![
                    ("title", [170, 25, 64, 30]),
                    ("none", [100, 345, 200, 26]),
                    ("search", [140, 388, 130, 26]),
                    ("manage", [105, 434, 200, 28])
                ]
            )
        ],
    );
    panels.set(
        "share-sheet",
        share.clone().extend(&record![
            ("slots", record![("label", ["Hello"])]),
            (
                "texts",
                record![("fixed", ["Copy", "More", "Save to Files"])]
            ),
            (
                "points",
                record![("sheet", [300, 60])]
                    .extend(&rim(120., 0., "rim"))
                    .extend(&record![
                        ("line", [200., 104.8]),
                        ("disc", [31, 292]),
                        ("discMiddle", [59, 287])
                    ])
            ),
            (
                "marks",
                record![
                    ("typed", [38, 36, 38, 40]),
                    ("more", [130, 140, 38, 28]),
                    ("pages", [45, 262, 30, 38]),
                    ("folder", [129, 264, 38, 31])
                ]
            ),
            (
                "words",
                record![
                    ("label", [100, 44, 60, 26]),
                    ("app", [26, 195, 68, 16]),
                    ("more", [118, 195, 45, 16]),
                    ("copy", [40, 319, 40, 17]),
                    ("save", [108, 318, 90, 18])
                ]
            )
        ]),
    );
    panels.set(
        "share-sheet-link",
        share.clone().extend(&record![
            ("variant", "link"),
            (
                "slots",
                record![("title", ["Example Domain"]), ("label", ["example.com"])]
            ),
            ("texts", record![("fixed", ["Copy", "More"])]),
            (
                "marks",
                record![
                    ("compass", [38, 36, 38, 40]),
                    ("glasses", [122, 266, 52, 26])
                ]
            ),
            (
                "words",
                record![
                    ("title", [100., 36., 140., 20.5]),
                    ("label", [100, 57, 120, 20]),
                    ("more", [118, 195, 45, 16]),
                    ("copy", [40, 319, 40, 17]),
                    ("read", [108, 318, 90, 34])
                ]
            )
        ]),
    );
    panels.set(
        "file-picker",
        record![
            ("kind", "file-picker"),
            ("frame", sheet.clone()),
            ("window", [200, -4]),
            (
                "texts",
                record![("fixed", concat(&[items!["Search"], recents.clone()]))]
            ),
            (
                "points",
                picker["points"].clone().extend(&record![
                    ("sheet", [201, 300]),
                    ("tools", [340, 38]),
                    ("field", [200, 93])
                ])
            ),
            (
                "marks",
                picker["marks"].clone().extend(&record![
                    ("cross", [296, 26, 28, 28]),
                    ("more", [350, 32, 26, 14]),
                    ("magnifier", [28, 82, 22, 24])
                ])
            ),
            (
                "words",
                picker["words"].clone().extend(&record![
                    ("title", [165, 26, 72, 24]),
                    ("search", [53, 84, 64, 24])
                ])
            )
        ],
    );
    panels.set("file-browser", browser.clone());
    panels.set(
        "file-browser-items",
        browser.clone().extend(&record![
            (
                "slots",
                browser["slots"].clone().extend(&record![
                    (
                        "leading",
                        items![record![
                            ("kind", "toolbar-button"),
                            ("slots", record![("label", ["First"])])
                        ]]
                    ),
                    (
                        "trailing",
                        items![record![
                            ("kind", "toolbar-button"),
                            ("variant", "shared"),
                            (
                                "slots",
                                record![(
                                    "icon",
                                    items![record![(
                                        "block",
                                        record![
                                            ("color", "#191919"),
                                            ("width", 20),
                                            ("height", 20)
                                        ]
                                    )]]
                                )]
                            )
                        ]]
                    )
                ])
            ),
            (
                "words",
                browser["words"]
                    .clone()
                    .extend(&record![("first", [25, 10, 50, 26])])
            )
        ]),
    );
    panels.set(
        "document-launch-screen",
        launch(
            558.,
            398.,
            138.,
            true,
            record![
                (
                    "slots",
                    record![("title", ["Notes"]), ("actions", actions.clone())]
                ),
                ("texts", record![("fixed", recents.clone())]),
                ("points", record![("action", [80, 268])]),
                ("words", record![("action", [140, 258, 130, 24])])
            ],
        ),
    );
    panels.set(
        "document-launch-screen-accessories",
        launch(
            558.,
            398.,
            107.,
            false,
            record![
                (
                    "slots",
                    record![
                        ("title", ["Notes"]),
                        (
                            "actions",
                            concat(&[actions.clone(), items!["Choose a Template"]])
                        ),
                        (
                            "background",
                            items![record![(
                                "block",
                                record![("color", "#cce6ff"), ("width", 402), ("height", 812)]
                            )]]
                        )
                    ]
                ),
                ("texts", record![("fixed", recents.clone())]),
                (
                    "points",
                    record![
                        ("action", [80, 238]),
                        ("second", [80, 300]),
                        ("page", [201, 40])
                    ]
                ),
                (
                    "words",
                    record![
                        ("action", [140, 227, 130, 24]),
                        ("second", [110, 289, 190, 26])
                    ]
                )
            ],
        ),
    );
    panels.set(
        "document-launch-screen-uikit",
        launch(
            495.8,
            273.3,
            117.,
            true,
            record![
                ("slots", record![("title", ["Notes"])]),
                ("texts", record![("fixed", recents.clone())])
            ],
        ),
    );
    panels = panels.extend(&sheet::cases());
    panels = panels.extend(&bar::cases());
    panels = panels.extend(&popover::cases());
    panels = panels.extend(&knob::cases());
    panels = panels.extend(&paste::cases());
    panels = panels.extend(&menu::cases());
    panels
}
