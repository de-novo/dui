//! Boxes: corner shapes and radii, raised cards, border and mask images, reflections, border
//! shapes, decoration breaks, table cells, resizers, clip margins and gap dividers (CSS
//! Backgrounds 3/4, CSS Borders 4, CSS Overflow 4, CSS Gap Decorations 1).
use super::{Case, Row, Table, layout::shape_css, row, side, small_length};
use crate::{
    css::{amount, length_css, scalar, text, word},
    scene::{Decl, SceneNode, decl, div, el, px},
    scenes::{over, stage, tracks},
    style, table,
};
use serde_json::{Value, json};

fn card(own: Vec<Decl>) -> SceneNode {
    let base = style! {
        position: "absolute", left: "20px", top: "12px", width: "120px", height: "70px",
        background: "#ddddff",
    };
    stage([div(over(base, own)).target()])
}

fn framed() -> Vec<Decl> {
    style! { borderWidth: "4px", borderStyle: "solid", borderColor: "#aa0000" }
}

/// An edge of `width` in one colour around a box.
fn edge(width: &str, color: &str) -> Vec<Decl> {
    style! { borderWidth: width, borderStyle: "solid", borderColor: color }
}

fn corner_rows() -> Table {
    let mut rows = Vec::new();
    for corner in ["TopLeft", "TopRight", "BottomRight", "BottomLeft"] {
        let css = side(corner);
        // CSS Borders 4 §corner-shape: a number is the exponent of a superellipse.
        let name = format!("corner-{css}-shape");
        let round = framed().into_iter().chain(style! { borderRadius: "30px" });
        let shape = row("notch", 1, card(round.collect()))
            .numbers(-1.0, 2.0)
            .draw(move |case| {
                let own = text(&case.value["value"]);
                let number = case.value["kind"] == "number";
                let shape = if number {
                    format!("superellipse({own})")
                } else {
                    own
                };
                vec![format!("{name}: {shape}")]
            })
            .named("corner shape");
        rows.push((format!("corner{corner}Shape"), shape));
        // CSS Backgrounds 3 §4.1: a corner's vertical radius after its horizontal one.
        let across = format!("border{corner}Radius");
        let name = format!("border-{css}-radius");
        let round = framed().into_iter().chain([decl(&across, "40px")]);
        let radius = row("12px", "2px", card(round.collect()))
            .draw(move |case| {
                let horizontal = case.own(&across).or_else(|| case.own("borderRadius"));
                let horizontal = horizontal.map_or(Some("0px".to_owned()), |own| scalar(Some(own)));
                match (horizontal, scalar(Some(case.value))) {
                    (Some(x), Some(y)) if y == "auto" => vec![format!("{name}: {x}")],
                    (Some(x), Some(y)) => vec![format!("{name}: {x} {y}")],
                    _ => Vec::new(),
                }
            })
            .named("border radius");
        rows.push((format!("border{corner}RadiusY"), radius));
    }
    rows
}

/// A Material 3 elevation level (dp) with Material Web's shadows of it.
struct Level {
    height: f64,
    /// Offset and blur.
    key: [i32; 2],
    /// Offset, blur and spread.
    ambient: [i32; 3],
}

const fn level(height: f64, key: [i32; 2], ambient: [i32; 3]) -> Level {
    Level {
        height,
        key,
        ambient,
    }
}

const LEVELS: [Level; 5] = [
    level(1.0, [1, 2], [1, 3, 1]),
    level(3.0, [1, 2], [2, 6, 2]),
    level(6.0, [1, 3], [4, 8, 3]),
    level(8.0, [2, 3], [6, 10, 4]),
    level(12.0, [4, 4], [8, 12, 6]),
];

/// CSS pixels per unit of the elevation units whose length is fixed in the cell's scene: `pt`
/// is 4/3 px (CSS Values 4 §6.2), `rem` the root's initial `medium` font size of 16px, `em` the
/// scene's 20px font, `dp` one CSS pixel and `sp` one CSS pixel times the font scale 1.5 every
/// cell renders at. The other font units depend on the font's metrics and the screen units on
/// the view, so the reference has no level for them.
fn elevation_px(unit: &str) -> Option<f64> {
    Some(match unit {
        "px" | "dp" => 1.0,
        "sp" => 1.5,
        "pt" => 4.0 / 3.0,
        "rem" => 16.0,
        "em" => 20.0,
        _ => return None,
    })
}

