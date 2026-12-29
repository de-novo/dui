//! Swipe actions share width equally. A 51-point row puts the icon above the title.
use super::*;
use dui_native_map::foundation::number::js_text;
const BELOW: &str = "!less:row-height=51";
const UNDER: &[&str] = &["slot:icon", BELOW];
const BESIDE: &[&str] = &["slot:icon", "less:row-height=51"];
const NORMAL: &str = "swipe-actions";

pub(super) fn actions() -> F {
    let content = F::object([
        ("name", text("content")),
        (
            "style",
            F::object([("width", text("fill")), ("height", text("fill"))]),
        ),
        ("slot", text("item")),
    ]);
    let action = F::object([
        ("name", text("action")),
        ("repeat", text("slot:content")),
        (
            "style",
            F::object([
                ("width", text("100%")),
                ("minWidth", number(0.)),
                ("shrink", number(1.)),
                ("height", text("fill")),
            ]),
        ),
        ("parts", list([content])),
    ]);
    let root = F::object([
        ("name", text("actions")),
        ("source", text("measured")),
        (
            "style",
            F::object([("height", text("fill")), ("overflow", text("hidden"))]),
        ),
        ("parts", list([action])),
    ]);
    F::object([
        ("source", text("swipe")),
        ("hands", words(&["number:row-height"])),
        ("root", root),
    ])
}

// A label occupies half the requested width, offset by half its own width.
struct Caption {
    height: f64,
    font: f64,
    margin: f64,
}
impl Caption {
    fn halves(&self, name: &str, only: &[&str], picture: Option<F>) -> F {
        let track = F::object([("fr", number(1.))]);
        let tracks = F::object([
            ("kind", text("tracks")),
            ("tracks", list([track.clone(), track])),
        ]);
        let mut outer = F::object([
            ("display", text("grid")),
            ("gridTemplateColumns", tracks),
            ("shrink", number(0.)),
            ("height", text("fill")),
        ]);
        let mut style = F::object([
            ("position", text("relative")),
            ("left", text("50%")),
            ("height", text("fill")),
            ("alignItems", text("center")),
            ("justifyContent", text("center")),
            ("whiteSpace", text("nowrap")),
            ("paddingX", number(4.)),
            ("fontSize", number(self.font)),
            ("lineHeight", number(self.height)),
        ]);
        if name == "under" {
            outer.put("height", number(self.height));
            outer.put("alignSelf", text("center"));
            outer.put("marginTop", number(self.margin));
            style.put("color", text("$secondaryLabel"));
        }
        let mut children: Vec<_> = picture.into_iter().collect();
        children.push(F::object([
            ("name", text(&format!("{name}-text"))),
            ("slot", text("label")),
        ]));
        let label = F::object([
            ("name", text(&format!("{name}-label"))),
            ("style", style),
            ("parts", F::List(children)),
        ]);
        F::object([
            ("name", text(name)),
            ("source", text("measured")),
            ("only", words(only)),
            ("style", outer),
            ("parts", list([label])),
        ])
    }
}

