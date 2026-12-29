//! UITableView: its ground in each style, the titles of its sections, and what it gives each of
//! its rows. A row knows only itself, so the table says as numbers of the row whether a line follows
//! it (`line`), whether it begins or ends a section (`first`, `last`), leaves room for an index
//! (`indexed`), stands under no title (`untitled`) or in a table without lines (`bare`), and what
//! stands before it while the table is edited (`editing` with `delete` or `insert`).
use super::*;
use builders::panels::layout::ICON_ROOM;

const GROUNDS: &str = "variant:grouped|inset-grouped";
const STYLES: &str = "variant:plain|grouped|inset-grouped";
const PLAIN: &str = "list.plain";
const GROUPED: &str = "list.grouped";
const INSET: &str = "list.inset-grouped";
const INDEXED: &str = "list.plain.index";
/// The application says how far the lines stand off the sides.
const OWN_INSET: &str = "styled:rowDividerInsetCapStart|rowDividerInsetCapEnd";

fn title(f: &Facts, id: &str) -> Read<Rect> {
    Ok(label(f, id, "Title")?.frame)
}
/// The height of a row of a table, from one title to the next.
fn row_height(f: &Facts, id: &str) -> Read<f64> {
    Ok(round(label(f, id, "Second")?.frame.y - title(f, id)?.y))
}
/// Where the first row and a title of a section begin. The first row of a plain table begins at
/// its top.
fn row_top(f: &Facts, id: &str) -> Read<f64> {
    Ok(round(title(f, id)?.y - title(f, PLAIN)?.y))
}

/// Above and below the words of a section's title, and the space before the title of a section that
/// follows another.
struct Around {
    above: f64,
    under: f64,
    between: f64,
}
fn around(f: &Facts, table: &str, line: f64) -> Read<Around> {
    let id = &format!("{table}.sections");
    let (first, second) = (
        label(f, id, "Header 0")?.frame,
        label(f, id, "Header 1")?.frame,
    );
    let top = row_top(f, id)?;
    let above = round(second.y - top - 2. * row_height(f, PLAIN)?);
    Ok(Around {
        // A label that is higher than its line has the words at its end.
        above: round(first.y + first.height - line),
        under: round(top - first.y - first.height),
        between: round(above - first.y),
    })
}

/// How far the sections of the inset style stand from the sides of the table.
fn inset_side(f: &Facts) -> Read<f64> {
    Ok(round(title(f, INSET)?.x - title(f, GROUPED)?.x))
}
/// The line lies on the row, whose color it lets through. The application can replace its color.
fn line_color(f: &Facts, id: &str) -> Read<F> {
    let token = if id == PLAIN {
        "tableLine"
    } else {
        "groupedTableLine"
    };
    Ok(chosen(
        "rowDividerColor",
        f.color_over(token, id, "line", &pair(f, id, "row")?)?,
    ))
}
fn row_color(f: &Facts, id: &str) -> Read<F> {
    let token = if id == PLAIN {
        "tableRow"
    } else {
        "groupedTableRow"
    };
    Ok(obj! { background: f.color(token, id, "row")? })
}
/// How far a line ends before the side of a row.
fn line_end(f: &Facts, id: &str, inset: f64) -> Read<f64> {
    let line = f.place(id, "line")?;
    Ok(round(f.frame(id)?.width - inset - line.x - line.width))
}

/// The ground of a row, the space above the first section, and the round corners of a section.
pub(super) fn row_grounds(f: &Facts) -> Read<[F; 7]> {
    let corner = f.probe(INSET, "corner")?;
    let top = row_top(f, GROUPED)?;
    let radius = corner_at(
        round(corner.n("x")? - inset_side(f)?),
        round(corner.at("at").n("y")? - top),
    );
    let corners = |[one, other]: [&str; 2]| obj! { [one]: radius, [other]: radius };
    Ok([
        rule([STYLES], obj! { minHeight: row_height(f, PLAIN)? }),
        rule(
            [STYLES, "has:cell"],
            obj! { minHeight: row_height(f, "list.plain.cells")? },
        ),
        rule(["variant:plain"], row_color(f, PLAIN)?),
        rule([GROUNDS], row_color(f, GROUPED)?),
        rule([GROUNDS, "has:untitled"], obj! { marginTop: top }),
        rule(
            ["variant:inset-grouped", "has:first"],
            corners(["borderTopLeftRadius", "borderTopRightRadius"]),
        ),
        rule(
            ["variant:inset-grouped", "has:last"],
            corners(["borderBottomLeftRadius", "borderBottomRightRadius"]),
        ),
    ])
}

