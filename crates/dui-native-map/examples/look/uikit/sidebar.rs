//! The sidebar in which an iPad shows the tabs of a tab bar controller: a sheet of glass that
//! floats at the start of the screen, with a row for each tab, a heading over each group, and
//! the application's header, footer and bar. The places are the labels' answers; the glass, the
//! chosen row and the arrow come from the host's pictures.
use super::*;

const SIDEBAR: &str = "tab-sidebar";
const VIEWS: &str = "tab-sidebar.centered";

fn at(f: &Facts, words: &str) -> Read<Rect> {
    Ok(label(f, SIDEBAR, words)?.frame)
}
fn own(f: &Facts, token: &str, name: &str) -> Read<String> {
    f.color_of(token, SIDEBAR, name)
}

/// The sheet and its rows. The bar at the bottom, which UIKit makes as wide as the sheet, says
/// where the sheet is; the middles of the texts say how high a row is.
struct Sizes {
    /// The start, the top and the width of the sheet.
    sheet: Rect,
    row: f64,
    inset: f64,
    above: f64,
    start: f64,
}
fn sizes(f: &Facts) -> Read<Sizes> {
    let height = f.frame(SIDEBAR)?.height;
    let (bar, header) = (at(f, "Bottom")?, at(f, "Header")?);
    let row = round(at(f, "Two")?.middle_y() - at(f, "One")?.middle_y());
    let inset = round(bar.right() - f.place(SIDEBAR, "selected")?.right());
    let top = round(height - bar.y - bar.height);
    Ok(Sizes {
        sheet: Rect {
            x: bar.x,
            y: top,
            width: bar.width,
            height: 0.,
        },
        row,
        inset,
        above: round(header.middle_y() - row / 2. - top),
        start: round(header.x - bar.x - inset),
    })
}
/// The corner that a probe found, from the corner of the box at `left` and `top`.
fn corner(probe: &F, left: f64, top: f64) -> Read<f64> {
    Ok(corner_at(
        round(probe.n("x")? - left),
        round(probe.at("at").n("y")? - top),
    ))
}

/// The space over and under a view of the application that stands as the header: SwiftUI gives it
/// that instead of the height of a row.
fn around(f: &Facts, own: &Sizes) -> Read<f64> {
    let first = label(f, VIEWS, "One")?.frame.middle_y() - own.row / 2.;
    Ok(round(
        (first - own.sheet.y - own.above - at(f, "Header")?.height) / 2.,
    ))
}

pub(super) fn tab_sidebar(f: &Facts) -> Read<F> {
    let Sizes {
        sheet,
        inset,
        above,
        ..
    } = sizes(f)?;
    let radius = corner(&f.probe_in(SIDEBAR, "corner", "dark")?, sheet.x, sheet.y)?;
    let glass = colors(f, SIDEBAR, "glass")?;
    let words = f.probe(VIEWS, "words.bottom")?;
    let rows = |name: &str, slot: &str| obj! { name: name, style: obj! { direction: "column", marginStart: inset, marginEnd: inset }, slot: slot };
    let style = obj! {
        position: "relative", direction: "column", grow: 1, minWidth: 0, paddingTop: above, borderRadius: radius,
        _: glass_edge(f, "tabSidebarLight", &pair(f, SIDEBAR, "edge")?, &glass)?, background: own(f, "tabSidebarFill", "glass")?,
    };
    let centered = obj! {
        justifyContent: "center", fontSize: words.n("fontSize")?, fontWeight: weight_of(&words),
        color: f.color_of("tabSidebarView", VIEWS, "words.bottom")?,
    };
    let bottom = obj! {
        name: "bottom-bar",
        style: obj! { position: "absolute", left: 0, right: 0, bottom: 0, lineHeight: at(f, "Bottom")?.height },
        when: [rule(["variant:centered"], centered)],
        slot: "bottom-bar",
    };
    let parts = [
        rows("header", "header"),
        rows("rows", "content"),
        rows("footer", "footer"),
        bottom,
    ];
    let root = obj! {
        name: "sidebar",
        source: "catalyst",
        style: obj! { width: round(sheet.right()), height: "100%", paddingStart: sheet.x, paddingY: sheet.y },
        parts: [obj! { name: "sheet", style: style, parts: parts }],
    };
    Ok(obj! {
        source: "tabs",
        open: [note(GLASS), note("The sizes an iPad gives the sheet and its rows; Mac Catalyst draws the rows as high as a Mac's")],
        root: root,
    })
}

