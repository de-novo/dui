//! Layout: containment, column breaks and rows of columns, orphans and widows, and the shapes
//! text wraps around (CSS Containment 2/3, CSS Fragmentation 3, CSS Multi-column 2, CSS Shapes
//! 1). The scenes are those of the pictures in `src/pictures.ts`.
use super::{Case, Table, images::image_css, is_screen_unit, row, small_length};
use crate::{
    Result,
    css::{js, word},
    reference::clip_shape_css,
    scene::{Decl, SceneNode, div, el},
    scenes::stage,
    style, table, values,
};
use serde_json::json;

const WORDS: &str = "aa bb cc dd ee ff gg hh ii jj kk ll mm nn oo";

/// The CSS of a value that is a word or a basic shape.
pub fn shape_css(name: &str, case: &Case) -> Vec<String> {
    let own = word(Some(case.value)).map(str::to_owned);
    let css = own.or_else(|| clip_shape_css(case.value));
    css.map(|css| format!("{name}: {css}"))
        .into_iter()
        .collect()
}

fn contain_rows() -> Table {
    let filled = || {
        stage([div(style! { width: "120px", background: "#ddddff" })
            .target()
            .text("Ag jy")])
    };
    // Size containment sizes a shrink-to-fit box from these lengths instead of its content.
    let sized = |own: Vec<Decl>| {
        let base = style! {
            display: "inline-block", containment: "size", background: "#ddddff",
        };
        stage([div(base).and(own).target().text("Ag")])
    };
    table! {
        containment: row("size", "none", filled()).css("contain"),
        containedIntrinsicWidth: row("60px", "20px", sized(style! { height: "30px" }))
            .css("contain-intrinsic-width"),
        containedIntrinsicHeight: row("60px", "20px", sized(style! { width: "80px" }))
            .css("contain-intrinsic-height"),
        // `hidden` skips the content and contains the size; `auto` on screen draws as
        // `visible`. `visible` first: the inherit cell's parent is the stage, which `hidden`
        // would empty.
        contentVisibility: row("visible", "hidden", filled())
            .css("content-visibility")
            .unless("auto", "hidden"),
    }
}

fn blocks(count: usize) -> Vec<SceneNode> {
    let block = |index| {
        let fill = if index % 2 == 1 { "#ccccff" } else { "#ffcccc" };
        div(style! { height: "20px", background: fill, breakInside: "avoid" })
    };
    (0..count).map(block).collect()
}

fn column_rows() -> Table {
    let breaks = |before: usize, after: usize| {
        let columns = div(style! {
            columnCount: 3, columnGap: "10px", width: "150px", columnFill: "auto",
            height: "90px", background: "#eeeeee",
        });
        let target = div(style! { height: "20px", background: "#00aa00" }).target();
        stage([columns
            .with(blocks(before))
            .with([target])
            .with(blocks(after))])
    };
    let rows = |own: Vec<Decl>| {
        let columns = style! {
            width: "150px", columnCount: 2, columnGap: "10px", columnFill: "auto",
            rowGap: "6px", background: "#eeeeee",
        };
        stage([div(columns).and(own).target().with(blocks(7))])
    };
    table! {
        breakBefore: row("column", "auto", breaks(1, 4)).css("break-before"),
        breakAfter: row("column", "auto", breaks(2, 3)).css("break-after"),
        // `auto` first: Chrome wraps the columns of a box whose parent has a column height.
        columnHeight: row("auto", "40px", rows(Vec::new())).css("column-height"),
        // With a column height, `auto` wraps the columns into rows as `wrap` does.
        columnWrap: row("nowrap", "wrap", rows(style! { columnHeight: "40px" }))
            .css("column-wrap"),
    }
}

fn line_rows() -> Table {
    let columns = |width: &str| {
        div(style! {
            columnCount: 2, columnGap: "14px", width: width, columnFill: "auto",
            height: "96px", background: "#eeeeee",
        })
    };
    // One line fits under the block in the first column; the paragraph's other lines follow.
    let orphans = columns("114px").with([
        div(style! { height: "70px", background: "#ffcccc" }),
        div(Vec::new()).target().text("aa bb cc dd ee ff gg"),
    ]);
    let widows = columns("150px").with([div(Vec::new()).target().text(WORDS)]);
    table! {
        minimumLinesBeforeBreak: row(3, 1, stage([orphans]))
            .css("orphans")
            .numbers(3.0, 1.0),
        minimumLinesAfterBreak: row(4, 1, stage([widows]))
            .css("widows")
            .numbers(4.0, 1.0),
    }
}

