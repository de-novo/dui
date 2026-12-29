//! The small list uses different label metrics. Toolbar suggestions use a
//! separate measured row geometry even when the field has a small size.
use super::*;
const NORMAL: &str = "suggestion-list-regular";
const HEADER: &str = "suggestion-list-header-regular";
const CHOSEN: &str = "suggestion-list-highlighted-regular";
const TOOLBAR: &str = "suggestion-list.toolbar";
const SELECTED: &str = "suggestion-list.toolbar-highlighted";
const BAR: &str = "variant:toolbar";
const PLAIN: &[&str] = &["mini", "small", "regular", "large", "extra-large"];

fn sample(f: &impl Measurements, id: &str, name: &str) -> Read<F> {
    let case = f.case(id, &[&format!("scenes/light/measured/{name}")])?;
    Ok(probe(&case, id, name)?.clone())
}
fn inset(f: &impl Measurements) -> Read<f64> {
    Ok(round(value(&sample(f, CHOSEN, "highlight")?, "x")?))
}
struct Bar {
    side: f64,
    height: f64,
    start: f64,
    radius: f64,
}
fn bar(f: &impl Measurements) -> Read<Bar> {
    let highlight = sample(f, SELECTED, "highlight")?;
    let words = sample(f, SELECTED, "chosenWords")?;
    let side = round(value(&highlight, "x")?);
    let height = round(value(&highlight, "height")?);
    let area = round(value(&highlight, "width")?) * height - round(value(&highlight, "area")?);
    Ok(Bar {
        side,
        height,
        start: round(round(value(&words, "x")?) - 0.5 - side),
        radius: nearest((area / (4. - std::f64::consts::PI)).sqrt()),
    })
}
fn full() -> F {
    F::object([("direction", text("column")), ("width", text("fill"))])
}
fn rows(name: &str) -> F {
    F::object([
        ("name", text(name)),
        ("style", full()),
        ("slot", text("content")),
    ])
}
fn radius(f: &impl Measurements, index: usize) -> Read<F> {
    let p = part(f, NORMAL, "corners", index)?;
    Ok(number(value(&p, "radius")?))
}
fn base() -> F {
    F::object([
        ("source", text("suggestions")),
        ("hands", words(&["size", "variant"])),
        ("plain", words(PLAIN)),
    ])
}

pub(super) fn list_control(f: &impl Measurements) -> Read<F> {
    let side = bar(f)?.side;
    let style = F::object([
        ("direction", text("column")),
        ("padding", number(inset(f)?)),
        ("borderRadius", radius(f, 0)?),
        (
            "background",
            F::Text(f.color("suggestionListFill", NORMAL, "fill")?),
        ),
        (
            "color",
            F::Text(f.color_field("suggestionListText", NORMAL, "words", "color")?),
        ),
        ("overflow", text("hidden")),
    ]);
    let mut result = base();
    result.put("open",list([F::object([("if",words(&[BAR])),("what",text("The colors, which shine through from behind the window, and the corners of that window; those of the list of AppKit are drawn"))]),F::object([("what",text("The shadow around the list, which the window server draws, and what shines through it"))])]));
    result.put(
        "root",
        F::object([
            ("name", text("list")),
            ("source", text("measured")),
            ("style", style),
            (
                "when",
                list([condition(&[BAR], F::object([("padding", number(side))]))]),
            ),
            ("parts", list([rows("sections")])),
        ]),
    );
    Ok(result)
}
fn label_at(f: &impl Measurements, id: &str, i: usize) -> Read<F> {
    part(f, id, "labels", i)
}
fn coord(label: &F, key: &str) -> Read<f64> {
    value(label.at("frame"), key)
}
fn point(label: &F) -> Read<F> {
    Ok(number(value(label.at("font"), "pointSize")?))
}
pub(super) fn section(f: &impl Measurements) -> Read<F> {
    let title = label_at(f, HEADER, 0)?;
    let row = bar(f)?;
    let regular = label_at(f, NORMAL, 0)?;
    let next = coord(&label_at(f, HEADER, 1)?, "y")? - coord(&regular, "y")?;
    let pad = inset(f)?;
    let style = F::object([
        ("height", number(next)),
        ("paddingTop", number(coord(&title, "y")? - pad)),
        ("paddingX", number(coord(&regular, "x")? - pad)),
        ("whiteSpace", text("nowrap")),
        ("fontSize", point(&title)?),
        ("fontWeight", title.at("font").at("weight").clone()),
        ("lineHeight", number(coord(&title, "height")?)),
        (
            "color",
            F::Text(f.color_field("suggestionListTitle", HEADER, "title", "color")?),
        ),
    ]);
    let toolbar = condition(
        &[BAR],
        F::object([
            ("height", number(row.height)),
            ("paddingTop", number(0.)),
            ("paddingX", number(row.start)),
            ("alignItems", text("center")),
            ("fontWeight", number(600.)),
        ]),
    );
    let title = F::object([
        ("name", text("title")),
        ("source", text("measured")),
        ("only", words(&["slot:title"])),
        ("style", style),
        ("when", list([toolbar])),
        ("slot", text("title")),
    ]);
    let mut result = base();
    result.put(
        "root",
        F::object([
            ("name", text("section")),
            ("source", text("measured")),
            ("style", full()),
            ("parts", list([title, rows("rows")])),
        ]),
    );
    Ok(result)
}

