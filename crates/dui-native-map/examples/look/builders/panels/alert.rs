//! The stacked and side-by-side versions share label geometry, buttons and glass.
use super::*;
use bubble::{CORNER, POINTS, SHADOW, Side, glass};
const WHOLE: &str = "alert";
const MANY: &str = "alert-many";
const TITLE: &str = "alert-title";
const ASKED: &str = "confirmation-dialog";
const TWO: &[&str] = &["more:actions=1", "!more:actions=2"];
const ANCHOR: &[&str] = &["has:anchored"];

fn word(f: &impl Measurements, id: &str, name: &str) -> Read<F> {
    let case = f.labeled_case(id, &[], &[name])?;
    case.at("parts")
        .at("labels")
        .items()
        .iter()
        .find(|label| label.string("text") == Some(name))
        .cloned()
        .ok_or_else(|| format!("{id} has no label {name}"))
}
fn font(label: &F) -> Read<F> {
    let face = label.at("font");
    Ok(F::object([
        ("fontSize", face.at("pointSize").clone()),
        (
            "fontWeight",
            weight(face.string("drawn").unwrap_or("undefined"))?,
        ),
    ]))
}
fn middle(label: &F) -> Read<f64> {
    let rect = label.at("frame");
    Ok(value(rect, "y")? + value(rect, "height")? / 2.)
}
fn end(label: &F) -> Read<f64> {
    let rect = label.at("frame");
    Ok(value(rect, "y")? + value(rect, "height")?)
}
struct Rows {
    height: f64,
    side: f64,
    gap: f64,
}
impl Rows {
    fn read(f: &impl Measurements) -> Read<Self> {
        let one = middle(&word(f, MANY, "One")?)?;
        let two = middle(&word(f, MANY, "Two")?)?;
        let data = f.case(
            MANY,
            &["scenes/light/measured/button", "scenes/light/measured/tall"],
        )?;
        let side = round(value(probe(&data, MANY, "button")?, "x")?);
        let height = round(value(probe(&data, MANY, "tall")?, "height")?);
        Ok(Self {
            height,
            side,
            gap: round(two - one - height),
        })
    }
    fn top(&self, f: &impl Measurements, id: &str) -> Read<f64> {
        Ok(round(middle(&word(f, id, "OK")?)? - self.height / 2.))
    }
}
fn seen(case: &F, scheme: &str, name: &str) -> Read<[f64; 3]> {
    let hex = case
        .at("scenes")
        .at(scheme)
        .at("measured")
        .string(name)
        .ok_or("Cannot read properties of undefined (reading 'slice')")?;
    let [r, g, b, _] = channels(hex);
    Ok([r, g, b].map(f64::from))
}
fn fill(f: &impl Measurements) -> Read<F> {
    let case = f.case(WHOLE, &["scenes/light/measured", "scenes/dark/measured"])?;
    let over = |scheme: &str, base: f64, hex: &str| -> Read<F> {
        let alpha = crate::marks::opacity(
            [base; 3],
            seen(&case, scheme, "button")?,
            seen(&case, scheme, "surface")?,
        );
        Ok(text(&format!("{hex}{}", crate::marks::byte(255. * alpha))))
    };
    f.add(
        "alertButton",
        F::object([
            ("light", over("light", 0., "#000000")?),
            ("dark", over("dark", 255., "#ffffff")?),
            ("source", text("measured")),
        ]),
    )?;
    Ok(text("$alertButton"))
}

