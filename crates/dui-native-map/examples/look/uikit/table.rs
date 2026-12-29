//! A SwiftUI Table as wide as an iPad's: a header, rows with a line under each, a capsule behind
//! a chosen row, and arrows for a sorted column and for a row that holds others. SwiftUI answers
//! nothing about its texts, so the host matches their ink with system fonts. It sets them as the
//! Mac does, without the space UIKit adds between letters.
use super::*;

const TABLE: &str = "table";
const FIRST: &str = "cell.1";
const SECOND: &str = "cell.2";

pub(super) fn table() -> F {
    let column = obj! { direction: "column", width: "fill" };
    let rows = obj! { name: "rows", style: &column, slot: "content" };
    obj! {
        source: "table",
        hands: ["before-chosen"],
        open: [note("A table in a compact width, which shows its first column alone")],
        root: obj! { name: "table", source: "measured", style: column, parts: [rows] },
    }
}

/// Where a text starts: its ink without the space the font leaves before it.
fn start(f: &Facts, id: &str, name: &str) -> Read<f64> {
    let word = f.probe(id, name)?;
    Ok(round(word.n("x")? - word.n("bearing")?))
}
/// A mark that the row draws, with its size.
fn drawn(f: &Facts, name: &str, id: &str, probe: &str, shape: &str, direction: &str) -> Read<Rect> {
    let m = f.probe(id, probe)?;
    f.draw(name, mark(&m, shape, direction)?)?;
    m.rect()
}

pub(super) fn table_row(f: &Facts) -> Read<F> {
    let (line, title) = (f.place(TABLE, "line")?, f.probe(TABLE, "header.1")?);
    let size = |name: &str| f.probe(TABLE, name)?.n("fontSize");
    let (one, two) = (start(f, TABLE, FIRST)?, start(f, TABLE, SECOND)?);
    let width = f.frame(TABLE)?.width;
    let row = f.place(TABLE, "next.line")?.y - line.y;
    let header = round(line.y + line.height - row);
    // Two columns of the same width with a space between them.
    let gap = round(2. * (two - line.x) - line.width);
    // The titles stand closer to each other, each with some room at both ends of its own column.
    let inset = round(start(f, TABLE, "header.1")? - one);
    let end = f.place("table.end", "header.2")?;
    let inset_end = round(line.x + line.width - end.x - end.width);
    let title_gap = nearest(2. * (two - inset - line.x) - line.width);
    let selected = f.place("table.selected", "selected")?;
    let child = round(start(f, "table.expanded", "next.1")? - one);
    let heading = || tinted_of(f, "tableHeading", TABLE, "header.1");
    let color = |color: String| obj! { color: color };
    let top = obj! {
        height: header, gap: title_gap, fontSize: size("header.1")?, letterSpacing: 0, fontWeight: weight_of(&title), color: heading()?,
    };
    let words = title.rect()?.right();
    let arrow = |name: &str, direction: &str| {
        let (id, glyph) = (&format!("table.{name}"), format!("table-{name}"));
        let own = drawn(f, &glyph, id, "sort", "chevron", direction)?;
        let style = obj! { _: size_of(own), marginStart: round(own.x - words - inset_end), color: heading()? };
        Ok::<_, String>(
            obj! { name: name, only: arr!["variant:header", format!("current:{name}")], glyph: glyph, style: style },
        )
    };
    let disclosure = |name: &str, id: &str, only: &str, shape: &str, direction: &str| {
        let glyph = format!("table-{name}");
        let own = drawn(f, &glyph, id, "disclosure", shape, direction)?;
        let style = obj! {
            _: size_of(own), position: "absolute", right: round(width - own.x - own.width), top: round(own.y - header),
            color: f.color_of("tableDisclosure", id, "disclosure")?,
        };
        Ok::<_, String>(
            obj! { name: name, only: ["has:children", only], glyph: glyph, style: style },
        )
    };
    let deep = |plus: Option<f64>| obj! { times: "depth", dp: child, plus: plus };
    let capsule = obj! {
        position: "absolute", top: 0, bottom: 0, left: selected.x, right: selected.x, borderRadius: row / 2.,
        background: f.color_of("tableSelected", "table.selected", "selected")?,
    };
    let under = obj! {
        position: "absolute", left: deep(Some(line.x)), right: line.x, bottom: 0, height: line.height,
        background: f.color("tableLine", TABLE, "line.color")?,
    };
    let cell_when = [
        rule(
            ["!variant:header"],
            color(f.color_of("tableText", TABLE, SECOND)?),
        ),
        rule(
            ["!variant:header", "selected"],
            color(f.color_of("tableChosenText", "table.selected", "words.1.1")?),
        ),
        rule(
            ["!variant:header", "first"],
            color(f.color_of("tableTitle", TABLE, FIRST)?),
        ),
        rule(["current:kept"], obj! { grow: 0, flexBasis: "auto" }),
        rule(["current:at-end"], obj! { justifyContent: "end" }),
        rule(["current:at-middle"], obj! { justifyContent: "center" }),
    ];
    let own_text = obj! {
        name: "text",
        slot: "item",
        when: [
            rule(["!variant:header", "first"], obj! { marginStart: deep(None) }),
            rule(["variant:header"], obj! { marginStart: inset, marginEnd: inset_end }),
            // A column that the application gives a width is wider by the space it lacks in the header.
            rule(["variant:header", "current:kept"], obj! { marginEnd: round(gap - title_gap - inset) }),
        ],
    };
    let cell = obj! {
        name: "cell",
        repeat: "slot:content",
        style: obj! { position: "relative", grow: 1, shrink: 1, flexBasis: 0, minWidth: 0, alignItems: "center", whiteSpace: "nowrap" },
        when: cell_when,
        parts: [own_text, arrow("ascending", "up")?, arrow("descending", "down")?],
    };
    let root = obj! {
        name: "row",
        source: "measured",
        style: obj! { alignItems: "center", width: "fill", height: row, paddingX: line.x, gap: gap, fontSize: size(FIRST)?, letterSpacing: 0 },
        when: [rule(["variant:header"], top)],
        parts: [
            obj! { name: "selection", only: ["selected"], style: capsule },
            obj! { name: "line", only: ["!variant:header", "!selected", "!has:before-chosen"], style: under },
            cell,
            disclosure("closed", "table.children", "!expanded", "sideChevron", "right")?,
            disclosure("opened", "table.expanded", "expanded", "chevron", "down")?,
        ],
    };
    Ok(obj! {
        source: "table",
        defaults: obj! { depth: 0 },
        open: [note("The arrows are our own drawing from plain geometry at the measured box and stroke")],
        root: root,
    })
}
