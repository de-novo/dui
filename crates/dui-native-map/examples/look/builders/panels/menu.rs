//! Menu rows share state and icon columns. Section headings use the space left
//! after subtracting complete rows and separators from the measured panel.
use super::*;
use bubble::CORNER;
const PLAIN: &str = "menu-plain";
const SECTIONS: &str = "menu-sections";
const ITEMS: &str = "menu-items";
const STATES: &str = "has:state-column";
const ICONS: &str = "has:icon-column";
const ABOVE: f64 = 10.;
const ROOM: f64 = 10.;
const TITLE: f64 = 20.;
const SUBTITLE: f64 = 18.;
const HEIGHT: f64 = TITLE + 2. * (1. + ROOM);
const HEADING: &str = "variant:section-header|title";

fn menu(root: F, what: &str, when: &[&str]) -> F {
    F::object([
        ("source", text("menu")),
        ("open", list([gap(when, what)])),
        ("root", root),
    ])
}

pub(super) fn panel(f: &impl Measurements) -> Read<F> {
    let mut style = extend(
        F::object([
            ("position", text("relative")),
            ("direction", text("column")),
            ("width", number(dimension(f, PLAIN, "width")?)),
            ("paddingTop", number(ABOVE)),
            ("paddingBottom", number(ABOVE)),
        ]),
        corners(CORNER, CORNER),
    );
    style.put("overflow", text("hidden"));
    style.put(
        "background",
        text(&f.panel_color("menuSurface", PLAIN, "surface", None, false)?),
    );
    style.put("color", apart(f, "menuInk", PLAIN, "words.label")?);
    style.put(
        "boxShadow",
        text(&format!(
            "{}, 0px 8px 32px 0px #00000018",
            rim(f, "menuRim", PLAIN, "rim")?
        )),
    );
    let items = F::object([
        ("name", text("items")),
        ("style", column()),
        ("slot", text("content")),
    ]);
    Ok(menu(
        F::object([
            ("name", text("menu")),
            ("source", text("measured")),
            ("style", style),
            ("parts", list([items])),
        ]),
        "What shines through the glass; it is drawn as over a plain page",
        &[],
    ))
}

struct Line {
    left: F,
    right: F,
    style: F,
}
fn across(f: &impl Measurements) -> Read<Line> {
    let m = sample(f, SECTIONS, "line")?;
    let left = n(&m, "x")?;
    let right = round(dimension(f, SECTIONS, "width")? - left - n(&m, "width")?);
    let color = f.panel_color("menuLine", SECTIONS, "line", Some("color"), false)?;
    Ok(Line {
        left: number(left),
        right: number(right),
        style: F::object([("height", number(1.)), ("background", text(&color))]),
    })
}

pub(super) fn separator(f: &impl Measurements) -> Read<F> {
    let line = across(f)?;
    let style = F::object([
        ("direction", text("column")),
        ("width", text("fill")),
        ("paddingTop", number(10.)),
        ("paddingBottom", number(10.)),
        ("paddingStart", line.left),
        ("paddingEnd", line.right),
    ]);
    let part = F::object([
        ("name", text("line")),
        ("source", text("measured")),
        ("style", line.style),
    ]);
    Ok(F::object([
        ("source", text("menu")),
        (
            "root",
            F::object([
                ("name", text("room")),
                ("style", style),
                ("parts", list([part])),
            ]),
        ),
    ]))
}

