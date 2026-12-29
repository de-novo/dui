//! Rows that hold other rows: the group of SwiftUI that opens under its title, and the rows of a
//! list with `children`, each as far in as it lies deep. The arrow at the end of a closed one
//! points on, that of an open one down.
use super::*;

const CLOSED: &str = "list.plain.outline-closed";
const OPEN: &str = "list.plain.outline-open";
const GROUP: &str = "expander";
const OPEN_GROUP: &str = "expander-expanded";
pub(super) const OWN_DRAWING: &str =
    "The arrow is our own drawing from plain geometry at the measured box and stroke";

/// How much further in a row stands than the one that holds it.
pub(super) fn step(f: &Facts) -> Read<f64> {
    Ok(round(
        f.place(OPEN, "line.1")?.x - f.place(OPEN, "line.0")?.x,
    ))
}

/// The room before a row that others hold, or that the application moves in by `indent` points.
pub(super) fn indentation(f: &Facts) -> Read<F> {
    let deep = obj! { width: obj! { times: "depth", dp: step(f)? } };
    let own = obj! { width: obj! { times: "indent", dp: 1 } };
    let when = [
        rule(["has:depth", "!has:indent"], deep),
        rule(["has:indent"], own),
    ];
    Ok(
        obj! { name: "indentation", only: ["has:depth|indent"], style: obj! { shrink: 0 }, when: when },
    )
}

/// Where the two arrows are measured and where they stand: `right` is where the content ends, and
/// `centre` the middle of the row.
struct Arrows {
    closed: [&'static str; 2],
    opened: [&'static str; 2],
    glyphs: &'static str,
    only: Option<&'static str>,
    right: f64,
    centre: f64,
}
fn arrows(f: &Facts, own: Arrows) -> Read<Vec<F>> {
    let arrow = |name: &str, when: &str, [id, probe]: [&str; 2], shape: &str, direction: &str| {
        let m = f.probe(id, probe)?;
        let glyph = format!("{}{}", own.glyphs, capital(name));
        f.draw(&glyph, mark(&m, shape, direction)?)?;
        let place = m.rect()?;
        let lower = round(2. * (place.middle_y() - own.centre));
        let style = obj! {
            width: place.width, height: place.height, shrink: 0, marginEnd: round(own.right - place.right()),
            marginTop: (lower != 0.).then_some(lower), color: f.color_of("outlineArrow", id, probe)?,
        };
        Ok::<_, String>(obj! { name: name, only: arr![own.only, when], glyph: glyph, style: style })
    };
    Ok(vec![
        arrow("closed", "!expanded", own.closed, "sideChevron", "right")?,
        arrow("opened", "expanded", own.opened, "chevron", "down")?,
    ])
}

/// The arrows at the end of a row of a list. The content ends as far from the side as the line.
pub(super) fn row_arrows(f: &Facts) -> Read<Vec<F>> {
    let row = f.parts(CLOSED)?.at("places").at("rows").nth(0)?.rect()?;
    arrows(
        f,
        Arrows {
            closed: [CLOSED, "arrow.0"],
            opened: [OPEN, "arrow.0"],
            glyphs: "outline",
            only: Some("has:children"),
            right: f.place(CLOSED, "line.0")?.right(),
            centre: row.middle_y(),
        },
    )
}
pub(super) fn open_arrows() -> F {
    obj! { if: ["has:children"], what: OWN_DRAWING }
}

/// A group outside a list: its title in the color of the app, and its content in the middle.
pub(super) fn expander(f: &Facts) -> Read<F> {
    let Rect { width, height, .. } = f.frame(GROUP)?;
    let words = label(f, "list-row", "Title")?;
    let line = words.frame.height;
    let under = f.frame(OPEN_GROUP)?.height - height - line;
    let head = obj! { alignItems: "center", height: height, color: tinted_of(f, "outlineTitle", GROUP, "words.title")? };
    let title = obj! { name: "title", style: obj! { grow: 1, shrink: 1, minWidth: 0, lineHeight: line }, slot: "title" };
    let own = arrows(
        f,
        Arrows {
            closed: [GROUP, "arrow"],
            opened: [OPEN_GROUP, "arrow"],
            glyphs: "group",
            only: None,
            right: width,
            centre: height / 2.,
        },
    )?;
    let body = obj! { direction: "column", alignItems: "center", marginTop: round(under), lineHeight: line };
    let root = obj! {
        name: "group",
        source: "measured",
        style: obj! { direction: "column", width: "fill", _: words.font()?, color: "$label" },
        parts: [
            obj! { name: "header", style: head, parts: arr![title, Each(own)] },
            obj! { name: "body", only: ["expanded"], style: body, slot: "content" },
        ],
    };
    Ok(obj! { source: "outline", open: [note(OWN_DRAWING)], root: root })
}