pub(super) fn action(f: &impl Measurements) -> Read<F> {
    let h = Rows::read(f)?.height;
    let mut style = extend(
        F::object([
            ("alignItems", text("center")),
            ("justifyContent", text("center")),
            ("width", text("fill")),
            ("minWidth", number(0.)),
            ("shrink", number(1.)),
            ("height", number(h)),
        ]),
        corners(h / 2., h / 2.),
    );
    style.put("whiteSpace", text("nowrap"));
    style.put("background", fill(f)?);
    style.put("color", text("$label"));
    let style = extend(style, font(&word(f, WHOLE, "OK")?)?);
    let color =
        |token, id, name| -> Read<F> { Ok(F::object([("color", apart(f, token, id, name)?)])) };
    let delete = color("alertDestructive", "alert-destructive", "words.delete")?;
    let id = "alert-preferred";
    let mut preferred = font(&word(f, id, "OK")?)?;
    preferred.put(
        "background",
        text(&f.panel_tint("alertPreferredFill", id, "preferred")?),
    );
    preferred.put("color", apart(f, "alertPreferred", id, "words.ok")?);
    let off = "alert-preferred-disabled";
    let when = list([
        condition(&["variant:destructive"], delete),
        condition(&["variant:preferred"], preferred),
        condition(
            &["disabled"],
            color("alertActionDisabled", "alert-disabled", "words.cancel")?,
        ),
        condition(
            &["variant:destructive", "disabled"],
            color("alertDestructiveDisabled", "alert-disabled", "words.delete")?,
        ),
        condition(
            &["variant:preferred", "disabled"],
            F::object([
                (
                    "background",
                    text(&f.panel_color(
                        "alertPreferredFillDisabled",
                        off,
                        "preferred",
                        None,
                        true,
                    )?),
                ),
                (
                    "color",
                    apart(f, "alertPreferredDisabled", off, "words.ok")?,
                ),
            ]),
        ),
    ]);
    let parts = list([
        label("label", F::object([])),
        label("content", F::object([])),
    ]);
    Ok(F::object([
        ("source", text("alert")),
        (
            "root",
            F::object([
                ("name", text("action")),
                ("source", text("measured")),
                ("style", style),
                ("when", when),
                ("parts", parts),
            ]),
        ),
    ]))
}

fn panel(f: &impl Measurements, beside: bool) -> Read<F> {
    let case = f.case(WHOLE, &["geometry/frame"])?;
    let width = value(frame(&case), "width")?;
    let height = value(frame(&case), "height")?;
    let title = word(f, WHOLE, "Title")?;
    let message = word(f, WHOLE, "Message")?;
    let rows = Rows::read(f)?;
    let first = rows.top(f, WHOLE)?;
    let alone = word(f, TITLE, "Title")?;
    let rect = title.at("frame");
    let mut style = extend(
        F::object([
            ("position", text("relative")),
            ("direction", text("column")),
            ("width", number(width)),
        ]),
        corners(CORNER, CORNER),
    );
    style.put("overflow", text("hidden"));
    style.put("color", text("$label"));
    style.put("paddingTop", rect.at("y").clone());
    style.put("paddingBottom", number(round(height - first - rows.height)));
    style.put("background", glass(f)?);
    style.put(
        "boxShadow",
        text(&format!(
            "{}, 0px 8px 32px 0px #00000019",
            rim(f, "alertRim", WHOLE, "rim")?
        )),
    );
    let mut when = Vec::new();
    if !beside {
        let asked = f.case(ASKED, &["geometry/frame"])?;
        let shadow = format!("{}, {SHADOW}", rim(f, "questionRim", ASKED, "rim")?);
        when.push(condition(
            ANCHOR,
            F::object([
                ("width", frame(&asked).at("width").clone()),
                ("boxShadow", text(&shadow)),
            ]),
        ));
    }
    let styled = |label: &F, token: &str, name: &str| -> Read<F> {
        let mut style = font(label)?;
        style.put("lineHeight", label.at("frame").at("height").clone());
        style.put("color", apart(f, token, WHOLE, name)?);
        Ok(style)
    };
    let heading = styled(&title, "alertTitle", "words.title")?;
    let mut centered = font(&alone)?;
    centered.put("justifyContent", text("center"));
    centered.put("textAlign", text("center"));
    let title_part = F::object([
        ("name", text("title")),
        ("style", heading),
        ("when", list([condition(&["!slot:text|content"], centered)])),
        ("slot", text("title")),
    ]);
    let margin = number(round(value(message.at("frame"), "y")? - end(&title)?));
    let mut body = styled(&message, "alertMessage", "words.message")?;
    body.put("marginTop", margin.clone());
    let mut body = F::object([("name", text("text")), ("style", body)]);
    if !beside {
        body.put(
            "when",
            list([condition(
                ANCHOR,
                F::object([(
                    "color",
                    apart(f, "questionMessage", ASKED, "words.message")?,
                )]),
            )]),
        );
    }
    body.put("slot", text("text"));
    let content = slot(
        "content",
        F::object([("direction", text("column")), ("marginTop", margin)]),
    );
    let head = F::object([
        ("name", text("head")),
        ("only", words(&["slot:title|text|content"])),
        (
            "style",
            F::object([
                ("direction", text("column")),
                ("marginStart", rect.at("x").clone()),
                (
                    "marginEnd",
                    number(round(width - value(rect, "x")? - value(rect, "width")?)),
                ),
            ]),
        ),
        ("parts", list([title_part, body, content])),
    ]);
    let action_style = F::object([
        ("direction", text("column")),
        (
            "marginTop",
            number(round(rows.top(f, TITLE)? - end(&alone)?)),
        ),
        ("marginX", number(rows.side)),
        ("gap", number(rows.gap)),
    ]);
    let mut changes = vec![condition(
        &["slot:text|content"],
        F::object([("marginTop", number(round(first - end(&message)?)))]),
    )];
    if beside {
        changes.push(condition(TWO, F::object([("direction", text("row"))])));
    }
    let actions = F::object([
        ("name", text("actions")),
        ("only", words(&["slot:actions"])),
        ("style", action_style),
        ("when", F::List(changes)),
        ("slot", text("actions")),
    ]);
    Ok(F::object([
        ("name", text("surface")),
        ("style", style),
        ("when", F::List(when)),
        ("parts", list([head, actions])),
    ]))
}