fn heading(f: &impl Measurements, id: &str, key: &str, count: f64, separator: f64) -> Read<F> {
    let height = dimension(f, id, "height")? - 2. * ABOVE - count * HEIGHT - separator;
    let mark = sample(f, id, key)?;
    let top = round(n(&mark, "y")? + n(&mark, "height")? / 2. - ABOVE - SUBTITLE / 2.);
    Ok(F::object([
        ("paddingTop", number(top)),
        ("paddingBottom", number(round(height - SUBTITLE - top))),
    ]))
}
fn variants(f: &impl Measurements) -> Read<F> {
    let start = |at| F::object([("paddingStart", number(at))]);
    let header = apart(f, "menuHeader", SECTIONS, "words.header")?;
    let title = heading(f, "menu-titled", "words.title", 2., 0.)?;
    let mut section = heading(f, SECTIONS, "words.header", 3., 21.)?;
    section.put("fontWeight", number(600.));
    section.put("paddingStart", number(27.33));
    let ink = |state: &str, token: &str, name: &str| -> Read<F> {
        Ok(condition(
            &[state],
            F::object([("color", apart(f, token, ITEMS, name)?)]),
        ))
    };
    Ok(list([
        condition(&[STATES], start(43.)),
        condition(&[ICONS], start(64.)),
        condition(&[STATES, ICONS], start(79.)),
        condition(
            &[HEADING],
            F::object([
                ("minHeight", number(0.)),
                ("fontSize", number(13.)),
                ("color", header),
            ]),
        ),
        condition(&["variant:title"], title),
        condition(&["variant:section-header"], section),
        ink(
            "variant:destructive",
            "menuDestructive",
            "words.destructive",
        )?,
        ink("disabled", "menuOff", "words.disabled")?,
    ]))
}

fn mark(f: &impl Measurements, key: &str, draw: &str) -> Read<(f64, F)> {
    let m = sample(f, ITEMS, key)?;
    let x = n(&m, "x")?;

    let width = n(&m, "width")?;
    let height = n(&m, "height")?;
    let shape = shape(&m, draw)?;
    f.glyph(&format!("menu-{key}"), shape)?;
    let mut style = F::object([("position", text("absolute"))]);
    if key != "arrow" {
        style.put("left", number(x));
    }
    style.put("top", text("50%"));
    style.put("width", number(width));
    style.put("height", number(height));
    style.put("marginTop", number(round(-height / 2.)));
    Ok((x, style))
}
fn state_mark(f: &impl Measurements, key: &str, draw: &str, only: &str) -> Read<F> {
    let name = text(&format!("menu-{key}"));
    Ok(F::object([
        ("name", name.clone()),
        ("glyph", name),
        ("style", mark(f, key, draw)?.1),
        ("only", words(&[only])),
    ]))
}
fn icon() -> F {
    let style = F::object([
        ("position", text("absolute")),
        ("left", number(40.)),
        ("top", text("50%")),
        ("width", number(0.)),
        ("height", number(0.)),
        ("alignItems", text("center")),
        ("justifyContent", text("center")),
    ]);
    F::object([
        ("name", text("icon")),
        ("only", words(&["slot:icon"])),
        ("style", style),
        (
            "when",
            list([condition(&[STATES], F::object([("left", number(55.))]))]),
        ),
        ("slot", text("icon")),
    ])
}
fn labels(f: &impl Measurements) -> Read<F> {
    let line = |height, around| {
        F::object([
            ("lineHeight", number(height)),
            ("paddingTop", number(around)),
            ("paddingBottom", number(around)),
        ])
    };
    let label = |key: &str, style| {
        F::object([
            ("name", text(key)),
            ("only", words(&[&format!("slot:{key}")])),
            ("slot", text(key)),
            ("style", style),
        ])
    };
    let mut title = label("label", line(TITLE, 1.));
    title.put("when", list([condition(&[HEADING], line(SUBTITLE, 0.))]));
    let subtitle = label(
        "subtitle",
        F::object([
            ("fontSize", number(13.)),
            ("lineHeight", number(SUBTITLE)),
            ("color", apart(f, "menuSecond", ITEMS, "words.subtitle")?),
        ]),
    );
    Ok(F::object([
        ("name", text("words")),
        (
            "style",
            F::object([
                ("direction", text("column")),
                ("grow", number(1.)),
                ("shrink", number(1.)),
                ("minWidth", number(0.)),
            ]),
        ),
        ("parts", list([title, subtitle])),
    ]))
}