/// The lines over the whole width at both ends of a section, and the one over every row that a
/// list layout can show (`line-above`): in a section with a ground, those of the first and the last
/// row are as wide as the section. A layout that shows every line has one under the last row too
/// (`line-last`).
pub(super) fn row_edges(f: &Facts, start: f64) -> Read<[F; 3]> {
    let height = f.probe_in(GROUPED, "top", "dark")?.n("height")?;
    let own = line_color(f, GROUPED)?;
    let line = obj! { _: cover(), height: height, background: &own };
    let edge = |name: &str, only: &[&str], side: &str| {
        let only = arr![format!("has:{name}"), "!has:bare", Each(only.to_vec())];
        obj! { name: format!("{name}-line"), only: only, style: obj! { _: line, [side]: "auto" } }
    };
    let above = obj! { _: line, bottom: "auto", left: start, right: line_end(f, PLAIN, 0.)?, background: line_color(f, PLAIN)? };
    Ok([
        edge("first", &["variant:grouped"], "bottom"),
        edge(
            "last",
            &[
                "variant:grouped or has:line-last",
                GROUNDS,
                "!has:no-line-below",
            ],
            "top",
        ),
        obj! {
            name: "above-line",
            only: ["has:line-above", "!variant:grouped or !has:first"],
            style: above,
            when: [
                rule([GROUNDS], obj! { background: own }),
                rule([GROUNDS, "has:first|last"], obj! { left: 0, right: 0 }),
            ],
        },
    ])
}

/// What the application puts behind a chosen row ends over the line, and the color of the platform
/// covers the line too. A row that is chosen by a touch hides the line over it as well, and a row
/// that is chosen by its circle (`has:choosing`) does not.
pub(super) struct Chosen {
    pub above: F,
    pub own: F,
}
pub(super) fn chosen_ground(f: &Facts) -> Read<Chosen> {
    let height = f.place(PLAIN, "line")?.height;
    let style = obj! { position: "absolute", left: 0, right: 0, top: -height, height: height, _: row_color(f, PLAIN)? };
    Ok(Chosen {
        above: obj! {
            name: "no-line-above",
            only: [STYLES, "selected", "!has:choosing", "!has:first"],
            style: style,
            when: [rule([GROUNDS], row_color(f, GROUPED)?)],
        },
        own: rule([STYLES, "selected", "has:line"], obj! { bottom: height }),
    })
}
fn shows_line(inset: &str) -> F {
    arr![
        "has:line",
        inset,
        "!selected or has:choosing",
        "!selected or slot:background"
    ]
}

/// The line under a row, from where its words begin. `side` and `below` are the room the row
/// leaves after and under them. Insets of the application count from the sides of the row, which
/// is the box of `row_inset_line`.
pub(super) fn row_line(f: &Facts, side: f64, below: f64) -> Read<F> {
    let height = f.place(PLAIN, "line")?.height;
    let right = |id: &str, inset: f64| Ok::<_, String>(round(line_end(f, id, inset)? - side));
    let style = obj! {
        position: "absolute", left: 0, right: right(PLAIN, 0.)?, bottom: -below, height: height, background: line_color(f, PLAIN)?,
    };
    Ok(obj! {
        name: "line",
        only: shows_line(&format!("!{OWN_INSET}")),
        style: style,
        when: [
            rule([GROUNDS], obj! { background: line_color(f, GROUPED)? }),
            rule(["variant:inset-grouped"], obj! { right: right(INSET, inset_side(f)?)? }),
            rule(["variant:plain", "has:indexed"], obj! { right: right(INDEXED, 0.)? }),
            rule(["has:labelled"], obj! { left: ICON_ROOM }),
        ],
    })
}