/// The shadows of the box's elevation level from the levels' light. CSS has no shadow of a
/// light source (`elevationLight: window` or `overhead`), whose band fades by a falloff of its
/// own rather than a blur, so a box under one gets no shadow of this row.
fn elevation_css(case: &Case) -> Option<String> {
    let light = case.own("elevationLight");
    if light.is_some() && word(light) != Some("levels") {
        return None;
    }
    let own = case
        .own("elevation")
        .filter(|own| own["kind"] == "length")?;
    let height = amount(own) * elevation_px(own["unit"].as_str()?)?;
    let level = LEVELS
        .iter()
        .find(|level| (level.height - height).abs() < 1e-3)?;
    let mix = |property: &str, share: i32| {
        let own = case.own(property).filter(|own| own["kind"] == "color");
        let base = own.map_or_else(|| "#000000".to_owned(), |own| text(&own["value"]));
        format!("color-mix(in srgb, {base} {share}%, transparent)")
    };
    let ([key_y, key_blur], [y, blur, spread]) = (level.key, level.ambient);
    Some(format!(
        "box-shadow: 0px {y}px {blur}px {spread}px {}, 0px {key_y}px {key_blur}px 0px {}",
        mix("elevationAmbientColor", 15),
        mix("elevationSpotColor", 30)
    ))
}

fn raised_rows() -> Table {
    let raised = |own: Vec<Decl>| {
        let base = style! { background: "#ffffff", borderRadius: "12px" };
        card(over(base, own))
    };
    let high = || raised(style! { elevation: "12px" });
    let rows: Table = table! {
        // Level 6, with the contrast twice as long at level 12. A unit without a fixed length
        // keeps the shared small length.
        elevation: row("6px", "1px", raised(Vec::new()))
            .amounts(|unit| {
                Some(elevation_px(unit).map_or_else(|| small_length(unit), |factor| 6.0 / factor))
            })
            .times(2.0),
        elevationSpotColor: row("#0000ff", "#ff0000", high()),
        // The levels' light against a window's, which the reference cannot draw: the cells
        // show that an inherited or token light of levels draws the level's shadows.
        elevationLight: row("levels", "window", high()),
        elevationAmbientColor: row("#ff0000", "#00aa00", high()),
    };
    let finish = |row: Row| {
        row.draw(|case| elevation_css(case).into_iter().collect())
            .mapping("adapter writes the published Material elevation level as two CSS box shadows")
    };
    rows.into_iter()
        .map(|(property, row)| (property, finish(row)))
        .collect()
}

fn edges(amount: i32) -> Value {
    json!({ "top": amount, "right": amount, "bottom": amount, "left": amount })
}

fn nine_slice(angle: i32, colors: [&str; 2], slice: i32, repeat: &str) -> Value {
    json!({
        "kind": "nineSlice",
        "source": {
            "kind": "linearGradient",
            "angle": angle,
            "stops": colors.map(|color| json!({ "color": color })),
        },
        "slice": edges(slice),
        "width": edges(1),
        "outset": edges(0),
        "repeat": { "x": repeat, "y": repeat },
    })
}

/// CSS Backgrounds 3 §6: the parts of a nine-slice image as border image longhands.
fn nine_slice_css(prefix: &str, value: &Value) -> Vec<String> {
    if let Some(word) = word(Some(value)) {
        return vec![format!("{prefix}: {word}")];
    }
    let Some(source) = crate::css::gradient_css(&value["source"]) else {
        return Vec::new();
    };
    let sides = |part: &str| {
        let sides = ["top", "right", "bottom", "left"];
        sides.map(|side| text(&value[part][side])).join(" ")
    };
    let fill = if value["fill"] == true { " fill" } else { "" };
    let repeat = &value["repeat"];
    vec![
        format!("{prefix}-source: {source}"),
        format!("{prefix}-slice: {}{fill}", sides("slice")),
        format!("{prefix}-width: {}", sides("width")),
        format!("{prefix}-outset: {}", sides("outset")),
        format!(
            "{prefix}-repeat: {} {}",
            text(&repeat["x"]),
            text(&repeat["y"])
        ),
    ]
}

/// An inset of the same length on every side.
pub fn inset(amount: i32) -> Value {
    json!({ "kind": "clipShape", "clips": [{ "shape": { "inset": {
        "top": px(amount), "right": px(amount), "bottom": px(amount), "left": px(amount),
    } } }] })
}