fn pill(f: &impl Measurements, caption: &Caption, mut icon: F, low: f64, high: f64) -> Read<F> {
    let chosen = |key, id| -> Read<F> {
        Ok(F::object([
            ("author", text("accentColor")),
            ("else", F::Text(f.color(key, id, "fill")?)),
        ]))
    };
    let mut style = continuous(F::object([
        ("position", text("relative")),
        ("grow", number(1.)),
        ("shrink", number(0.)),
        ("flexBasis", number(0.)),
        ("minHeight", number(low)),
        ("maxHeight", number(high)),
        ("minWidth", number(low)),
        ("alignItems", text("stretch")),
        ("justifyContent", text("center")),
        ("borderRadius", number(high / 2.)),
    ]));
    style.put("background", chosen("swipeAction", NORMAL)?);
    let when = list([
        condition(
            &["variant:destructive"],
            F::object([(
                "background",
                chosen("swipeActionDestructive", "swipe-actions-leading")?,
            )]),
        ),
        condition(
            UNDER,
            F::object([
                ("grow", number(0.)),
                ("shrink", number(0.)),
                ("flexBasis", text("auto")),
                ("height", number(high)),
                ("minWidth", number(high)),
                ("alignItems", text("center")),
            ]),
        ),
    ]);
    let room = F::object([
        ("name", text("room")),
        ("only", words(BESIDE)),
        (
            "style",
            F::object([
                ("height", text("fill")),
                ("aspectRatio", number(1.)),
                ("shrink", number(0.)),
            ]),
        ),
    ]);
    let picture = F::object([
        ("name", text("picture")),
        ("only", words(&["slot:icon"])),
        (
            "style",
            F::object([
                ("position", text("absolute")),
                ("right", text("100%")),
                ("top", number(0.)),
                ("bottom", number(0.)),
                ("aspectRatio", number(1.)),
                ("alignItems", text("center")),
                ("justifyContent", text("center")),
            ]),
        ),
        ("parts", list([icon.clone()])),
    ]);
    icon.put("only", words(UNDER));
    let parts = list([
        room,
        caption.halves("beside", &["less:row-height=51"], Some(picture)),
        caption.halves("alone", &["!slot:icon", BELOW], None),
        icon,
    ]);
    Ok(F::object([
        ("name", text("pill")),
        ("source", text("measured")),
        ("style", style),
        ("when", when),
        ("parts", parts),
    ]))
}
pub(super) fn action(f: &impl Measurements) -> Read<F> {
    let first = |id| part(f, id, "pills", 0);
    let low = value(&first("swipe-actions-low")?, "height")?;
    let high = value(&first("swipe-actions-higher")?, "height")?;
    let normal = first(NORMAL)?;
    let label = part(f, NORMAL, "labels", 0)?;
    let below = "swipe-actions-icon-below";
    let lower = first(below)?;
    let caption = Caption {
        height: value(label.at("frame"), "height")?,
        font: value(label.at("font"), "pointSize")?,
        margin: value(part(f, below, "labels", 0)?.at("frame"), "y")?
            - value(&lower, "y")?
            - value(&lower, "height")?,
    };
    let short = "swipe-actions-icon-short";
    let case = f.case(short, &["scenes/light/measured/picture"])?;
    let ratio =
        round(value(probe(&case, short, "picture")?, "width")?) / value(&first(short)?, "height")?;
    let icon = F::object([
        ("name", text("icon")),
        ("source", text("measured")),
        (
            "style",
            F::object([
                (
                    "height",
                    text(&format!("{}%", js_text(round(ratio * 100.)))),
                ),
                ("aspectRatio", number(1.)),
            ]),
        ),
        ("slot", text("icon")),
    ]);
    let style = F::object([
        ("width", text("fill")),
        ("height", text("fill")),
        ("direction", text("column")),
        ("alignItems", text("stretch")),
        ("justifyContent", text("center")),
        ("paddingX", number(value(&normal, "x")?)),
        ("paddingY", number(value(&normal, "y")?)),
        ("color", text("#ffffff")),
    ]);
    let parts = list([
        pill(f, &caption, icon, low, high)?,
        caption.halves("under", UNDER, None),
    ]);
    let root = F::object([
        ("name", text("action")),
        ("source", text("measured")),
        ("style", style),
        (
            "when",
            list([condition(UNDER, F::object([("paddingY", number(0.))]))]),
        ),
        ("parts", parts),
    ]);
    Ok(F::object([
        ("source", text("swipe")),
        ("defaults", F::object([("row-height", number(24.))])),
        ("root", root),
    ]))
}

pub(super) fn uncovered(f: &impl Measurements, cells: &F) -> Read<F> {
    let case = f.case(NORMAL, &["parts/edge"])?;
    let edge = number(value(case.at("parts"), "edge")?);
    let held = F::object([
        ("name", text("held")),
        (
            "style",
            F::object([
                ("width", text("100%")),
                ("shrink", number(0.)),
                ("height", text("fill")),
                ("alignItems", text("center")),
            ]),
        ),
        ("parts", cells.clone()),
    ]);
    let side = |key: &str, slot: &str, direction: &str| {
        let action = F::object([
            ("name", text(slot)),
            (
                "style",
                F::object([
                    ("position", text("relative")),
                    (key, edge.clone()),
                    ("height", text("fill")),
                    ("shrink", number(0.)),
                ]),
            ),
            (
                "use",
                F::object([
                    ("kind", text("swipe-actions")),
                    ("shared", words(&["row-height"])),
                    ("slots", F::object([("content", text(slot))])),
                ]),
            ),
        ]);
        F::object([
            ("name", text(&format!("swiped-{slot}"))),
            ("source", text("measured")),
            ("only", words(&[&format!("slot:{slot}")])),
            (
                "style",
                F::object([
                    ("position", text("absolute")),
                    ("inset", number(0.)),
                    ("direction", text(direction)),
                    ("overflow", text("hidden")),
                ]),
            ),
            ("parts", list([action, held.clone()])),
        ])
    };
    let mut parts = vec![
        side("left", "leading-actions", "row"),
        side("right", "trailing-actions", "row-reverse"),
    ];
    parts.extend_from_slice(cells.items());
    Ok(F::List(parts))
}