/// The same with the insets of the application. A cell of a list layout (`has:cell`) begins its line
/// at its words whatever they say. The insets of `has:line-automatic` add to those of the platform.
pub(super) fn row_inset_line(f: &Facts, start: f64) -> Read<F> {
    let style = obj! {
        position: "absolute", left: chosen("rowDividerInsetCapStart", 0), right: chosen("rowDividerInsetCapEnd", 0), bottom: 0,
        height: f.place(PLAIN, "line")?.height, background: line_color(f, PLAIN)?,
    };
    Ok(obj! {
        name: "inset-line",
        only: shows_line(OWN_INSET),
        style: style,
        when: [
            rule([GROUNDS], obj! { background: line_color(f, GROUPED)? }),
            rule(["has:cell"], obj! { left: start }),
            rule(["has:line-automatic"], obj! { marginStart: start, marginEnd: line_end(f, PLAIN, 0.)? }),
        ],
    })
}

/// How far a sign before a row takes its content aside. `start` is where a row begins.
pub(super) fn aside(f: &Facts, start: f64) -> Read<f64> {
    Ok(round(title(f, "list.plain.delete")?.x - start))
}

/// The disc before a row that deletes it, or that inserts another one. The row moves aside for
/// it, and as far without one.
pub(super) fn edit_sign(f: &Facts, start: f64) -> Read<F> {
    let gone = "list.plain.delete";
    let disc = f.probe_in(gone, "disc", "dark")?;
    f.draw("editDisc", mark(&disc, "disc", "")?)?;
    let disc = disc.rect()?;
    // Its middle is as far from that of the row in rows of every height.
    let above = round(disc.middle_y() - title(f, gone)?.middle_y() - disc.height / 2.);
    let mut parts = Vec::new();
    for (name, id, shape, token) in [
        ("delete", gone, "minus", "tableDelete"),
        ("insert", "list.plain.insert", "plus", "tableInsert"),
    ] {
        let sign = f.probe(id, "sign")?;
        let glyph = format!("edit{}", capital(name));
        f.draw(&glyph, mark(&sign, shape, "")?)?;
        let sign = sign.rect()?;
        let own = obj! {
            position: "absolute", left: round(sign.x - disc.x), top: round(sign.y - disc.y), _: size_of(sign),
            color: f.color_of("editSign", id, "sign")?,
        };
        parts.push(obj! {
            name: name,
            only: [format!("has:{name}")],
            style: obj! { position: "absolute", left: round(disc.x - start), top: "50%", marginTop: above, _: size_of(disc) },
            parts: [
                obj! { name: "disc", glyph: "editDisc", style: obj! { _: cover(), color: f.color_of(token, id, "disc")? } },
                obj! { name: "sign", glyph: glyph, style: own },
            ],
        });
    }
    let style =
        obj! { position: "relative", alignSelf: "stretch", shrink: 0, width: aside(f, start)? };
    Ok(obj! { name: "edit", only: ["has:editing"], style: style, parts: parts })
}

