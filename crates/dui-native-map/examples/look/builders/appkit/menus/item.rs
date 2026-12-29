use super::*;
fn state(f: &impl Measurements, mixed: bool, top: f64) -> Read<F> {
    let (name, state, draw) = if mixed {
        ("mixed", "mixed", "minus")
    } else {
        ("check", "checked", "check")
    };
    let id = "menu-states";
    let mark = sample(f, id, name)?;
    let glyph = format!("menu-{name}");
    let style = placed(f, &glyph, &mark, shape(&mark, draw, "")?, [0., top])?;
    let aside = value(&image(f, id, 0)?, "x")? - value(&image(f, "menu-icon-state", 0)?, "x")?;
    let mut when = vec![condition(
        &["slot:icon"],
        F::object([("left", number(value(&style, "left")? - aside))]),
    )];
    when.extend(inks(f)?);
    Ok(F::object([
        ("name", text(name)),
        ("source", text("measured")),
        ("only", words(&[state, "!slot:state-icon"])),
        ("glyph", text(&glyph)),
        ("style", style),
        ("when", F::List(when)),
    ]))
}
fn state_image(f: &impl Measurements, side: f64) -> Read<F> {
    let m = image(f, "menu-state-image", 0)?;
    let style = F::object([
        ("position", text("absolute")),
        ("left", m.at("x").clone()),
        ("top", number(value(&m, "y")? - side)),
        ("width", m.at("width").clone()),
        ("height", m.at("height").clone()),
    ]);
    Ok(F::object([
        ("name", text("state-icon")),
        ("source", text("measured")),
        ("only", words(&["slot:state-icon"])),
        ("style", style),
        ("slot", text("state-icon")),
    ]))
}
fn arrow(f: &impl Measurements, side: f64) -> Read<F> {
    let id = "menu-submenu";
    let mark = sample(f, id, "arrow")?;
    let mut style = placed(
        f,
        "menu-arrow",
        &mark,
        shape(&mark, "chevron", "right")?,
        [0., side],
    )?;
    let right = width(f, id)? - value(&style, "left")? - value(&style, "width")?;
    style.assign("left", None);
    style.put("right", number(right));
    Ok(F::object([
        ("name", text("arrow")),
        ("source", text("measured")),
        ("only", words(&["has:submenu"])),
        ("glyph", text("menu-arrow")),
        ("style", style),
        ("when", list(inks(f)?)),
    ]))
}
fn flow() -> F {
    F::object([("grow", number(1.)), ("direction", text("column"))])
}
fn titles(f: &impl Measurements) -> Read<F> {
    let item = title(f, "menu-subtitle", 0)?;
    let second = item
        .at("runs")
        .items()
        .get(1)
        .ok_or("missing second menu title run")?;
    let height =
        value(item.at("frame"), "height")? - value(title(f, MENU, 0)?.at("frame"), "height")?;
    let style = F::object([
        ("fontSize", second.at("font").at("pointSize").clone()),
        ("lineHeight", number(height)),
        ("color", token(second)?),
    ]);
    let subtitle = F::object([
        ("name", text("subtitle")),
        ("only", words(&["slot:subtitle"])),
        ("style", style),
        ("when", list(inks(f)?)),
        ("slot", text("subtitle")),
    ]);
    Ok(F::object([
        ("name", text("words")),
        ("only", words(&["slot:label"])),
        ("style", flow()),
        ("parts", list([label("label", F::object([])), subtitle])),
    ]))
}
fn open() -> F {
    let gap = |key, what| F::object([("if", words(&[key])), ("what", what)]);
    list([
        gap("checked", note("The check mark")),
        gap("has:submenu", note("The arrow")),
        gap(
            "slot:state-icon",
            text(
                "The size of the image, which moves the words; it is drawn as large as the check mark of AppKit",
            ),
        ),
        gap(
            "slot:shortcut",
            text("The font of the keys, which AppKit keeps for itself; the system font is drawn"),
        ),
        gap(
            "slot:shortcut-modifiers",
            text(
                "The column of the keys, which is as wide as the widest key of the menu; a row knows only its own",
            ),
        ),
    ])
}
pub(super) fn build(f: &impl Measurements) -> Read<F> {
    let at = shortcuts::Along::read(f)?;
    let height = pitch(f)?;
    let header = title(f, "menu-header", 0)?;
    let icon = image(f, "menu-icon", 0)?;
    let side = inset(f)?;
    let from = |plus| {
        F::object([
            ("times", text("indentation")),
            ("by", number(at.level)),
            ("plus", number(plus)),
        ])
    };
    let style = F::object([
        ("position", text("relative")),
        ("alignItems", text("center")),
        ("width", text("fill")),
        ("height", number(height)),
        ("paddingStart", from(at.start)),
        ("paddingEnd", number(at.start)),
        ("whiteSpace", text("nowrap")),
        ("textWidthRounding", text("whole")),
    ]);
    let subtitle = height + value(&geometry(f, "menu-subtitle")?, "height")?
        - value(&geometry(f, MENU)?, "height")?;
    let font = header.at("font");
    let top = 2. * (value(header.at("frame"), "y")? - side) + value(header.at("frame"), "height")?
        - height;
    let pad = |n| F::object([("paddingEnd", number(n))]);
    let mut when = vec![
        condition(
            &["has:state-column"],
            F::object([("paddingStart", from(at.column))]),
        ),
        condition(
            &["slot:subtitle"],
            F::object([("height", number(subtitle))]),
        ),
        condition(&["slot:shortcut"], pad(at.key_end)),
        condition(&["slot:badge"], pad(at.badge_end)),
        condition(&["has:submenu|submenu-column"], pad(at.submenu)),
        condition(
            &["variant:section-header"],
            F::object([
                ("fontSize", font.at("pointSize").clone()),
                ("fontWeight", font.at("weight").clone()),
                ("color", token(&header)?),
                ("paddingTop", number(top)),
            ]),
        ),
        condition(
            &["slot:content"],
            F::object([
                ("height", text("auto")),
                ("paddingStart", number(0.)),
                ("paddingEnd", number(0.)),
            ]),
        ),
    ];
    when.extend(inks(f)?);
    let corner = sample(f, HIGHLIGHT, "highlightCorner")?
        .number()
        .ok_or("missing highlight radius")?;
    let fill = F::object([
        ("position", text("absolute")),
        ("left", number(side)),
        ("right", number(side)),
        ("top", number(0.)),
        ("bottom", number(0.)),
        (
            "background",
            F::Text(f.color("menuChosen", HIGHLIGHT, "highlightFill")?),
        ),
        ("borderRadius", number(round(corner))),
    ]);
    let highlight = F::object([
        ("name", text("highlight")),
        ("source", text("measured")),
        ("only", words(&CHOSEN)),
        ("style", fill),
    ]);
    let margin = value(title(f, "menu-icon", 0)?.at("frame"), "x")?
        - value(&icon, "x")?
        - value(&icon, "width")?;
    let size = F::object([
        ("width", icon.at("width").clone()),
        ("height", icon.at("height").clone()),
        ("marginEnd", number(margin)),
    ]);
    let icon = F::object([
        ("name", text("icon")),
        ("only", words(&["slot:icon"])),
        ("style", size),
        ("slot", text("icon")),
    ]);
    let content = F::object([
        ("name", text("content")),
        ("only", words(&["slot:content"])),
        ("style", flow()),
        ("slot", text("content")),
    ]);
    let mut parts = vec![
        highlight,
        state(f, false, side)?,
        state(f, true, side + height)?,
        state_image(f, side)?,
        icon,
        titles(f)?,
        content,
    ];
    parts.extend(at.keys(f)?);
    parts.extend([at.badge(f)?, arrow(f, side)?]);
    let root = F::object([
        ("name", text("item")),
        ("source", text("measured")),
        ("style", style),
        ("when", F::List(when)),
        ("parts", F::List(parts)),
    ]);
    Ok(F::object([
        ("source", text("menuItem")),
        ("defaults", F::object([("indentation", number(0.))])),
        ("open", open()),
        ("root", root),
    ]))
}
