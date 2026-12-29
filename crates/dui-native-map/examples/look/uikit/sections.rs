//! A section of a List of SwiftUI: its title, its rows with the ground and the lines around them,
//! and its footer. The places come from the layout of the collection view that SwiftUI makes, the
//! texts and colors from the pictures. A row places its own content (list.rs).
use super::*;
use builders::panels::layout::ICON_ROOM;

const INSET_GROUPED: &str = "list.inset-grouped.swiftui";
const GROUPED: &str = "list.grouped.swiftui";
const PLAIN: &str = "list.plain.swiftui";
const INSET: &str = "list.inset.swiftui";
const CHOSEN: &str = "list.grouped.swiftui-chosen";
const GROUNDS: &str = "variant:inset-grouped|grouped";
const FLAT: &str = "variant:plain|inset";

/// UIKit sets the letters of its own texts wider than the Mac does; the texts SwiftUI puts into a
/// list stand as on the Mac. A title in the same font with that much less room between its
/// letters gives the same picture.
fn plain_spacing() -> F {
    obj! { letterSpacing: 0 }
}
/// The place of a row, title or footer of a case.
fn place(f: &Facts, id: &str, kind: &str, at: usize) -> Read<Rect> {
    let found = f.parts(id)?.at("places").at(kind).items().get(at);
    found
        .ok_or_else(|| format!("{id} has no {kind}[{at}]"))?
        .rect()
}
fn ground(f: &Facts) -> Read<Pair> {
    pair(f, GROUPED, "ground")
}

/// The space above and under a section that has no title or footer there. The second section of
/// the case has no title and follows one without a footer; the third follows a footer.
struct Spaces {
    first: f64,
    above: f64,
    under: f64,
    last: f64,
}
fn spaces(f: &Facts) -> Read<Spaces> {
    let row = |at| place(f, GROUPED, "rows", at);
    let alone = f.parts(CHOSEN)?.at("places").at("rows");
    let above = row(3)?.y - place(f, GROUPED, "footers", 0)?.bottom();
    Ok(Spaces {
        first: place(f, CHOSEN, "rows", 0)?.y,
        above,
        under: round(row(2)?.y - row(1)?.bottom() - above),
        last: round(f.frame(CHOSEN)?.height - alone.last()?.rect()?.bottom()),
    })
}

/// The text of a title or a footer: where it stands, how high its line is, and its font.
struct Words {
    x: f64,
    y: f64,
    height: f64,
    look: F,
}
/// A title or a footer: its text on one line at the measured place.
fn heading(
    name: &str,
    slot: &str,
    only: Option<&str>,
    at: Rect,
    words: Words,
    when: Option<F>,
) -> F {
    let style = obj! {
        _: plain_spacing(), height: at.height, paddingTop: round(words.y - at.y), paddingX: round(words.x - at.x), whiteSpace: "nowrap",
        lineHeight: words.height, _: words.look,
    };
    obj! { name: name, only: arr![format!("slot:{slot}"), only], style: style, when: when.map(|one| [one]), slot: slot }
}
/// The title has the font of the title of a table's section, in the middle of its room.
fn title_words(f: &Facts, at: Rect) -> Read<Words> {
    let own = label(f, "list.grouped.sections", "Header 0")?;
    let color = f.color_over("listSectionText", GROUPED, "header", &ground(f)?)?;
    let height = own.frame.height;
    Ok(Words {
        x: at.x + own.frame.x,
        y: at.y + (at.height - height) / 2.,
        height,
        look: obj! { _: own.font()?, color: color },
    })
}
/// The title of a section that is said to stand out: an iPhone writes it with 20 points instead of
/// 17 and as high as that makes the line, and Mac Catalyst as any other.
fn standing_out(f: &Facts, at: Rect) -> Read<F> {
    let id = "list.grouped.prominent";
    let own = place(f, id, "headers", 0)?;
    let larger = round(own.height - at.height);
    let color = f.color_over("listSectionProminentText", id, "header", &ground(f)?)?;
    let size = if larger > 0. {
        let line = label(f, "list.grouped.sections", "Header 0")?.frame.height;
        obj! { height: own.height, fontSize: 20, lineHeight: round(line + larger) }
    } else {
        obj! {}
    };
    Ok(rule(["has:prominent"], obj! { _: size, color: color }))
}
fn footer_words(f: &Facts) -> Read<Words> {
    let word = f.probe(GROUPED, "footer")?;
    let color = f.color_over("listSectionText", GROUPED, "footer", &ground(f)?)?;
    Ok(Words {
        x: word.n("x")? - word.n("bearing")?,
        y: word.n("y")? - word.n("top")?,
        height: word.n("lineHeight")?,
        look: obj! { fontSize: word.n("fontSize")?, fontWeight: weight_of(&word), color: color },
    })
}