/// The title over a section.
pub(super) fn section_header(f: &Facts) -> Read<F> {
    let title = label(f, "list.plain.sections", "Header 0")?;
    let height = label(f, "list.grouped.sections", "Header 0")?.frame.height;
    let (plain, grouped) = (around(f, PLAIN, height)?, around(f, GROUPED, height)?);
    // The room that UIKit leaves over a title of a plain table is the same as in a List of SwiftUI.
    let apart = f
        .parts("list.plain.prominent")?
        .at("places")
        .at("headers")
        .nth(0)?
        .n("y")?;
    let side = -inset_side(f)?;
    let below = rule([GROUNDS, "has:below"], obj! { marginTop: grouped.between });
    let root = obj! {
        name: "header",
        type: "header",
        source: "measured",
        style: obj! { position: "relative", width: "fill", _: title.typed(f, "tableHeader")? },
        when: arr![
            rule(["slot:title"], obj! { paddingX: title.frame.x }),
            rule(["slot:title", "variant:plain"], obj! { paddingTop: round(plain.above - apart), paddingBottom: plain.under }),
            rule(["slot:title", GROUNDS], obj! { paddingTop: grouped.above, paddingBottom: grouped.under }),
            rule(["variant:plain"], obj! { marginTop: apart }),
            (grouped.between != 0.).then_some(below),
        ],
        parts: [
            obj! {
                name: "background",
                style: cover(),
                when: [rule(["variant:inset-grouped"], obj! { left: side, right: side })],
                slot: "background",
            },
            obj! { name: "content", style: obj! { position: "relative" }, slot: "content" },
            line("title", obj! { position: "relative", lineHeight: height }),
        ],
    };
    let what = "The smaller text under a section: UIKit has one class for both, and which one it is depends on the place in the table";
    Ok(obj! { source: "tableHeader", open: [unmeasured(what, &[])], root: root })
}

/// The letters beside the table that lead to its sections, around the middle of its height.
fn index(f: &Facts) -> Read<F> {
    let (above, word) = (f.place(INDEXED, "words.A")?, f.probe(INDEXED, "words.B")?);
    let place = word.rect()?;
    // The middle of the letter is as far from the side as the column is wide by half.
    let middle = round(place.middle_x());
    let letter = obj! {
        justifyContent: "center", whiteSpace: "nowrap", lineHeight: round(place.y - above.y), fontSize: word.n("fontSize")?,
        fontWeight: weight_of(&word), color: tinted_of(f, "tableIndex", INDEXED, "words.B")?,
    };
    let style = obj! {
        position: "absolute", top: 0, bottom: 0, right: 0, width: round(2. * (f.frame(INDEXED)?.width - middle)), direction: "column",
        justifyContent: "center",
    };
    let part = obj! { name: "letter", style: letter, repeat: "slot:index", slot: "item" };
    Ok(obj! { name: "index", only: ["slot:index"], style: style, parts: [part] })
}

/// The table, or the List of SwiftUI, whose sections (`has:sections`) keep their own space. A view
/// the application puts behind the rows covers the ground.
pub(super) fn list(f: &Facts) -> Read<F> {
    let under = round(f.frame(GROUPED)?.height - row_top(f, GROUPED)? - 2. * row_height(f, PLAIN)?);
    let ground =
        |token: &str, id: &str| Ok::<_, String>(obj! { background: f.color(token, id, "ground")? });
    let root = obj! {
        name: "list",
        source: "measured",
        style: obj! { position: "relative", direction: "column", width: "fill", background: "$systemGroupedBackground" },
        when: [
            rule(["variant:plain|inset"], ground("tableGround", PLAIN)?),
            rule([GROUNDS], ground("groupedTableGround", GROUPED)?),
            rule([GROUNDS, "!has:sections"], obj! { paddingBottom: under }),
        ],
        parts: [
            obj! { name: "background", style: cover(), slot: "background" },
            obj! {
                name: "items",
                style: obj! { position: "relative", direction: "column", width: "fill" },
                when: [rule(["variant:inset-grouped", "!has:sections"], obj! { paddingX: inset_side(f)? })],
                slot: "content",
            },
            index(f)?,
        ],
    };
    Ok(obj! {
        source: "tableView",
        hands: ["first", "last", "style:rowDividerColor", "style:rowDividerInsetCapStart", "style:rowDividerInsetCapEnd"],
        open: [
            unmeasured("A list that names no style of a UITableView or of a List", &[&format!("!{STYLES}|inset")]),
            obj! { if: ["slot:index"], what: "An index longer than the table, which UIKit shortens with dots" },
            unmeasured("The index of a table with grounds under its sections", &["slot:index", GROUNDS]),
        ],
        root: root,
    })
}