fn image_rows() -> Table {
    let bordered = || card(edge("12px", "#888888"));
    // Filled: an unfilled mask hides the middle, and with it a whole parent of the inherit cell.
    let mut mask = nine_slice(90, ["#000000", "#00000000"], 10, "stretch");
    mask["fill"] = true.into();
    let reflection = |direction: &str, offset: i32| json!({ "kind": "reflection", "direction": direction, "offset": px(offset) });
    let reflected = div(style! { width: "60px", height: "40px", background: "#ff8000" });
    table! {
        borderImage: row(
            nine_slice(45, ["#ff0000", "#0000ff"], 10, "stretch"),
            nine_slice(0, ["#00aa00", "#ffcc00"], 4, "repeat"),
            bordered(),
        )
        .draw(|case| nine_slice_css("border-image", case.value))
        .named("border-image"),
        maskBorder: row(
            mask, nine_slice(0, ["#000000", "#00000020"], 4, "repeat"), bordered(),
        )
        .draw(|case| nine_slice_css("-webkit-mask-box-image", case.value))
        .named("-webkit-mask-box-image"),
        reflection: row(
            reflection("below", 4), reflection("right", 2),
            stage([reflected.target().text("Ag")]),
        )
        .draw(|case| {
            let own = case.value;
            let css = match word(Some(own)) {
                // Chrome's `-webkit-box-reflect` does not parse `none`, its initial value.
                Some("none") => "initial".to_owned(),
                Some(word) => word.to_owned(),
                None if own["kind"] == "reflection" => {
                    format!("{} {}", text(&own["direction"]), length_css(&own["offset"]))
                }
                None => return Vec::new(),
            };
            vec![format!("-webkit-box-reflect: {css}")]
        })
        .named("-webkit-box-reflect"),
        boxShape: row(inset(16), inset(4), card(edge("6px", "#0000aa")))
            .draw(|case| shape_css("border-shape", case))
            .named("border-shape"),
    }
}

fn flow_rows() -> Table {
    let cell = || {
        let size = style! { background: "#ddddff", width: "40px", height: "24px" };
        el("td", edge("2px", "#0000aa")).and(size)
    };
    let table_row = |cells: [SceneNode; 2]| el("tr", Vec::new()).with(cells);
    let grid = el("table", style! { borderCollapse: "separate" }).with([el("tbody", Vec::new())
        .with([
            table_row([cell().text("A"), cell()]),
            table_row([cell(), cell().text("B")]),
        ])]);
    let broken = el("span", style! { background: "#ffdd88" })
        .and(framed())
        .and(style! { borderRadius: "8px", paddingStart: "8px", paddingEnd: "8px" })
        .text("one two three");
    let lines = div(style! { width: "120px", lineHeight: "36px" });
    table! {
        boxDecorationBreak: row("clone", "slice", stage([lines.with([broken.target()])]))
            .css("box-decoration-break"),
        emptyCells: row("hide", "show", stage([grid.target()])).css("empty-cells"),
        // Chrome draws the same corner grip for one axis as for both.
        resizeHandle: row("both", "none", card(style! {
            overflowX: "hidden", overflowY: "hidden", borderWidth: "1px", borderStyle: "solid",
        }))
            .css("resize")
            .unless("horizontal", "none")
            .unless("vertical", "none"),
    }
}

/// CSS Overflow 4 §overflow-clip-margin: a box, then a length.
fn clip_margin_css(case: &Case) -> Vec<String> {
    let clip = case.word("overflowClipBox");
    let margin = case.text("overflowClipMargin");
    let margin = margin.as_deref();
    if clip == Some("inherit") && matches!(margin, None | Some("inherit")) {
        return vec!["overflow-clip-margin: inherit".to_owned()];
    }
    vec![format!(
        "overflow-clip-margin: {} {}",
        clip.unwrap_or("padding-box"),
        margin.unwrap_or("0px")
    )]
}

fn clip_rows() -> Table {
    let clipped = |own: Vec<Decl>| {
        let port = div(style! {
            marginStart: "30px", marginTop: "20px", width: "60px", height: "40px",
            paddingTop: "6px", paddingStart: "6px", background: "#ddddff", overflowX: "clip",
            overflowY: "clip",
        });
        let content = div(style! {
            marginStart: "-40px", marginTop: "-40px", width: "160px", height: "100px",
            background: "#ff8000",
        });
        stage([port.and(own).target().with([content])])
    };
    table! {
        overflowClipMargin: row("10px", "2px", clipped(Vec::new()))
            .small_lengths()
            .draw(clip_margin_css)
            .named("overflow-clip-margin"),
        overflowClipBox: row(
            "content-box", "border-box", clipped(style! { overflowClipMargin: "4px" }),
        )
            .draw(clip_margin_css)
            .named("overflow-clip-margin"),
    }
}

