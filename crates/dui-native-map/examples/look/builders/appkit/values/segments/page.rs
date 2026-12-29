use super::*;
const SIZES: [&str; 3] = ["mini", "small", "large"];
pub(super) fn id(variant: &str, size: &str) -> String {
    let mut id = String::from("page");
    if !variant.is_empty() {
        id.push('.');
        id.push_str(variant);
    }
    if size != "regular" {
        id.push('-');
        id.push_str(size);
    }
    id
}
fn box_style(f: &impl Measurements, variant: &str, size: &str) -> Read<F> {
    let id = id(variant, size);
    let case = f.case(&id, &["geometry/frame", "parts/page"])?;
    let h = value(frame(&case), "height")?;
    let w = value(frame(&case), "width")?;
    let area = sample(f, &id, "area")?;
    let page = case.at("parts").at("page");
    let y = value(&area, "y")?;
    let x = value(&area, "x")?;
    let py = value(page, "y")?;
    let px = value(page, "x")?;
    let mut style = F::object([]);
    for (name, outer, inner) in [
        ("Top", y.floor(), py),
        ("Start", x.floor(), px),
        (
            "Bottom",
            nearest(h - y - value(&area, "height")? - 0.4),
            h - py - value(page, "height")?,
        ),
        (
            "End",
            nearest(w - x - value(&area, "width")? - 0.4),
            w - px - value(page, "width")?,
        ),
    ] {
        style.put(&format!("margin{name}"), number(outer));
        style.put(&format!("padding{name}"), number(round(inner - outer)));
    }
    Ok(style)
}
fn tabs(f: &impl Measurements) -> Read<F> {
    let top = |size| -> Read<F> {
        let track = sample(f, &id("", size), "track")?;
        Ok(number(nearest(
            value(&track, "y")? + value(&track, "height")? / 2. - height(f, size)? / 2.,
        )))
    };
    let style = F::object([
        ("position", text("absolute")),
        ("left", number(0.)),
        ("right", number(0.)),
        ("justifyContent", text("center")),
        ("alignItems", text("center")),
        ("top", top("regular")?),
    ]);
    let mut when = Vec::new();
    for size in SIZES {
        when.push(condition(
            &[&format!("size:{size}")],
            F::object([("top", top(size)?)]),
        ));
    }
    let bottom = sample(f, "page.bottom", "track")?;
    let middle = value(&bottom, "y")? + value(&bottom, "height")? / 2.;
    let width = height(f, "regular")?;
    let below = nearest(value(&geometry(f, "page.bottom")?, "height")? - middle - width / 2.);
    when.push(condition(
        &["variant:bottom"],
        F::object([("top", text("auto")), ("bottom", number(below))]),
    ));
    let length = value(&geometry(f, "page")?, "width")?
        - 2. * value(&sample(f, "page", "trackStart")?, "x")?;
    let mut turns = Vec::new();
    for (side, angle) in [("left", -90.), ("right", 90.)] {
        let id = format!("page.{side}");
        let track = sample(f, &id, "track")?;
        let from = nearest(value(&track, "x")? + value(&track, "width")? / 2. - width / 2.);
        let frame = geometry(f, &id)?;
        let y = nearest(2. * value(&track, "y")? + length - value(&frame, "height")?);
        let (left, right) = if side == "left" {
            (number(from), text("auto"))
        } else {
            (text("auto"), number(value(&frame, "width")? - from - width))
        };
        let flag = format!("variant:{side}");
        when.push(condition(
            &[&flag],
            F::object([
                ("top", number(y)),
                ("bottom", number(0.)),
                ("width", number(width)),
                ("left", left),
                ("right", right),
            ]),
        ));
        turns.push(condition(
            &[&flag],
            F::object([("transform", F::object([("rotate", number(angle))]))]),
        ));
    }
    let bar = F::object([
        ("name", text("bar")),
        ("style", F::object([("shrink", number(0.))])),
        ("when", F::List(turns)),
        ("slot", text("tab-bar")),
    ]);
    Ok(F::object([
        ("name", text("tabs")),
        ("source", text("measured")),
        ("only", words(&["slot:tab-bar"])),
        ("style", style),
        ("when", F::List(when)),
        ("parts", list([bar])),
    ]))
}
pub(super) fn build(f: &impl Measurements) -> Read<F> {
    let line = f.color("tabLine", "page.line", "rim")?;
    let mut when = Vec::new();
    for size in SIZES {
        when.push(condition(
            &[&format!("size:{size}")],
            box_style(f, "", size)?,
        ));
    }
    for variant in ["bottom", "left", "right", "bezel", "line"] {
        when.push(condition(
            &[&format!("variant:{variant}")],
            box_style(f, variant, "regular")?,
        ));
    }
    let fill = f.color("tabBox", "page", "fill")?;
    let radius = glass::build(f, "page-corner")?;
    let rim = f.color("tabRim", "page", "rim")?;
    let inner = f.color("tabRimInner", "page", "rimInner")?;
    let shadow = format!("inset 0px 0px 0px 0.5px {rim}, inset 0px 0px 0px 1px {inner}");
    let style = F::object([
        ("direction", text("column")),
        ("grow", number(1.)),
        ("background", F::Text(fill)),
        ("borderRadius", radius),
        ("boxShadow", F::Text(shadow)),
    ]);
    let style = overlay(style, &box_style(f, "", "regular")?);
    when.push(condition(
        &["variant:bottom", "size:small"],
        box_style(f, "bottom", "small")?,
    ));
    when.push(condition(
        &["variant:line"],
        F::object([
            ("background", text("#00000000")),
            ("borderRadius", number(0.)),
            ("boxShadow", text("none")),
            ("border", number(1.)),
            ("borderColor", F::Text(line)),
            ("padding", number(0.)),
            ("margin", number(0.)),
        ]),
    ));
    let panel = |only: &[&str]| {
        F::object([
            ("name", text("box")),
            ("source", text("measured")),
            ("style", style.clone()),
            ("when", F::List(when.clone())),
            ("slot", text("content")),
            ("only", words(only)),
        ])
    };
    let start = glass::build(f, "beside-sidebar")?;
    let beside = condition(&["slot:sidebar"], F::object([("marginStart", start)]));
    let content = F::object([
        ("name", text("content")),
        ("only", words(&["!slot:tab-bar", "!variant:bezel|line"])),
        (
            "style",
            F::object([("direction", text("column")), ("grow", number(1.))]),
        ),
        ("when", list([beside])),
        ("slot", text("content")),
    ]);
    let fixed = F::object([
        ("position", text("absolute")),
        ("left", number(0.)),
        ("top", number(0.)),
        ("bottom", number(0.)),
        ("zIndex", number(1.)),
    ]);
    let sidebar = F::object([
        ("name", text("sidebar")),
        ("only", words(&["slot:sidebar"])),
        ("style", fixed),
        ("slot", text("sidebar")),
    ]);
    let parts = list([
        panel(&["slot:tab-bar", "!variant:bezel|line"]),
        panel(&["variant:bezel|line"]),
        content,
        tabs(f)?,
        sidebar,
    ]);
    let style = F::object([
        ("position", text("relative")),
        ("direction", text("column")),
        ("width", text("fill")),
        ("height", text("fill")),
        ("color", text("$label")),
    ]);
    let root = F::object([("name", text("page")), ("style", style), ("parts", parts)]);
    let open = list([F::object([
        (
            "if",
            words(&["size:mini|large", "variant:bottom|left|right"]),
        ),
        (
            "what",
            text(
                "The room around the box in this size, which was measured with the tabs at the top",
            ),
        ),
    ])]);
    Ok(F::object([
        ("source", text("tabView")),
        ("open", open),
        ("root", root),
    ]))
}
