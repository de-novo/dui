//! What a cell of UIKit shows beside its content while the user edits the list: the circle that
//! says whether the row is one of the chosen, and the handle that moves it. Each is a control of its
//! own in a slot of the row, as an accessory is in its cell.
use super::*;

const OFF: &str = "list-row.choose";
const ON: &str = "list-row.choose-on-selected";
const MOVED: &str = "list-row.reorder";
/// A table (UITableView) puts its marks further from the sides than the cell of a list does.
const TABLE_OFF: &str = "list.plain.choose";
const TABLE_MOVED: &str = "list.plain.reorder";

/// The margin above a mark that stands off the middle of its row.
fn aside(f: &Facts, id: &str, mark: Rect) -> Read<f64> {
    Ok(round(2. * mark.middle_y() - f.frame(id)?.height))
}

/// The place in front of a row's content, up to where the content begins without a picture. A
/// picture stands as far before the title as the row says, and so does the circle.
pub(super) fn row_check(f: &Facts) -> Read<F> {
    let marks = [
        ("ring", OFF, "choose", "ring", "rowCheckRing", "!selected"),
        ("disc", ON, "choose", "disc", "rowCheckDisc", "selected"),
        ("sign", ON, "check", "check", "rowCheckSign", "selected"),
    ];
    let ring = f.place(OFF, "choose")?;
    let start = label(f, "list-row", "Title")?.frame.x;
    let before = ring.x;
    for (_, id, probe, shape, glyph, _) in marks {
        f.draw(glyph, mark(&f.probe(id, probe)?, shape, "")?)?;
    }
    let in_table = round(f.place(TABLE_OFF, "disc")?.x - ring.x);
    let mut parts = Vec::new();
    for (name, id, probe, _, glyph, only) in marks {
        let one = f.place(id, probe)?;
        let color = match name {
            "ring" => f.color_of("rowCheckRing", id, probe)?,
            "disc" => tinted_of(f, "rowCheckFill", id, probe)?,
            _ => f.color_of("rowCheckMark", id, probe)?,
        };
        let style = obj! { position: "absolute", left: round(one.x - ring.x), top: round(one.y - ring.y), _: size_of(one), color: color };
        parts.push(obj! { name: name, only: [only], glyph: glyph, style: style });
    }
    let gap = f.parts("list-row.image")?.n("imageToText")?;
    let end = round(label(f, OFF, "Title")?.frame.x - before - ring.width - gap);
    let style = obj! {
        position: "relative", shrink: 0, _: size_of(ring), marginTop: aside(f, OFF, ring)?, marginStart: round(before - start), marginEnd: end,
    };
    let root = obj! {
        name: "check",
        source: "measured",
        style: style,
        when: [rule(["variant:table"], obj! { marginStart: round(before - start + in_table) })],
        parts: parts,
    };
    Ok(obj! { source: "listCell", root: root })
}

/// The three lines at the end of a row that can be moved, as far apart as the row lets the arrow of
/// a link stand from its end.
pub(super) fn row_handle(f: &Facts) -> Read<F> {
    let handle = f.probe(MOVED, "handle")?;
    let place = handle.rect()?;
    let trailing = f.parts("list-row")?.at("margins").n("trailing")?;
    let height = round(handle.n("area")? / (3. * place.width));
    let end_of = |id: &str, one: Rect| {
        Ok::<_, String>(round(f.frame(id)?.width - trailing - one.x - one.width))
    };
    let color = f.color_of("rowHandle", MOVED, "handle")?;
    let style = obj! {
        direction: "column", justifyContent: "spaceBetween", shrink: 0, _: size_of(place), marginStart: trailing,
        marginEnd: end_of(MOVED, place)?, marginTop: aside(f, MOVED, place)?,
    };
    let lines = [0, 1, 2].map(|at| obj! { name: format!("line-{at}"), style: obj! { height: height, borderRadius: height / 2., background: &color } });
    let root = obj! {
        name: "handle",
        source: "measured",
        style: style,
        when: [rule(["variant:table"], obj! { marginEnd: end_of(TABLE_MOVED, f.place(TABLE_MOVED, "handle")?)? })],
        parts: lines,
    };
    Ok(obj! { source: "listCell", root: root })
}