/// At the container edge a cap has no crossing gap. Keep only the middle segment, with no other
/// visible segment touching either end (CSS Gaps §3.3).
fn interior_caps(column: bool) -> SceneNode {
    let grid = div(style! {
        display: "grid", width: "150px",
        gridTemplateColumns: tracks([px(30), px(30), px(30)]),
        gridTemplateRows: tracks([px(20), px(20), px(20)]),
        columnGap: "30px", rowGap: "20px",
        columnDividerVisibility: "between", rowDividerVisibility: "between",
        columnDividerBreak: "intersection", rowDividerBreak: "intersection",
        columnDividerStyle: "solid", rowDividerStyle: "solid",
        columnDividerWidth: "4px", rowDividerWidth: "4px",
        columnDividerColor: "#0000aa", rowDividerColor: "#cc0000",
    });
    let item = |line: i32, fill: &str| {
        let (across, down) = if column { (line, 2) } else { (2, line) };
        div(style! { gridColumnStart: across, gridRowStart: down, background: fill })
    };
    stage([grid.target().with([item(1, "#ddddff"), item(2, "#ffdddd")])])
}

fn divided(own: Vec<Decl>, items: usize) -> SceneNode {
    let grid = style! {
        display: "grid", gridTemplateColumns: tracks([px(40), px(40), px(40)]),
        rowGap: "14px", columnGap: "14px", width: "148px", marginTop: "6px",
        marginStart: "6px",
        columnDividerStyle: "solid", columnDividerWidth: "4px", columnDividerColor: "#0000aa",
        rowDividerStyle: "solid", rowDividerWidth: "4px", rowDividerColor: "#cc0000",
    };
    let item = |index| {
        let fill = if index % 2 == 1 { "#ffdddd" } else { "#ddddff" };
        div(style! { height: "24px", background: fill })
    };
    stage([div(over(grid, own)).target().with((0..items).map(item))])
}

/// The properties of the dividers of one axis: `rowDividerInsetCapStart` is
/// `row-rule-inset-cap-start`.
fn axis_rows(axis: &str) -> Table {
    let css = |part: &str| format!("{axis}-rule-{part}");
    let model = |part: &str| format!("{axis}Divider{part}");
    let own = |part: &str, value: &str| decl(&model(part), value);
    let junctions = vec![
        own("InsetJunctionStart", "4px"),
        own("InsetJunctionEnd", "4px"),
    ];
    let mut rows = vec![
        (
            model("Width"),
            row("8px", "2px", divided(Vec::new(), 6)).css(&css("width")),
        ),
        (
            model("Style"),
            row("dashed", "solid", divided(vec![own("Width", "6px")], 6)).css(&css("style")),
        ),
        (
            model("Color"),
            row("#00aa00", "#ff8800", divided(Vec::new(), 6)).css(&css("color")),
        ),
        // Junction insets show where a divider breaks; Chrome draws `normal` as `none` in a
        // grid.
        (
            model("Break"),
            row("intersection", "none", divided(junctions, 6)).css(&css("break")),
        ),
        // An empty last cell: `between` leaves out the segments beside it.
        (
            model("Visibility"),
            row("between", "all", divided(Vec::new(), 5)).css(&css("visibility-items")),
        ),
    ];
    let parts = [
        "InsetCapStart",
        "InsetCapEnd",
        "InsetJunctionStart",
        "InsetJunctionEnd",
    ];
    for part in parts {
        let scene = divided(vec![own("Break", "intersection")], 6);
        let mut inset = row("6px", "-4px", scene)
            .css(&css(&side(part)))
            .small_lengths();
        if part.starts_with("InsetCap") {
            let column = axis == "column";
            // The 4px rule loses another 30% of its crossing gap at the contrast value.
            let least = 4 * if column { 6 } else { 9 };
            inset = inset.on_percent(interior_caps(column), least);
        }
        rows.push((model(part), inset));
    }
    rows
}

pub fn rows() -> Table {
    let mut rows = table! {
        dividerOverlap: row("column-over-row", "row-over-column", divided(Vec::new(), 6))
            .css("rule-overlap"),
    };
    for table in [
        corner_rows(),
        raised_rows(),
        image_rows(),
        flow_rows(),
        clip_rows(),
        axis_rows("column"),
        axis_rows("row"),
    ] {
        rows.extend(table);
    }
    rows
}