/// The line under a row, from where its words begin to as far from the other side.
struct Line {
    left: f64,
    style: F,
    color: String,
}
fn row_line(f: &Facts, id: &str, token: &str) -> Read<Line> {
    let line = f.place(id, "line")?;
    let row = place(f, id, "rows", 0)?;
    Ok(Line {
        left: round(line.x - row.x),
        style: obj! { position: "absolute", right: round(row.x + row.width - line.x - line.width), bottom: 0, height: line.height },
        color: f.color_over(token, id, "line", &pair(f, id, "row")?)?,
    })
}
/// The color that the app gives the lines of a row, or that of the platform.
fn of_row(color: &str) -> F {
    chosen("item:rowDividerColor", color)
}

/// The line that a row of the app shows, which may lie in another row. The app can hide it from
/// either side, give it a color, and say where it begins and ends, from where the content begins.
fn line(f: &Facts, id: &str, token: &str, only: &[&str]) -> Read<F> {
    let Line { left, style, color } = row_line(f, id, token)?;
    let step = outline::step(f)?;
    let from =
        |start: f64| obj! { left: obj! { times: "item:depth", dp: step, plus: round(start) } };
    let sign = tables::aside(f, left)?;
    let reach = |plus: f64| obj! { right: "auto", width: obj! { times: "item:line-end", dp: 1, plus: plus } };
    let labelled = ["item:has:labelled", "!item:has:line-start"];
    Ok(obj! {
        name: "line",
        only: arr![Each(only.to_vec()), "!item:has:no-line-below", "!next:has:no-line-above", "!item:selected", "!next:selected"],
        style: obj! { _: style, _: from(left) },
        when: [
            rule(["item:has:line-start"], obj! { paddingStart: obj! { times: "item:line-start", dp: 1 } }),
            rule(["item:has:line-end"], reach(0.)),
            // It begins under the text of a label, not under its icon.
            rule(labelled, from(left + ICON_ROOM)),
            rule(arr![Each(labelled), "item:has:line-end"], reach(-ICON_ROOM)),
            // Nor under the signs that stand before a row while the list is edited.
            rule(["item:has:editing|choosing"], from(left + sign)),
            rule(["item:has:editing", "item:has:choosing"], from(left + 2. * sign)),
        ],
        parts: [obj! { name: "paint", style: obj! { width: "fill", height: "fill", background: of_row(&color) } }],
    })
}

/// The lines over the whole width at both ends of a grouped section. Under a label the last one
/// begins at its text, as the lines between the rows do.
fn edge(f: &Facts, end: &str, hidden: &str, side: &str) -> Read<F> {
    let height = f.probe_in(GROUPED, "bottom", "dark")?.n("height")?;
    let own = row_line(f, GROUPED, "groupedTableLine")?;
    let start = rule(
        ["item:has:labelled", "!item:has:line-start"],
        obj! { left: own.left + ICON_ROOM },
    );
    Ok(obj! {
        name: "edge",
        only: arr!["variant:grouped", end, format!("!item:has:{hidden}")],
        style: obj! { position: "absolute", left: 0, right: 0, [side]: 0, height: height, background: of_row(&own.color) },
        when: arr![(end == "last").then_some(start)],
    })
}

/// What a row that stands in such a section (`has:sectioned`) has of its own.
pub(super) fn sectioned_row(f: &Facts) -> Read<F> {
    // The second row holds a bar as wide as SwiftUI leaves room for in this style.
    let id = "list.inset-grouped.swiftui-rows";
    let row = place(f, id, "rows", 1)?;
    let content = f.place(id, "content")?;
    let end = round(row.x + row.width - content.x - content.width);
    Ok(rule(
        ["has:sectioned"],
        obj! { _: plain_spacing(), minHeight: row.height, paddingEnd: end },
    ))
}

