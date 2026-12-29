use super::*;
fn popover(y: f64, top: f64, more: Value) -> Value {
    let inside = record![
        ("at", [20., 41.83 - top]),
        ("kind", "text-label"),
        ("slots", record![("content", ["Inside"])])
    ];
    let points = record![
        ("surface", [100., top + 90.]),
        ("rim.0", [50., top + 0.17]),
        ("rim.1", [50., top + 0.5]),
        ("rim.2", [50., top + 0.83])
    ];
    record![
        ("kind", "popover"),
        (
            "frame",
            record![("x", 101), ("y", y), ("width", 200), ("height", 133)]
        ),
        ("page", page_colors()),
        ("given", record![("width", 200), ("height", 120)]),
        ("slots", record![("content", [inside])]),
        ("points", points),
        ("words", record![("inside", [16, 40, 60, 24])])
    ]
    .extend(&more)
}
pub(crate) fn cases() -> Value {
    let mut popover_places = Value::object();
    popover_places.set("popover", popover(267., 0., record![]));
    popover_places.set(
        "popover-below",
        popover(
            440.,
            13.,
            record![("screen", "popover-up"), ("variant", "below")],
        ),
    );
    popover_places.set(
        "popover-color",
        popover(
            440.,
            13.,
            record![
                ("variant", "below"),
                (
                    "given",
                    record![("width", 200), ("height", 120)]
                        .extend(&record![("background", "#3366ff")])
                )
            ],
        ),
    );
    popover_places
}
