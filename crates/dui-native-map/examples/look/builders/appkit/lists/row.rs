use super::*;
const IN_LIST: &str = "variant:inset|plain|sidebar|bordered";
const OUTSIDE: &str = "!variant:inset|plain|sidebar|bordered";
const BADGES: &str = "list-badges";

fn color(value: &str) -> F {
    F::object([("color", text(value))])
}

fn badge(f: &impl Measurements) -> Read<F> {
    let capsule = sample(f, BADGES, "badge1")?;
    let ink = sample(f, BADGES, "badge3")?;
    let pale = color(&f.color_field("sidebarBadge", "list.sidebar-badges", "badge0", "color")?);
    let selected = color(&f.color_field(
        "sidebarChosenBadge",
        "list.sidebar-dressed-chosen",
        "badge1",
        "color",
    )?);
    let h = metric(&capsule, "height")?;
    let width = metric(&capsule, "width")?;
    let pad = round(
        metric(&capsule, "x")? + width
            - metric(&ink, "x")?
            - metric(&ink, "width")?
            - metric(&ink, "bearing")? / 2.,
    );
    let style = F::object([
        ("alignItems", text("center")),
        ("justifyContent", text("center")),
        ("height", number(h)),
        ("borderRadius", number(h / 2.)),
        ("whiteSpace", text("nowrap")),
        ("paddingX", number(pad)),
        ("fontSize", number(metric(&ink, "fontSize")?)),
        ("fontWeight", number(500.)),
        ("color", text("$secondaryLabel")),
    ]);
    let prominent = "has:prominentBadge";
    let when = list([
        condition(&["inactive"], color("$tertiaryLabel")),
        condition(&[SIDEBAR], pale.clone()),
        condition(&["selected", SIDEBAR], selected),
        condition(&["selected", "focused", "!inactive"], color("$onAccent")),
        condition(
            &[prominent],
            F::object([
                (
                    "background",
                    F::Text(f.color_field("listBadge", BADGES, "shape1", "color")?),
                ),
                ("color", text("$onAccent")),
                ("minWidth", number(width)),
            ]),
        ),
        condition(
            &[prominent, SIDEBAR],
            background(&f.color_field(
                "sidebarListBadge",
                "list.sidebar-badges",
                "shape1",
                "color",
            )?),
        ),
        condition(&[prominent, "inactive"], color("$tertiaryLabel")),
        condition(&["has:paleBadge", SIDEBAR], pale),
    ]);
    Ok(F::object([
        ("name", text("badge")),
        ("source", text("measured")),
        ("style", style),
        ("when", when),
        ("slot", text("badge")),
    ]))
}
fn ink_over(f: &impl Measurements, inactive: bool) -> Read<F> {
    let id = "list.sidebar-dressed";
    let token = if inactive {
        "sidebarListInkOverInactive"
    } else {
        "sidebarListInkOver"
    };
    let alpha = |scheme: &str| -> Read<String> {
        let scheme = if inactive {
            format!("{scheme}-inactive")
        } else {
            scheme.to_owned()
        };
        let path = format!("scenes/{scheme}/measured");
        let case = f.case(id, &[&format!("{path}/words0"), &format!("{path}/ground0")])?;
        let read = |key: &str| -> Read<[u8; 4]> {
            let hex = case
                .at("scenes")
                .at(&scheme)
                .at("measured")
                .at(key)
                .at("color")
                .text()
                .ok_or_else(|| format!("{id} has no {key} in {scheme}"))?;
            Ok(channels(hex))
        };
        // The first row's background has a green component and no red.
        let [r, g, _, _] = read("words0")?.map(f64::from);
        let green = f64::from(read("ground0")?[1]);
        let share = if inactive {
            (g - green).abs() / 255.
        } else {
            1. - (g - r) / green
        };
        Ok(crate::paint::hex_byte(share))
    };
    f.add(
        token,
        F::object([
            ("light", text(&format!("#000000{}", alpha("light")?))),
            ("dark", text(&format!("#ffffff{}", alpha("dark")?))),
            ("source", text("measured")),
        ]),
    )?;
    Ok(color(&format!("${token}")))
}