/// The rows over the ground of the section, with the lines between them.
fn rows(f: &Facts) -> Read<F> {
    let row = place(f, INSET_GROUPED, "rows", 0)?;
    let corner = f.probe(INSET_GROUPED, "corner")?;
    let radius = corner_at(
        round(corner.n("x")? - row.x),
        round(corner.at("at").n("y")? - row.y),
    );
    let fill = f.color("groupedTableRow", GROUPED, "row")?;
    let parts = [
        obj! { name: "item", style: obj! { direction: "column" }, slot: "item" },
        line(f, GROUPED, "groupedTableLine", &[GROUNDS, "!last"])?,
        line(f, PLAIN, "tableLine", &[FLAT, "!last"])?,
        line(f, PLAIN, "tableLine", &["variant:plain", "last"])?,
        line(
            f,
            INSET,
            "tableLine",
            &["variant:inset", "last", "!slot:footer"],
        )?,
        edge(f, "first", "no-line-above", "top")?,
        edge(f, "last", "no-line-below", "bottom")?,
    ];
    let place = obj! {
        name: "place",
        repeat: "slot:content",
        style: obj! { position: "relative", direction: "column", width: "fill" },
        parts: parts,
    };
    Ok(obj! {
        name: "rows",
        style: obj! { position: "relative", direction: "column" },
        when: [
            rule([GROUNDS], obj! { background: fill }),
            rule(["variant:inset-grouped"], obj! { borderRadius: radius, overflow: "hidden" }),
        ],
        parts: [place],
    })
}

/// The space above and under a section in the styles with grounds, and above a title elsewhere.
fn around(f: &Facts) -> Read<[F; 6]> {
    let Spaces {
        first,
        above,
        under,
        last,
    } = spaces(f)?;
    let title = place(f, PLAIN, "headers", 0)?.y;
    Ok([
        rule(
            ["variant:inset-grouped"],
            obj! { paddingX: place(f, INSET_GROUPED, "rows", 0)?.x },
        ),
        rule([GROUNDS, "!slot:title"], obj! { paddingTop: above }),
        rule(
            [GROUNDS, "!slot:title", "has:first"],
            obj! { paddingTop: first },
        ),
        rule([GROUNDS, "!slot:footer"], obj! { paddingBottom: under }),
        rule(
            [GROUNDS, "!slot:footer", "has:last"],
            obj! { paddingBottom: last },
        ),
        rule([FLAT, "slot:title"], obj! { paddingTop: title }),
    ])
}

/// The footer of a plain list, which SwiftUI makes a row like the others.
fn footer_row(f: &Facts) -> Read<F> {
    let row = place(f, PLAIN, "rows", 2)?;
    let own = label(f, "list-row", "Title")?;
    let line = row_line(f, PLAIN, "tableLine")?;
    let words =
        obj! { _: plain_spacing(), _: own.font()?, lineHeight: own.frame.height, color: "$label" };
    Ok(obj! {
        name: "footer",
        only: ["slot:footer", "variant:plain"],
        style: obj! { position: "relative", height: row.height, alignItems: "center", paddingX: own.frame.x, whiteSpace: "nowrap" },
        parts: [
            obj! { name: "text", style: words, slot: "footer" },
            obj! { name: "line", style: obj! { _: line.style, left: line.left, background: line.color } },
        ],
    })
}

pub(super) fn list_section(f: &Facts) -> Read<F> {
    let (header, footer) = (
        place(f, GROUPED, "headers", 0)?,
        place(f, GROUPED, "footers", 0)?,
    );
    let root = obj! {
        name: "section",
        source: "measured",
        style: obj! { direction: "column", width: "fill" },
        when: around(f)?,
        parts: [
            heading("header", "title", None, header, title_words(f, header)?, Some(standing_out(f, header)?)),
            rows(f)?,
            heading("footer", "footer", Some("!variant:plain"), footer, footer_words(f)?, None),
            footer_row(f)?,
        ],
    };
    let what = "The ground of a chosen row in a section with a ground of its own, where Mac Catalyst keeps the color of the other rows";
    Ok(
        obj! { source: "section", hands: ["number:sectioned=1"], open: [unmeasured(what, &[GROUNDS])], root: root },
    )
}
