//! The bar of UIFindInteraction over a text: a button that ends the search, the field on glass
//! with its magnifier, and the arrows to the words before and after.
use super::*;

const BAR: &str = "find-bar";
/// The place of the field in the bar, as its view answers: the glass covers all of it.
const FIELD: Rect = Rect {
    x: 76.,
    y: 4.,
    width: 332.5,
    height: 36.,
};

/// The magnifier with all of its handle, whose end is read apart from the arrow above it.
fn magnifier(f: &Facts) -> Read<F> {
    let lens = f.probe(BAR, "magnifier")?;
    let width = round(f.place(BAR, "handle")?.right() - lens.n("x")?);
    Ok(obj! { _: lens, width: width })
}
/// A mark of the bar at its place, in the color it has there. `edge` is the side of the bar it
/// keeps its distance to.
fn shown(
    f: &Facts,
    name: &str,
    m: &F,
    shape: F,
    from: Rect,
    color: &str,
    edge: Option<f64>,
) -> Read<F> {
    let part = placed(f, &format!("find-{name}"), m, shape, from)?;
    let own = part.at("style");
    let right = match edge {
        Some(edge) => Some(round(edge - m.rect()?.right())),
        None => None,
    };
    let left = if edge.is_none() {
        own.field("left")
    } else {
        None
    };
    let style = obj! { left: left, right: right, _: without(own, &["left"]), color: color };
    Ok(obj! { _: part, style: style })
}

fn field(f: &Facts) -> Read<F> {
    let place = label(f, BAR, "Find")?;
    let dark = f.color_of("findMark", BAR, "magnifier")?;
    let words = obj! {
        whiteSpace: "nowrap", lineHeight: place.frame.height,
        marginTop: round(2. * (place.frame.y - FIELD.y) + place.frame.height - FIELD.height),
    };
    let style = obj! {
        position: "absolute", left: FIELD.x, right: round(f.frame(BAR)?.width - FIELD.right()), top: FIELD.y, height: FIELD.height,
        borderRadius: FIELD.height / 2., alignItems: "center", paddingStart: round(place.frame.x - FIELD.x),
        background: f.color_of("findField", BAR, "field")?,
        _: glass_edge(f, "findLight", &colors(f, BAR, "top")?, &colors(f, BAR, "field")?)?,
    };
    let (lens, menu) = (magnifier(f)?, f.probe(BAR, "menu")?);
    let (clear, cross) = (f.probe(BAR, "clear")?, f.probe(BAR, "cross")?);
    let end = Some(FIELD.right());
    let parts = [
        shown(
            f,
            "magnifier",
            &lens,
            mark(&lens, "magnifier", "")?,
            FIELD,
            &dark,
            None,
        )?,
        shown(
            f,
            "menu",
            &menu,
            mark(&menu, "chevron", "down")?,
            FIELD,
            &dark,
            None,
        )?,
        obj! { name: "text", style: obj! { _: words, _: place.font()?, color: "$label" }, slot: "text" },
        obj! { name: "placeholder", only: ["!slot:text"], style: obj! { _: words, _: place.typed(f, "findPlaceholder")? }, text: "Find" },
        shown(
            f,
            "clear",
            &clear,
            mark(&clear, "disc", "")?,
            FIELD,
            &f.color_of("findClear", BAR, "clear")?,
            end,
        )?,
        shown(
            f,
            "cross",
            &cross,
            mark(&cross, "cross", "")?,
            FIELD,
            "$findField",
            end,
        )?,
    ];
    Ok(obj! { name: "field", style: style, parts: parts })
}

pub(super) fn find_bar(f: &Facts) -> Read<F> {
    let width = f.frame(BAR)?.width;
    let done = label(f, BAR, "Done")?;
    let edge = f.place(BAR, "lineStart")?;
    let step = |name: &str, direction: &str| {
        let m = f.probe(BAR, name)?;
        let color = tinted_of(f, "findStep", BAR, name)?;
        shown(
            f,
            name,
            &m,
            mark(&m, "chevron", direction)?,
            Rect::ZERO,
            &color,
            Some(width),
        )
    };
    let first = obj! {
        position: "absolute", left: done.frame.x, top: done.frame.y, lineHeight: done.frame.height, whiteSpace: "nowrap",
        _: done.font()?, color: done.ink_by(f, "findDone", Some("accentColor"))?,
    };
    let last = obj! { position: "absolute", left: 0, right: 0, bottom: 0, height: edge.height, background: f.color_of("findLine", BAR, "lineStart")? };
    let root = obj! {
        name: "bar",
        source: "measured",
        style: obj! { position: "relative", width: "fill", height: round(edge.bottom()), background: "$systemBackground" },
        parts: [
            obj! { name: "done", style: first, text: "Done" },
            field(f)?,
            step("previous", "up")?,
            step("next", "down")?,
            obj! { name: "line", style: last },
        ],
    };
    Ok(obj! {
        source: "find",
        open: [
            note(GLASS),
            note("The marks are our own drawing from plain geometry at the measured box and stroke"),
            note("How many words are found, which stands before the button that clears the field"),
            unmeasured("The second field, with the words to put in place of the found ones", &["has:replaces"]),
        ],
        root: root,
    })
}