pub(super) fn over(f: &impl Measurements, beside: bool) -> Read<F> {
    let data = f.case(
        "sheet-swiftui-medium",
        &["scenes/light/measured/scrim", "scenes/dark/measured/scrim"],
    )?;
    let veil = |scheme| -> Read<F> {
        Ok(text(&format!(
            "#000000{}",
            crate::marks::byte(255. - seen(&data, scheme, "scrim")?[0])
        )))
    };
    f.add(
        "sheetScrim",
        F::object([
            ("light", veil("light")?),
            ("dark", veil("dark")?),
            ("source", text("measured")),
        ]),
    )?;
    let scrim = F::object([
        ("name", text("scrim")),
        ("only", words(&["!has:anchored"])),
        (
            "style",
            F::object([
                ("position", text("fixed")),
                ("left", number(0.)),
                ("top", number(0.)),
                ("right", number(0.)),
                ("bottom", number(0.)),
                ("background", text("$sheetScrim")),
            ]),
        ),
    ]);
    let mut parts = vec![scrim, panel(f, beside)?];
    let mut when = Vec::new();
    let limit = if beside {
        gap(
            TWO,
            "Two actions of which one is too wide for its half: iOS puts them under each other, with the one that cancels last",
        )
    } else {
        parts.push(Side::Bottom.pointer(f, glass(f)?, ANCHOR)?);
        when.push(condition(
            ANCHOR,
            F::object([("marginBottom", number(POINTS))]),
        ));
        gap(
            ANCHOR,
            "The shadow of a bubble of another size: iOS draws the same one next to each",
        )
    };
    let open = list([
        gap(
            &[],
            "How far the glass of the panel blurs what is behind it: the pictures have an even page there",
        ),
        limit,
    ]);
    let root = F::object([
        ("name", text("alert")),
        ("source", text("measured")),
        ("style", F::object([("position", text("relative"))])),
        ("when", F::List(when)),
        ("parts", F::List(parts)),
    ]);
    Ok(F::object([
        ("source", text("alert")),
        ("open", open),
        ("root", root),
    ]))
}