fn small(style: F, subtitle: bool) -> [F; 2] {
    ["size:mini", "size:small"].map(|size| {
        if subtitle {
            condition(&[size, "slot:subtitle"], style.clone())
        } else {
            condition(&[size], style.clone())
        }
    })
}
fn icon(f: &impl Measurements) -> Read<F> {
    let picture = part(f, "suggestion-list-icon-regular", "images", 0)?;
    let x = coord(&picture, "x")?;
    let w = coord(&picture, "width")?;
    let gap = |id| -> Read<F> { Ok(number(round(coord(&label_at(f, id, 0)?, "x")? - x - w))) };
    let shifted = coord(
        &part(f, "suggestion-list-second-icon-small", "images", 0)?,
        "x",
    )? - x;
    let style = F::object([
        ("width", number(w)),
        ("height", number(coord(&picture, "height")?)),
        ("marginEnd", gap("suggestion-list-icon-regular")?),
    ]);
    let mut when = small(
        F::object([("marginEnd", gap("suggestion-list-icon-small")?)]),
        false,
    )
    .to_vec();
    when.extend(small(
        F::object([
            ("marginStart", number(shifted)),
            ("marginEnd", number(-shifted - w)),
        ]),
        true,
    ));
    Ok(F::object([
        ("name", text("icon")),
        ("source", text("measured")),
        ("only", words(&["slot:icon"])),
        ("style", style),
        ("when", F::List(when)),
        ("slot", text("icon")),
    ]))
}
pub(super) fn row(f: &impl Measurements) -> Read<F> {
    let second = "suggestion-list-second-regular";
    let sub = label_at(f, second, 1)?;
    let icon = icon(f)?;
    let row = bar(f)?;
    let ink = F::Text(f.color_field("suggestionListChosenText", CHOSEN, "chosenWords", "color")?);
    let normal = label_at(f, NORMAL, 0)?;
    let pad = inset(f)?;
    let style = F::object([
        ("width", text("fill")),
        ("alignItems", text("center")),
        ("paddingY", number(coord(&normal, "y")? - pad)),
        ("paddingX", number(coord(&normal, "x")? - pad)),
        ("whiteSpace", text("nowrap")),
        ("fontSize", point(&normal)?),
        ("lineHeight", number(coord(&normal, "height")?)),
    ]);
    let tiny = label_at(f, "suggestion-list-small", 0)?;
    let mut when = small(
        F::object([
            ("fontSize", point(&tiny)?),
            ("lineHeight", number(coord(&tiny, "height")?)),
        ]),
        false,
    )
    .to_vec();
    let hover = continuous(F::object([
        ("color", ink.clone()),
        (
            "background",
            F::Text(f.color("suggestionListChosen", CHOSEN, "highlightFill")?),
        ),
        ("borderRadius", radius(f, 1)?),
    ]));
    let y = |id| -> Read<f64> { Ok(round(value(&sample(f, id, "words")?, "y")?)) };
    when.extend([
        condition(&["hovered"], hover),
        condition(
            &[BAR],
            F::object([
                ("height", number(row.height)),
                ("paddingX", number(row.start)),
            ]),
        ),
        condition(
            &[BAR, "slot:icon"],
            F::object([(
                "height",
                number(round(
                    row.height + y("suggestion-list.toolbar-icon")? - y(TOOLBAR)?,
                )),
            )]),
        ),
        condition(
            &[BAR, "hovered"],
            F::object([
                (
                    "background",
                    F::Text(f.color("suggestionBarChosen", SELECTED, "highlightFill")?),
                ),
                ("borderRadius", number(row.radius)),
            ]),
        ),
    ]);
    let subtitle = F::object([
        ("name", text("subtitle")),
        ("source", text("measured")),
        ("only", words(&["slot:subtitle"])),
        (
            "style",
            F::object([
                ("fontSize", point(&sub)?),
                ("lineHeight", number(coord(&sub, "height")?)),
                (
                    "color",
                    F::Text(f.color_field("suggestionListSecond", second, "second", "color")?),
                ),
            ]),
        ),
        (
            "when",
            list([condition(&["hovered"], F::object([("color", ink)]))]),
        ),
        ("slot", text("subtitle")),
    ]);
    let content = F::object([
        ("name", text("words")),
        (
            "style",
            F::object([("direction", text("column")), ("grow", number(1.))]),
        ),
        (
            "parts",
            list([
                label("label", F::object([])),
                label("content", F::object([])),
                subtitle,
            ]),
        ),
    ]);
    let root = F::object([
        ("name", text("row")),
        ("source", text("measured")),
        ("style", style),
        ("when", F::List(when)),
        ("parts", list([icon, content])),
    ]);
    Ok(F::object([
        ("source", text("suggestions")),
        ("plain", words(&PLAIN[2..])),
        ("root", root),
    ]))
}