pub(super) fn item(f: &impl Measurements) -> Read<F> {
    let (left, mut arrow) = mark(f, "arrow", "sideChevron")?;
    let line = across(f)?;
    let style = F::object([
        ("position", text("relative")),
        ("width", text("fill")),
        ("minHeight", number(HEIGHT)),
        ("paddingTop", number(ROOM)),
        ("paddingBottom", number(ROOM)),
        ("paddingStart", number(28.)),
        ("paddingEnd", number(28.)),
    ]);
    let when = variants(f)?;
    let check = state_mark(f, "check", "check", "checked")?;
    let mixed = state_mark(f, "mixed", "minus", "mixed")?;
    let labels = labels(f)?;
    arrow.put(
        "right",
        number(round(
            dimension(f, ITEMS, "width")? - left - value(&arrow, "width")?,
        )),
    );
    let submenu = F::object([
        ("name", text("arrow")),
        ("glyph", text("menu-arrow")),
        ("only", words(&["has:submenu"])),
        ("style", arrow),
    ]);
    let top = round(n(&sample(f, "menu-headers", "line")?, "y")? - ABOVE);
    let bar = extend(
        F::object([
            ("position", text("absolute")),
            ("left", line.left),
            ("right", line.right),
            ("top", number(top)),
        ]),
        line.style,
    );
    let rule = F::object([
        ("name", text("line")),
        ("only", words(&["variant:title", "has:line"])),
        ("style", bar),
    ]);
    let parts = list([check, mixed, icon(), labels, submenu, rule]);
    Ok(menu(
        F::object([
            ("name", text("item")),
            ("source", text("measured")),
            ("style", style),
            ("when", when),
            ("parts", parts),
        ]),
        "A row while it is touched: nothing touches the simulated screen",
        &["pressed"],
    ))
}

pub(super) fn edit(f: &impl Measurements) -> Read<F> {
    let id = "edit-menu";
    let height = dimension(f, id, "height")?;
    let line = sample(f, id, "line")?;
    let style = F::object([
        ("alignItems", text("center")),
        ("height", number(height)),
        ("borderRadius", number(height / 2.)),
        ("paddingStart", number(5.)),
        ("paddingEnd", number(4.)),
        (
            "background",
            paint(f, "editMenuSurface", id, "surface", None)?,
        ),
        ("color", apart(f, "editMenuInk", id, "words.label")?),
        (
            "boxShadow",
            text(&format!(
                "{}, 0px 8px 32px 0px #00000018",
                rim(f, "editMenuRim", id, "rim")?
            )),
        ),
    ]);
    let separator = F::object([
        ("name", text("line")),
        ("only", words(&["!first"])),
        (
            "style",
            F::object([
                ("width", number(n(&line, "width")?)),
                ("height", number(n(&line, "height")?)),
                (
                    "background",
                    paint(f, "editMenuLine", id, "line", Some("color"))?,
                ),
            ]),
        ),
    ]);
    let word = F::object([
        ("name", text("word")),
        (
            "style",
            F::object([
                ("alignItems", text("center")),
                ("paddingStart", number(15.)),
                ("paddingEnd", number(16.)),
                ("paddingBottom", number(1.33)),
                ("fontSize", number(15.)),
                ("whiteSpace", text("nowrap")),
            ]),
        ),
        ("slot", text("item")),
    ]);
    let item = F::object([
        ("name", text("item")),
        (
            "style",
            F::object([("alignItems", text("center")), ("height", number(height))]),
        ),
        ("repeat", text("slot:content")),
        ("parts", list([separator, word])),
    ]);
    let open = list([
        gap(
            &[],
            "What shines through the glass; it is drawn as over a plain page",
        ),
        gap(
            &[],
            "A menu with more words than the screen is wide, which shows them page by page behind an arrow",
        ),
    ]);
    Ok(F::object([
        ("source", text("editMenu")),
        ("open", open),
        (
            "root",
            F::object([
                ("name", text("bar")),
                ("source", text("measured")),
                ("style", style),
                ("parts", list([item])),
            ]),
        ),
    ]))
}
