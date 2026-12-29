//! Level indicators use a measured tick row and separate thresholds for a
//! single value and for individual cells. Equal thresholds select neither.
use super::*;
use marks::{note, sample};
mod bar;
mod ticks;
const LEVEL: &str = "gauge.continuous";
const STAR: &str = "rating-bar";
const TICKS: [&str; 3] = ["variant:continuous", "has:tickMarks", "!is:tickMarks=0"];
const BOTH: [&str; 5] = [
    "variant:continuous",
    "has:tickMarks",
    "!is:tickMarks=0",
    "has:mark-before",
    "has:mark-after",
];
const CIRCULAR: &str = "variant:accessory-circular|accessory-circular-capacity";
fn defaults() -> F {
    F::object([
        ("minimum", number(0.)),
        ("maximum", number(5.)),
        ("value", number(0.)),
    ])
}
fn height(f: &impl Measurements, id: &str) -> Read<f64> {
    value(frame(&f.case(id, &["geometry/frame"])?), "height")
}

pub(in crate::builders::appkit) fn rating(f: &impl Measurements) -> Read<F> {
    let h = height(f, STAR)?;
    let m = sample(f, STAR, "star")?;
    f.unique_glyph("star", marks::shape_with_argument(&m, "star", "", h)?)?;
    let star = |name, flags: &[&str], token, key| -> Read<F> {
        let style = F::object([
            ("square", number(h)),
            ("color", F::Text(f.color(token, STAR, key)?)),
        ]);
        Ok(F::object([
            ("name", text(name)),
            ("source", text("measured")),
            ("only", words(flags)),
            ("glyph", text("star")),
            ("style", style),
        ]))
    };
    let picture = |slot, flags: &[&str], style| {
        F::object([
            ("name", text(slot)),
            ("slot", text(slot)),
            ("copies", F::Bool(true)),
            ("only", words(flags)),
            ("style", style),
        ])
    };
    let holds = "reaches:level=0.5";
    let empty = "!reaches:level=0.5";
    let parts = list([
        star("star", &["!slot:filled-icon", holds], "star", "filled")?,
        star(
            "empty-star",
            &["!slot:filled-icon|empty-icon", "!has:filled-only", empty],
            "starEmpty",
            "rest",
        )?,
        picture("filled-icon", &[holds], F::object([])),
        picture("empty-icon", &[empty], F::object([])),
        picture(
            "filled-icon",
            &["!slot:empty-icon", empty],
            F::object([("opacity", number(0.25))]),
        ),
    ]);
    let size = F::object([
        ("minWidth", number(h)),
        ("minHeight", number(h)),
        ("alignItems", text("center")),
        ("justifyContent", text("center")),
    ]);
    let place = F::object([
        ("name", text("place")),
        ("repeat", text("units")),
        ("style", size),
        ("parts", parts),
    ]);
    let tracks = F::object([
        ("kind", text("tracks")),
        ("tracks", list([F::object([("fr", number(1.))])])),
    ]);
    let style = F::object([
        ("display", text("grid")),
        ("gridAutoFlow", text("column")),
        ("gridAutoColumns", tracks),
    ]);
    let root = F::object([
        ("name", text("row")),
        ("style", style),
        ("parts", list([place])),
    ]);
    let open = list([F::object([
        ("if", words(&["!slot:filled-icon"])),
        ("what", note("The star")),
    ])]);
    Ok(F::object([
        ("source", text("level")),
        ("defaults", defaults()),
        ("open", open),
        ("root", root),
    ]))
}