pub(super) fn attached(f: &impl Measurements, search: bool) -> Read<Vec<F>> {
    let prefix = if search {
        "suggestion-list-search"
    } else {
        "suggestion-list"
    };
    let mut parts = Vec::new();
    for (id, tests, extra) in [
        (
            format!("{prefix}-regular"),
            words(&["slot:suggestions", "!variant:toolbar", "!size:mini|small"]),
            None,
        ),
        (
            format!("{prefix}-small"),
            words(&["slot:suggestions", "!variant:toolbar", "size:mini|small"]),
            Some(("size", "small")),
        ),
        (
            TOOLBAR.into(),
            words(&["slot:suggestions", BAR]),
            Some(("variant", "toolbar")),
        ),
    ] {
        let case = f.case(&id, &["parts/field"])?;
        let field = case.at("parts").at("field");
        let side = number(-value(field, "side")?);
        let style = F::object([
            ("position", text("absolute")),
            ("width", text("auto")),
            ("top", text("100%")),
            ("left", side.clone()),
            ("right", side),
            ("marginTop", number(value(field, "below")?)),
        ]);
        let mut usage = F::object([
            ("kind", text("suggestion-list")),
            ("slots", F::object([("content", text("suggestions"))])),
        ]);
        if let Some((key, v)) = extra {
            usage.put(key, text(v));
        }
        parts.push(F::object([
            ("name", text("suggestions")),
            ("source", text("measured")),
            ("only", tests),
            ("style", style),
            ("use", usage),
        ]));
    }
    Ok(parts)
}