fn sidebar_size(f: &impl Measurements, size: &str) -> Read<F> {
    let id = format!("list.sidebar-{size}-rows");
    let case = f.case(&id, &["parts/rowHeight", "parts/rows"])?;
    let parts = case.at("parts");
    let mut style = F::object([
        ("minHeight", parts.at("rowHeight").clone()),
        (
            "fontSize",
            number(metric(&sample(f, &id, "words1")?, "fontSize")?),
        ),
    ]);
    if size == "small" {
        let row = parts
            .at("rows")
            .items()
            .get(2)
            .ok_or("missing third sidebar row")?;
        let room =
            round((value(row, "height")? - metric(&sample(f, BADGES, "badge1")?, "height")?) / 2.);
        if room != 0. {
            style.put("paddingY", number(room));
        }
    }
    Ok(condition(&[SIDEBAR, &format!("size:{size}")], style))
}

pub(super) fn build(layout: &Layout, f: &impl Measurements) -> Read<F> {
    let mut base = super::super::row(f)?;
    let mut root = base.at("root").clone();
    let [selection, content] = root.at("parts").items() else {
        return Err("missing row content".into());
    };
    let mut selection = selection.clone();
    let mut content = content.clone();
    let mut when = Vec::new();
    let start = layout.places[0].sides(f, false)?.0;
    let inset = metric(&sample(f, "list", "rowInk")?, "x")?;
    for p in &layout.places {
        let shift = metric(&sample(f, p.id, "rowInk")?, "x")? - inset;
        let room = F::object([
            ("minHeight", number(p.row)),
            ("paddingStart", number(start + shift - p.border)),
            ("paddingEnd", number(layout.row_end(f, p)?)),
            ("paddingY", number(4.)),
        ]);
        when.push(condition(&[p.variant], room));
    }
    when.extend([
        sidebar_size(f, "small")?,
        sidebar_size(f, "large")?,
        condition(
            &[SIDEBAR],
            color(&f.color_field("sidebarListInk", "list.sidebar", "rowInk", "color")?),
        ),
    ]);
    for mut entry in root.at("when").items().iter().cloned() {
        let mut tests = entry.at("if").items().to_vec();
        tests.push(text(OUTSIDE));
        entry.put("if", F::List(tests));
        when.push(entry);
    }
    when.extend([
        condition(
            &[SIDEBAR, "selected"],
            color(&f.color_field(
                "sidebarListChosenInk",
                "list.sidebar-one",
                "chosenInk",
                "color",
            )?),
        ),
        condition(&[IN_LIST, "selected", "focused"], color("$onAccent")),
        condition(
            &[
                "variant:inset|plain|bordered",
                "selected",
                "focused",
                "inactive",
            ],
            color("$label"),
        ),
        condition(
            &[SIDEBAR, "selected", "focused", "inactive"],
            color("$sidebarListChosenInkInactive"),
        ),
    ]);
    selection.put("only", words(&["selected", OUTSIDE]));
    let card = values::forms::build(f, "card-row")?;
    when.push(card.at("row").clone());
    let mut inactive = ink_over(f, true)?;
    inactive.put("blendMode", text("plus-darker"));
    content.put(
        "when",
        list([
            card.at("content").clone(),
            condition(
                &["slot:badge"],
                F::object([("grow", number(1.)), ("minWidth", number(0.))]),
            ),
            condition(
                &["slot:background", SIDEBAR, "!selected"],
                ink_over(f, false)?,
            ),
            condition(
                &["slot:background", SIDEBAR, "!selected", "inactive"],
                inactive,
            ),
            condition(
                &[
                    "slot:background",
                    SIDEBAR,
                    "!selected",
                    "inactive",
                    "scheme:dark",
                ],
                F::object([("blendMode", text("plus-lighter"))]),
            ),
        ]),
    );
    let ground = F::object([
        ("name", text("background")),
        ("only", words(&["slot:background"])),
        (
            "style",
            F::object([
                ("position", text("absolute")),
                ("inset", number(0.)),
                ("direction", text("column")),
                ("alignItems", text("stretch")),
            ]),
        ),
        ("slot", text("background")),
        ("stretch", F::Bool(true)),
    ]);
    root.put("when", F::List(when));
    root.put("parts", list([ground, selection, content, badge(f)?]));
    base.put("root", root);
    base.put(
        "hands",
        list([
            card.at("hand").clone(),
            text("size"),
            text("number:in-list=1 if variant:inset|plain|bordered"),
            text("number:in-sidebar=1 if variant:sidebar"),
            text("number:monochrome"),
            text("number:on-accent=1 if selected focused"),
        ]),
    );
    Ok(base)
}
