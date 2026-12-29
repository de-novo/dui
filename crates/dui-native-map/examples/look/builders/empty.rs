use super::*;

fn find<'a>(case: &'a F, id: &str, word: &str) -> Read<&'a F> {
    case.at("parts")
        .at("labels")
        .items()
        .iter()
        .find(|one| one.string("text") == Some(word))
        .ok_or_else(|| format!("{id} has no label {word}"))
}
fn end(frame: &F) -> Read<f64> {
    Ok(value(frame, "y")? + value(frame, "height")?)
}
fn gap(case: &F, label: &F) -> Read<F> {
    let picture = case
        .at("parts")
        .at("pictures")
        .items()
        .first()
        .ok_or("missing empty-state picture")?;
    Ok(number(round(
        value(label.at("frame"), "y")? - end(picture)?,
    )))
}

fn font(f: &impl Measurements, style: &mut F, token: &str, word: &F) -> Read<()> {
    let font = word.at("font");
    style.put("fontSize", font.at("pointSize").clone());
    style.put(
        "fontWeight",
        weight(font.string("drawn").unwrap_or_default())?,
    );
    style.put("color", text(&f.ink(token, word.at("color"))?));
    style.put("lineHeight", word.at("frame").at("height").clone());
    Ok(())
}
pub(super) fn empty(f: &impl Measurements) -> Read<F> {
    let id = "empty-state";
    let actions = "empty-state.actions";
    let loading = "empty-state.loading";
    let case = f.case(id, &["parts/labels", "parts/pictures"])?;
    let buttons = f.case(actions, &["parts/labels"])?;
    let busy = f.case(loading, &["parts/labels", "parts/pictures"])?;
    let title = find(&case, id, "Nothing")?;
    let message = find(&case, id, "Try again")?;
    let retry = find(&buttons, actions, "Retry")?.at("frame");
    let close = find(&buttons, actions, "Close")?.at("frame");
    let above = find(&buttons, actions, "Try again")?.at("frame");
    let waiting = find(&busy, loading, "Loading…")?;
    let button = value(
        frame(&f.case("button.plain-medium", &["geometry/frame"])?),
        "height",
    )?;
    let inset = (button - value(retry, "height")?) / 2.;
    let icon = slot(
        "icon",
        F::object([
            ("marginBottom", gap(&case, title)?),
            ("color", text(&f.color("emptyIcon", id, "icon")?)),
        ]),
    );
    let ring = F::object([
        ("name", text("ring")),
        ("only", words(&["variant:loading"])),
        ("style", F::object([("marginBottom", gap(&busy, waiting)?)])),
        (
            "use",
            F::object([("kind", text("progress-ring")), ("size", text("loading"))]),
        ),
    ]);
    let mut heading = F::object([]);
    font(f, &mut heading, "emptyTitle", title)?;
    let mut detail = F::object([(
        "marginTop",
        number(round(
            value(message.at("frame"), "y")? - end(title.at("frame"))?,
        )),
    )]);
    font(f, &mut detail, "emptyText", message)?;
    let mut support = slot("supporting-text", detail);
    support.put(
        "when",
        list([condition(
            &["variant:loading"],
            F::object([("marginTop", number(0.))]),
        )]),
    );
    let y = value(retry, "y")?;
    let style = F::object([
        ("direction", text("column")),
        ("alignItems", text("center")),
        ("marginTop", number(round(y - inset - end(above)?))),
        ("marginBottom", number(-inset)),
        ("gap", number(round(value(close, "y")? - y - button))),
    ]);
    let actions = F::object([
        ("name", text("actions")),
        ("only", words(&["slot:actions"])),
        ("style", style),
        ("slot", text("actions")),
    ]);
    let parts = list([
        icon,
        ring,
        label("label", heading.clone()),
        label("content", heading),
        support,
        actions,
    ]);
    let style = F::object([
        ("direction", text("column")),
        ("alignItems", text("center")),
        ("justifyContent", text("center")),
        ("width", text("fill")),
        ("height", text("fill")),
        ("textAlign", text("center")),
    ]);
    let open = list([F::object([
        ("if", words(&["slot:icon"])),
        (
            "what",
            text(
                "A symbol without a size of its own is as large as UIKit's preferred symbol configuration says; the app's picture keeps its size",
            ),
        ),
    ])]);
    Ok(F::object([
        ("source", text("empty")),
        ("open", open),
        (
            "root",
            F::object([
                ("name", text("view")),
                ("source", text("measured")),
                ("style", style),
                ("parts", parts),
            ]),
        ),
    ]))
}
