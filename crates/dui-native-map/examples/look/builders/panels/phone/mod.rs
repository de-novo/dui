//! Phone measurements refine the Catalyst bars before tablet tabs are added.
use super::*;
use pad::tabs::append;
mod placement;
pub(crate) use placement::bars;
const TABS: &str = "tab-bar";
const ITEM: &str = "tab-bar-item";
const STYLES: [&str; 2] = ["inline", "compact"];

fn one(f: &impl Measurements, id: &str, selected: bool) -> Read<F> {
    let case = f.labeled_case(id, &[], &["One"])?;
    case.at("parts")
        .at("labels")
        .items()
        .iter()
        .filter(|l| l.string("text") == Some("One"))
        .nth(usize::from(!selected))
        .cloned()
        .ok_or_else(|| {
            if id == TABS {
                "Cannot read properties of undefined (reading 'frame')".to_owned()
            } else {
                "Cannot destructure property 'font' of 'undefined' as it is undefined.".to_owned()
            }
        })
}
fn item_label(f: &impl Measurements, mut label: F) -> Read<F> {
    let top = value(label.at("style"), "top")?;
    let usual = value(one(f, TABS, false)?.at("frame"), "y")?;
    for name in STYLES {
        let flag = format!("has:{name}-items");
        for selected in [false, true] {
            let mut flags = vec![flag.as_str()];
            if selected {
                flags.push("selected");
            }
            let word = one(f, &format!("tab-bar-{name}"), selected)?;
            let mut style = alert::font(&word)?;
            let frame = word.at("frame");
            style.put("top", number(round(top + value(frame, "y")? - usual)));
            style.put("lineHeight", frame.at("height").clone());
            append(&mut label, "when", condition(&flags, style));
        }
    }
    Ok(label)
}
pub(crate) fn styled(f: &impl Measurements, mut bar: F, mut item: F) -> Read<F> {
    let mut root = item.at("root").clone();
    let mut parts = root.at("parts").items().to_vec();
    for part in &mut parts {
        if part.string("name") == Some("label") {
            *part = item_label(f, part.clone())?;
        }
    }
    root.put("parts", F::List(parts));
    item.put("root", root);
    for name in STYLES {
        append(&mut bar, "hands", text(&format!("number:{name}-items")));
    }
    Ok(F::object([(TABS, bar), (ITEM, item)]))
}

fn layer(name: &str, style: F, flag: Option<&str>) -> F {
    if let Some(flag) = flag {
        F::object([
            ("name", text(name)),
            ("only", words(&[flag])),
            ("style", style),
        ])
    } else {
        slot(name, style)
    }
}
fn line(f: &impl Measurements) -> Read<()> {
    let id = "navigation-bar-opaque";
    let case = f.case(
        id,
        &["scenes/light/measured/line", "scenes/dark/measured/line"],
    )?;
    let red = |scheme: &str| -> Read<f64> {
        let color = case
            .at("scenes")
            .at(scheme)
            .at("measured")
            .string("line")
            .ok_or_else(|| format!("{id} has no line in {scheme}"))?;
        Ok(u8::from_str_radix(color.get(1..3).unwrap_or_default(), 16).map_or(f64::NAN, f64::from))
    };
    let light = crate::marks::byte(255. - red("light")?);
    let dark = crate::marks::byte(red("dark")?);
    f.add(
        "barLine",
        F::object([
            ("light", text(&format!("#000000{light}"))),
            ("dark", text(&format!("#ffffff{dark}"))),
            ("source", text("measured")),
        ]),
    )
}
pub(crate) fn ground(f: &impl Measurements, mut bar: F) -> Read<F> {
    let mut root = bar.at("root").clone();
    let mut rows = root.at("parts").items().to_vec();
    let page = rows
        .iter()
        .position(|p| p.string("slot") == Some("content"))
        .map(|i| rows.remove(i))
        .unwrap_or(F::Null);
    line(f)?;
    let cover = F::object([
        ("position", text("absolute")),
        ("left", number(0.)),
        ("top", number(0.)),
        ("right", number(0.)),
        ("bottom", number(0.)),
    ]);
    let under = F::object([
        ("position", text("absolute")),
        ("left", number(0.)),
        ("right", number(0.)),
        ("top", text("100%")),
    ]);
    let mut edge = under.clone();
    edge.put("height", number(0.33));
    let background = |mut style: F, color: &str| {
        style.put("background", text(color));
        style
    };
    let mut layers = vec![
        layer(
            "ground",
            background(cover.clone(), "$systemBackground"),
            Some("has:opaque"),
        ),
        layer("background", cover, None),
        layer(
            "own-line",
            background(edge.clone(), "$barLine"),
            Some("has:line"),
        ),
        layer("line", edge, None),
        layer("shadow", under, None),
    ];
    for mut row in rows {
        let mut style = extend(F::object([]), row.at("style").clone());
        style.put("position", text("relative"));
        row.put("style", style);
        layers.push(row);
    }
    let head = F::object([
        ("name", text("head")),
        (
            "style",
            F::object([
                ("position", text("relative")),
                ("direction", text("column")),
                ("width", text("fill")),
            ]),
        ),
        ("parts", F::List(layers)),
    ]);
    root.put("parts", list([head, page]));
    append(
        &mut bar,
        "open",
        gap(
            &["slot:background|line|shadow or has:opaque"],
            "The place of the ground behind the status bar, which belongs to the screen and not to the bar",
        ),
    );
    bar.put("root", root);
    Ok(bar)
}