fn shape_rows() -> Result<Table> {
    let wrapped = |own: Vec<Decl>| {
        let float = div(style! { float: "left", width: "70px", height: "70px" });
        let block = style! { width: "150px", fontSize: "14px", lineHeight: "16px" };
        stage([div(block).with([
            float.and(own).target(),
            el("span", Vec::new()).text(&format!("{WORDS} {WORDS}")),
        ])])
    };
    let circle = || values::clip_shape("circle");
    // A gradient from opaque at the start of the box to clear at its end.
    let ramp = json!({
        "kind": "image",
        "paint": {
            "kind": "linearGradient",
            "angle": 90,
            "stops": [
                { "color": "#000000", "start": { "value": 0, "unit": "percent" } },
                { "color": "#00000000", "start": { "value": 100, "unit": "percent" } },
            ],
        },
    });
    Ok(table! {
        wrapShape: row(circle()?, values::clip_shape("inset")?, wrapped(Vec::new()))
            .draw(|case| match image_css(case.value) {
                Some(image) => vec![format!("shape-outside: {image}")],
                None => shape_css("shape-outside", case),
            })
            .named("shape-outside"),
        // Small margins: a wide one pushes every line past the float alike.
        wrapShapeMargin: row("12px", "2px", wrapped(style! { wrapShape: circle()? }))
            .css("shape-margin")
            .amounts(|unit| Some(if unit == "percent" { 4.0 } else { small_length(unit) }))
            .times(2.0),
        // CSS Shapes 1 §6.2: the alpha a pixel of the image needs to be in the float area. A
        // ramp from opaque to clear ends the area earlier for a higher threshold.
        wrapShapeImageThreshold: row(0.6, 0.3, wrapped(style! { wrapShape: ramp }))
            .css("shape-image-threshold")
            .numbers(0.6, 0.3),
    })
}

/// Margins dropped at a block container's edges (CSS Box 4 `margin-trim`) and the least number
/// of lines of a balanced flex row (CSS Flexbox 2 `flex-line-count`).
fn edge_rows() -> Table {
    let trimmed = div(style! { display: "flow-root", width: "120px", background: "#ddddff" }).with(
        [div(style! {
            height: "20px", marginTop: "16px", marginBottom: "24px", background: "#d04020",
        })],
    );
    // Five 40px items in 150px: two lines at least, balanced as three and two.
    let balanced = div(style! {
        display: "flex", wrap: "balance", width: "150px", background: "#ddddff",
    })
    .with((0..5).map(|index| {
        let fill = if index % 2 == 1 { "#2060d0" } else { "#d04020" };
        div(style! { width: "40px", height: "16px", background: fill })
    }));
    table! {
        marginTrim: row("block-start block-end", "none", stage([trimmed.target()]))
            .css("margin-trim")
            .unless("none", "block-start"),
        balancedLineCount: row(3, 2, stage([balanced.target()]))
            .css("flex-line-count")
            .numbers(3.0, 2.0),
    }
}

/// Lengths of a frame larger than the 20px box and smaller than the 100px page in both views
/// and every unit: 48px in absolute and font units, a fraction of the views' sides otherwise.
fn interactive_length(unit: &str) -> f64 {
    match unit {
        "px" | "dp" | "sp" | "q" => 48.0,
        "pt" => 36.0,
        "cm" => 1.2,
        "mm" => 12.0,
        "in" => 0.5,
        "pc" => 3.0,
        // About half a font size each.
        "ex" | "ch" | "rex" | "rch" => 5.0,
        // The views are 390 and 1440 wide and 844 and 920 tall.
        _ if is_screen_unit(unit) => {
            let tall = ["h", "b", "max"].iter().any(|end| unit.ends_with(end));
            if tall { 5.0 } else { 6.0 }
        }
        _ => 2.4,
    }
}

/// The frame a control takes part in layout with (Flutter `MaterialTapTargetSize.padded`,
/// Compose `minimumInteractiveComponentSize`): at least the size on each side, the control
/// centered in it at its own size. A block of a fixed width in flow keeps its place at the
/// start of the frame, so the reference writes the frame as block margins of half the room.
fn interactive_rows() -> Table {
    let control = stage([
        div(style! { width: "20px", height: "20px", background: "#d04020" }).target(),
        div(style! { height: "10px", background: "#2060d0" }),
    ]);
    table! {
        minInteractiveSize: row("48px", "0px", control)
            .amounts(|unit| Some(interactive_length(unit)))
            .over(2.0)
            .draw(|case| {
                let height = js(case.px("height").unwrap_or(0.0));
                let size = case.text("minInteractiveSize");
                size.map(|size| {
                    format!("margin-block: max(0px, calc(({size} - {height}px) / 2))")
                })
                .into_iter()
                .collect()
            })
            .mapping("construction of a centering flex frame of at least the size around the control"),
    }
}

pub fn rows() -> Result<Table> {
    let mut rows = shape_rows()?;
    for table in [
        contain_rows(),
        column_rows(),
        line_rows(),
        edge_rows(),
        interactive_rows(),
    ] {
        rows.extend(table);
    }
    Ok(rows)
}
