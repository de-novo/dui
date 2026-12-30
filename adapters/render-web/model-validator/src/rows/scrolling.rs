//! Scrolling and anchor positioning: where a scroller starts when it snaps, the snapport's
//! padding, the snap area's margin and alignment, and the box a scroller starts at (CSS Scroll
//! Snap 1 and 2); naming an anchor and scoping the name, a box placed against it, the area
//! around the anchor it takes, the areas it falls back to and in which order, and when it is
//! hidden (CSS Anchor Positioning 1). The scenes are those of `src/scroll-anchor-pictures.ts`.
use super::{Table, row};
use crate::{
    scene::{Decl, SceneNode, div},
    scenes::{over, stage},
    style, table,
};

fn mark(background: &str, left: &str, top: &str) -> SceneNode {
    div(style! {
        position: "absolute", width: "20px", height: "20px", left: left, top: top,
        background: background,
    })
}

/// A 120x80 scroller over a 300x200 page with corner marks, so that its offset shows, and one
/// 40x30 box that is the snap area or the scroll target, at `left`, `top` of the page. The box's
/// parent has `display: contents`: an inherit cell's parent hands the value on without being a
/// snap area or a scroll target of its own.
fn scroller(on_box: bool, own: Vec<Decl>, area: Vec<Decl>, (left, top): (i32, i32)) -> SceneNode {
    let mut snapped = div(style! {
        position: "absolute", left: format!("{left}px"), top: format!("{top}px"), width: "40px",
        height: "30px", background: "#8888cc",
    })
    .and(area);
    snapped.target = on_box;
    let mut port = div(style! {
        overflowX: "hidden", overflowY: "hidden", width: "120px", height: "80px",
        background: "#eeeeee",
    })
    .and(own)
    .with([
        div(style! { position: "relative", width: "300px", height: "200px" }).with([
            mark("#cc4444", "0px", "0px"),
            mark("#44aa44", "100px", "0px"),
            mark("#4444cc", "0px", "100px"),
            mark("#ccaa22", "200px", "150px"),
            div(style! { display: "contents" }).with([snapped]),
        ]),
    ]);
    port.target = !on_box;
    stage([port])
}

const PLACE: (i32, i32) = (60, 50);

fn snapped() -> Vec<Decl> {
    style! { scrollSnapType: "both mandatory" }
}

/// The area snaps at its start to the top left sides and at its end to the others; it stands
/// where either offset stays inside the scroll range, whatever the side's length.
fn side_rows() -> Table {
    let mut rows = Vec::new();
    for (name, padding, margin, align, place) in [
        (
            "Top",
            "scroll-padding-top",
            "scroll-margin-top",
            "start start",
            PLACE,
        ),
        (
            "Right",
            "scroll-padding-right",
            "scroll-margin-right",
            "end end",
            (160, 50),
        ),
        (
            "Bottom",
            "scroll-padding-bottom",
            "scroll-margin-bottom",
            "end end",
            (60, 100),
        ),
        (
            "Left",
            "scroll-padding-left",
            "scroll-margin-left",
            "start start",
            PLACE,
        ),
    ] {
        let scene = |on_box| scroller(on_box, snapped(), style! { scrollSnapAlign: align }, place);
        // Padding of the scroller moves the snapport in. Small lengths keep it inside the port.
        let padded = row("20px", "auto", scene(false))
            .css(padding)
            .small_lengths();
        rows.push((format!("scrollPadding{name}"), padded));
        // Margin of the area moves the area out.
        let moved = row("10px", "-10px", scene(true))
            .css(margin)
            .small_lengths();
        rows.push((format!("scrollMargin{name}"), moved));
    }
    rows
}