pub(in crate::builders::appkit) fn accessory_input(f: &impl Measurements) -> Read<F> {
    let h = height(f, LEVEL)?;
    let ticks: F = serde_json::from_str(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../rules/controls/measured/appkit-level-ticks.json"
    )))
    .map_err(|e| e.to_string())?;
    for (token, key) in [("levelMinor", "minor"), ("levelMajor", "major")] {
        let colors = ticks.at(key);
        f.add(
            token,
            F::object([
                ("light", colors.at("light").clone()),
                ("dark", colors.at("dark").clone()),
                ("source", text("levelTicks")),
            ]),
        )?;
    }
    f.add(
        "gaugeMark",
        F::object([
            ("light", text("$label")),
            ("dark", text("$label")),
            ("source", text("measured")),
            ("author", text("accentColor")),
        ]),
    )?;
    let colors = F::object([
        ("bare", text("-bare")),
        ("color", text("$label")),
        ("mark", text("$gaugeMark")),
        ("second", text("$secondaryLabel")),
        ("bar", plain_bar(f)?),
    ]);
    let open = F::object([
        ("fontSize", number(24.)),
        ("marginBottom", number(2.)),
        ("fontWeight", number(500.)),
    ]);
    let whole = F::object([("fontSize", number(25.2)), ("fontWeight", number(500.))]);
    let sizes = F::object([("open", open), ("whole", whole)]);
    Ok(F::object([
        ("height", number(h)),
        ("ticks", ticks),
        ("colors", colors),
        ("sizes", sizes),
    ]))
}
pub(in crate::builders::appkit) fn gauge(f: &impl Measurements, input: F) -> Read<F> {
    let accessory = input
        .at("variant")
        .text()
        .ok_or("missing accessory styles")?;
    let config = input.at("config");
    let ticks = config.at("ticks");
    let mut defaults = defaults();
    defaults.put("warning", number(0.));
    defaults.put("critical", number(0.));
    let gap = |flags: &[&str], what| F::object([("if", words(flags)), ("what", text(what))]);
    let mut open = vec![
        gap(
            &["has:tickMarks", "!variant:continuous"],
            "The tick marks under the bar",
        ),
        gap(&BOTH, "Marks on both sides of a level indicator"),
        gap(
            &["has:tiered", "!is:minimum=0"],
            "Where the colors of the cells change when the level does not begin at zero",
        ),
    ];
    open.extend_from_slice(input.at("open").items());
    let style = F::object([
        ("width", text("fill")),
        ("direction", text("column")),
        ("alignItems", text("stretch")),
        ("height", config.at("height").clone()),
        ("color", text("$label")),
    ]);
    let h = value(ticks, "intrinsicHeight")?;
    let when = list([
        condition(
            &TICKS,
            F::object([("height", number(h)), ("justifyContent", text("center"))]),
        ),
        condition(
            &BOTH,
            F::object([("height", number(h + value(ticks, "rowHeight")?))]),
        ),
        condition(
            &["variant:linear"],
            F::object([
                ("height", text("auto")),
                ("justifyContent", text("center")),
                ("lineHeight", number(16.)),
            ]),
        ),
        condition(&[accessory], F::object([("height", text("auto"))])),
        condition(&[CIRCULAR], F::object([("width", text("auto"))])),
    ]);
    let not = format!("!{accessory}");
    let label = |slot: &str, extra: F| {
        F::object([
            ("name", text(slot)),
            ("only", words(&[&not, &format!("slot:{slot}")])),
            (
                "style",
                overlay(F::object([("whiteSpace", text("nowrap"))]), &extra),
            ),
            ("slot", text(slot)),
        ])
    };
    let mut parts = input.at("parts").items().to_vec();
    parts.push(label(
        "label",
        F::object([("alignSelf", text("center")), ("marginBottom", number(8.))]),
    ));
    parts.push(ticks::row(ticks, true)?);
    let row = list([
        label("minimum-label", F::object([])),
        bar::build(f)?,
        label("maximum-label", F::object([])),
    ]);
    parts.push(F::object([
        ("name", text("row")),
        ("only", words(&[&not])),
        (
            "style",
            F::object([("alignItems", text("center")), ("gap", number(8.))]),
        ),
        ("parts", row),
    ]));
    parts.push(ticks::row(ticks, false)?);
    parts.push(label(
        "value-label",
        F::object([("alignSelf", text("center")), ("marginTop", number(5.))]),
    ));
    let root = F::object([
        ("name", text("root")),
        ("style", style),
        ("when", when),
        ("parts", F::List(parts)),
    ]);
    Ok(F::object([
        ("source", text("level")),
        ("defaults", defaults),
        ("open", F::List(open)),
        ("root", root),
    ]))
}
