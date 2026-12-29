use super::*;
fn place(row: i32, width: f64, more: Value) -> Value {
    record![
        ("kind", "paste-button"),
        ("screen", "paste-buttons"),
        (
            "frame",
            record![
                ("x", 40),
                ("y", 100 + 80 * row),
                ("width", width),
                ("height", 34.3333)
            ]
        ),
        ("margin", 8),
        ("window", [-7, -7]),
        ("points", record![("fill", [width / 2., 3.])])
    ]
    .extend(&more)
}
fn icon(x: f64) -> Value {
    record![("marks", record![("icon", [x - 1., 7., 15., 21.])])]
}
fn set(row: i32, width: f64, more: Value) -> Value {
    let mut out = place(row, width, more);
    out.set("screen", "paste-buttons-set");
    out
}
pub(crate) fn cases() -> Value {
    let mut paste_places = Value::object();
    paste_places.set(
        "paste-button",
        place(
            0,
            87.3333,
            icon(13.33).extend(&record![
                ("words", record![("label", [33, 7, 45, 20])]),
                ("numbers", record![("square", 1)])
            ]),
        ),
    );
    paste_places.set(
        "paste-button-icon",
        place(
            1,
            41.,
            icon(13.67).extend(&record![(
                "numbers",
                record![("square", 1), ("icon-only", 1)]
            )]),
        ),
    );
    paste_places.set(
        "paste-button-label",
        place(
            2,
            66.3333,
            record![
                ("words", record![("label", [11, 7, 45, 20])]),
                ("numbers", record![("square", 1), ("label-only", 1)])
            ],
        ),
    );
    paste_places.set(
        "paste-button-small",
        place(
            3,
            87.3333,
            record![("numbers", record![("small-corners", 1)])],
        ),
    );
    paste_places.set("paste-button-medium", place(4, 87.3333, record![]));
    paste_places.set(
        "paste-button-large",
        place(
            5,
            87.3333,
            record![("numbers", record![("large-corners", 1)])],
        ),
    );
    paste_places.set(
        "paste-button-capsule",
        place(7, 87.3333, record![("numbers", record![("capsule", 1)])]),
    );
    paste_places.set(
        "paste-button-disabled",
        set(0, 87.3333, record![("states", ["disabled"])]),
    );
    paste_places.set(
        "paste-button-color",
        set(
            1,
            87.3333,
            record![("given", record![("background", "#008080")])],
        ),
    );
    paste_places.set(
        "paste-button-tint",
        place(
            6,
            87.3333,
            record![
                (
                    "frame",
                    record![
                        ("x", 176.6667),
                        ("y", 580),
                        ("width", 86.6667),
                        ("height", 34.3333)
                    ]
                ),
                ("given", record![("accentColor", "#008080")])
            ],
        ),
    );
    paste_places.set(
        "paste-button-colors",
        set(
            2,
            87.3333,
            record![(
                "given",
                record![("background", "#ffdd00"), ("color", "#000000")]
            )],
        ),
    );
    paste_places.set(
        "paste-button-radius",
        set(
            3,
            87.3333,
            record![("numbers", record![("square", 1), ("radius", 10)])],
        ),
    );
    paste_places.set(
        "paste-button-trailing",
        set(4, 87.3333, record![("variant", "trailing")]),
    );
    paste_places.set(
        "paste-button-top",
        set(
            5,
            66.3333,
            record![
                ("variant", "top"),
                (
                    "frame",
                    record![
                        ("x", 40),
                        ("y", 500),
                        ("width", 66.3333),
                        ("height", 58.6667)
                    ]
                )
            ],
        ),
    );
    paste_places.set(
        "paste-button-bottom",
        set(
            6,
            66.3333,
            record![
                ("variant", "bottom"),
                (
                    "frame",
                    record![
                        ("x", 40),
                        ("y", 580),
                        ("width", 66.3333),
                        ("height", 58.6667)
                    ]
                )
            ],
        ),
    );
    paste_places
}