fn scroll_rows() -> Table {
    let aligned = style! { scrollSnapAlign: "start start" };
    table! {
        scrollSnapType: row(
            "both mandatory", "none", scroller(false, Vec::new(), aligned, PLACE),
        ).css("scroll-snap-type"),
        scrollSnapAlign: row(
            "end end", "start start", scroller(true, snapped(), Vec::new(), PLACE),
        )
        .css("scroll-snap-align")
        .unless("none none", "start start")
        .unless("none end", "start start")
        .unless("end none", "start start"),
        initialScrollTarget: row(
            "nearest", "none", scroller(true, Vec::new(), Vec::new(), PLACE),
        ).css("scroll-initial-target"),
    }
}

fn small_box(background: &str, style: Vec<Decl>) -> SceneNode {
    let own = style! {
        position: "absolute", width: "40px", height: "20px", background: background,
    };
    div(over(own, style))
}

fn containing(children: impl IntoIterator<Item = SceneNode>) -> SceneNode {
    let block = div(style! {
        position: "relative", width: "160px", height: "100px", background: "#eeeeee",
    });
    stage([block.with(children)])
}

/// A 160x100 containing block with the anchor `--a` at `at` and a red box placed against it.
fn anchored(
    on_anchor: bool,
    anchor: Vec<Decl>,
    placed: Vec<Decl>,
    (left, top): (i32, i32),
    size: &str,
) -> SceneNode {
    let named = style! {
        left: format!("{left}px"), top: format!("{top}px"), anchorName: "--a",
    };
    let mut named = small_box("#8888cc", over(named, anchor));
    let red = style! { width: size, height: size, placementAnchor: "--a" };
    let mut red = small_box("#cc4444", over(red, placed));
    named.target = on_anchor;
    red.target = !on_anchor;
    containing([named, red])
}

/// Two anchors `--a`, the later in a group, and a box after the group placed against `--a`. An
/// anchor must come before the box; the box takes the later one unless the group scopes it.
fn scoped() -> SceneNode {
    let anchor = |background: &str, left: &str, top: &str| {
        small_box(
            background,
            style! { left: left, top: top, anchorName: "--a" },
        )
    };
    containing([
        anchor("#88cc88", "90px", "50px"),
        div(style! { height: "50px" })
            .target()
            .with([anchor("#8888cc", "10px", "10px")]),
        small_box(
            "#cc4444",
            style! {
                width: "20px", height: "20px", placementAnchor: "--a",
                placementArea: "bottom right",
            },
        ),
    ])
}

fn anchor_rows() -> Table {
    let area = || style! { placementArea: "bottom right" };
    let near = (70, 40);
    let corner = || anchored(false, Vec::new(), area(), (100, 60), "40px");
    let ordered = style! {
        placementArea: "top center",
        placementFallbacks: "center left, center right, bottom center",
    };
    table! {
        anchorName: row(
            "--a", "none",
            anchored(true, style! { anchorName: "none" }, area(), near, "20px"),
        ).css("anchor-name"),
        // `all` scopes `--a` as the value does.
        anchorScope: row("--a", "none", scoped()).css("anchor-scope").unless("all", "none"),
        placementAnchor: row(
            "--a", "none", anchored(false, Vec::new(), area(), near, "20px"),
        ).css("position-anchor"),
        placementArea: row(
            "bottom right", "top left",
            anchored(false, Vec::new(), Vec::new(), near, "20px"),
        ).css("position-area"),
        // The bottom right area of an anchor near the corner is too small for the 40px box;
        // only the area flipped in both axes holds it.
        placementFallbacks: row("flip-block flip-inline", "none", corner())
            .css("position-try-fallbacks"),
        // Above the anchor is too low for the 24px box. In order, the first fallback with room
        // is left of the anchor; by most height it is below. In horizontal writing the block
        // size is the height.
        placementFallbackOrder: row(
            "most-height", "normal",
            anchored(false, style! { height: "30px" }, ordered, (100, 20), "24px"),
        )
        .css("position-try-order")
        .unless("most-block-size", "normal"),
        placementVisibility: row("no-overflow", "always", corner()).css("position-visibility"),
    }
}

pub fn rows() -> Table {
    [scroll_rows(), side_rows(), anchor_rows()]
        .into_iter()
        .flatten()
        .collect()
}