pub(super) fn tab_sidebar_item(f: &Facts) -> Read<F> {
    let sizes = sizes(f)?;
    let Sizes {
        sheet,
        inset,
        row,
        start,
        ..
    } = sizes;
    let (one, two, group) = (
        label(f, SIDEBAR, "One")?,
        label(f, SIDEBAR, "Two")?,
        label(f, SIDEBAR, "Group")?,
    );
    let icon = f.parts(SIDEBAR)?.at("pictures").nth(0)?.rect()?;
    let edge = round(sheet.right() - inset);
    let arrow = f.probe(SIDEBAR, "arrow")?;
    f.draw("sidebarArrow", mark(&arrow, "chevron", "down")?)?;
    let arrow = arrow.rect()?;
    let gap = |from: &str, to: &str| {
        Ok::<_, String>(round(at(f, to)?.middle_y() - at(f, from)?.middle_y() - row))
    };
    let badge = label(f, SIDEBAR, "3")?;
    let selected = obj! {
        borderRadius: corner(&f.probe(SIDEBAR, "selectedCorner")?, sheet.x + inset, one.frame.middle_y() - row / 2.)?,
        background: own(f, "tabSidebarSelected", "selected")?, color: tinted_of(f, "tabSidebarChosen", SIDEBAR, "ink.One")?,
    };
    let view = obj! {
        minHeight: 0, paddingY: around(f, &sizes)?, lineHeight: at(f, "Header")?.height,
        color: f.color_of("tabSidebarView", VIEWS, "words.header")?,
    };
    let section = obj! {
        _: group.font()?, color: own(f, "tabSidebarGroup", "ink.Group")?, marginTop: gap("Two", "Group")?, marginBottom: gap("Group", "Three")?,
    };
    let picture = obj! { marginEnd: round(one.frame.x - icon.right()), color: f.color("tabSidebarIcon", SIDEBAR, "icon.Two")? };
    let number = obj! { _: badge.font()?, color: own(f, "tabSidebarBadge", "ink.3")?, marginEnd: round(edge - badge.frame.right()) };
    let open = obj! { _: size_of(arrow), marginEnd: round(edge - arrow.right()), color: own(f, "tabSidebarArrow", "arrow")? };
    let root = obj! {
        name: "row",
        source: "catalyst",
        style: obj! {
            alignItems: "center", width: "fill", minHeight: row, paddingStart: start, whiteSpace: "nowrap", _: two.font()?,
            color: own(f, "tabSidebarText", "ink.Two")?,
        },
        when: [rule(["selected"], selected), rule(["variant:header", "slot:content"], view), rule(["variant:section"], section)],
        parts: [
            obj! {
                name: "icon",
                style: picture,
                when: [rule(["selected"], obj! { color: tinted(f, "tabSidebarChosenIcon", SIDEBAR, "icon.One")? })],
                slot: "icon",
            },
            line("label", obj! { grow: 1, shrink: 1, minWidth: 0 }),
            line("content", obj! {}),
            line("badge", number),
            obj! { name: "trailing", slot: "trailing" },
            obj! { name: "arrow", only: ["variant:section", "expanded"], glyph: "sidebarArrow", style: open },
        ],
    };
    Ok(obj! {
        source: "tabs",
        open: [
            obj! { if: ["slot:icon"], what: "The wider space around a symbol; a picture at its own size is measured" },
            obj! { if: ["variant:section", "!expanded"], what: "The arrow of a closed group, which the UIKit host has not measured" },
            unmeasured("A tab that is off", &["disabled"]),
        ],
        root: root,
    })
}
