//! The line strut (Flutter `StrutStyle`): every line box of a block starts with a strut of the
//! strut's font and line height, the least height of each line, or with `exact` its height. CSS
//! starts every line box with a strut of the block's own font and line height (CSS 2.1
//! §10.8.1), so the reference gives the block the strut's font and line height and writes the
//! text in a span of the text's own font. An `exact` strut gives that span a line height of 0,
//! so only the strut sizes the lines.
use super::{Case, Row, Table, is_screen_unit, row};
use crate::{
    Result,
    css::{amount, js, word},
    scene::{Decl, SceneNode, div},
    scenes::{over, stage},
    style, table,
};
use serde_json::Value;

/// A value of the strut that is not `auto`.
fn set<'a>(case: &'a Case, property: &str) -> Option<&'a Value> {
    case.own(property)
        .filter(|own| word(Some(own)) != Some("auto"))
}

fn number(value: &Value) -> Option<f64> {
    (value["kind"] == "number").then(|| amount(value))
}

fn exact(case: &Case) -> bool {
    case.word("lineStrutMode") == Some("exact")
}

/// Whether the element's lines have a strut of their own.
fn active(case: &Case) -> bool {
    let own = [
        "lineStrutFontFamily",
        "lineStrutFontSize",
        "lineStrutFontWeight",
        "lineStrutFontStyle",
        "lineStrutLineHeight",
    ];
    exact(case) || own.iter().any(|property| set(case, property).is_some())
}

/// The strut's CSS line height, if it has one of its own: `normal` takes the font's own
/// leading, and a height in font sizes takes a leading in font sizes added to it. `Err` where
/// CSS has none.
fn line_height(case: &Case) -> std::result::Result<Option<String>, ()> {
    let Some(height) = set(case, "lineStrutLineHeight") else {
        return Ok(None);
    };
    let leading = case
        .own("lineStrutLeading")
        .filter(|own| own["kind"] != "keyword");
    match (height["kind"] == "keyword", leading) {
        (true, None) => Ok(Some("normal".to_owned())),
        (false, Some(leading)) => {
            let sum = number(height).zip(number(leading)).ok_or(())?;
            Ok(Some(js(sum.0 + sum.1)))
        }
        _ => Err(()),
    }
}

/// How far the text moves down from where CSS, which shares the leading out evenly, puts it:
/// the part of the leading above it past half, in pixels of a pixel strut font size. The share
/// of the leading above the text is the strut's own, or else the text's.
fn text_shift(case: &Case) -> Option<f64> {
    let share = set(case, "lineStrutLeadingDistribution")
        .or_else(|| case.own("leadingDistribution"))
        .map_or(Some(0.5), number)?;
    if share == 0.5 {
        return Some(0.0);
    }
    let leading = number(case.own("lineStrutLeading")?)?;
    let size = if set(case, "lineStrutFontSize").is_some() {
        case.px("lineStrutFontSize")?
    } else {
        case.px("fontSize")?
    };
    Some((share - 0.5) * leading * size)
}

/// Whether the strut's font size counts from the element's own font or line height, which CSS
/// `font-size` takes from the parent instead.
fn own_font_relative(case: &Case) -> bool {
    let relative = |length: &Value| {
        let unit = length["unit"].as_str().unwrap_or_default();
        ["em", "ex", "ch", "cap", "ic", "lh", "percent"].contains(&unit)
    };
    case.own("lineStrutFontSize").is_some_and(|size| {
        relative(size)
            || ["min", "preferred", "max"]
                .iter()
                .any(|part| relative(&size[*part]))
    })
}

/// The strut's font and line height, or nothing where CSS has none.
fn strut_css(case: &Case) -> Option<Vec<String>> {
    if !active(case) {
        return Some(Vec::new());
    }
    let height = line_height(case).ok()?;
    text_shift(case)?;
    let mut out = Vec::new();
    for (property, name) in [
        ("lineStrutFontFamily", "font-family"),
        ("lineStrutFontSize", "font-size"),
        ("lineStrutFontWeight", "font-weight"),
        ("lineStrutFontStyle", "font-style"),
    ] {
        let own = set(case, property).and_then(|_| case.text(property));
        out.extend(own.map(|own| format!("{name}: {own}")));
    }
    out.extend(height.map(|height| format!("line-height: {height}")));
    Some(out)
}

/// The text in a span of its own font, under the strut the block's CSS starts lines with. A
/// strut font size that counts from the element's own font goes on an inner block, whose parent
/// the element is.
fn strut_text(text: &str, case: &Case) -> String {
    let (Some(strut), Some(shift), true) = (strut_css(case), text_shift(case), active(case)) else {
        return text.to_owned();
    };
    let own =
        |property: &str, initial: &str| case.text(property).unwrap_or_else(|| initial.to_owned());
    let height = if exact(case) {
        "0".to_owned()
    } else {
        own("lineHeight", "normal")
    };
    let mut css = vec![
        format!("font-family: {}", own("fontFamily", "initial")),
        format!("font-size: {}", own("fontSize", "medium")),
        format!("font-weight: {}", own("fontWeight", "normal")),
        format!("font-style: {}", own("fontStyle", "normal")),
        format!("line-height: {height}"),
    ];
    if shift != 0.0 {
        css.push("position: relative".to_owned());
        css.push(format!("top: {}px", js(shift)));
    }
    let span = format!("<span style=\"{}\">{text}</span>", css.join("; "));
    if own_font_relative(case) {
        format!("<div style=\"{}\">{span}</div>", strut.join("; "))
    } else {
        span
    }
}

/// Lengths of a strut taller than the text's 15px lines in both views and every unit, and
/// shorter than the stage at its widest. Their contrast is half as long.
fn strut_length(unit: &str) -> f64 {
    match unit {
        "px" | "dp" | "sp" => 30.0,
        "pt" => 22.0,
        "em" | "rem" | "lh" | "rlh" | "ic" => 1.5,
        _ if is_screen_unit(unit) => 6.0,
        _ => 3.0,
    }
}

/// One line of text, or two, in a 150px box of 12px text on 15px lines.
fn strut_scene(style: Vec<Decl>, text: &str) -> SceneNode {
    let own = style! {
        width: "150px", background: "#ddddff", fontSize: "12px", lineHeight: "15px",
    };
    stage([div(over(own, style)).target().text(text)])
}

fn strut(row: Row) -> Row {
    row.named("strut of the block's font and line height")
        .draw(|case| {
            let css = strut_css(case).filter(|_| !own_font_relative(case));
            css.unwrap_or_default()
        })
        .on_text(strut_text)
}

pub fn rows() -> Result<Table> {
    let one = |style: Vec<Decl>| strut_scene(style, "Strut text");
    let sized = |style: Vec<Decl>| {
        let own = style! { lineStrutFontSize: "20px" };
        one(own.into_iter().chain(style).collect())
    };
    let families = sized(style! { lineStrutLineHeight: "normal" })
        .font("cell-boxes.ttf", "DuiCellBoxes")?
        .font("cell-math.ttf", "DuiCellMath")?;
    let short = style! {
        lineHeight: "30px", lineStrutFontSize: "14px", lineStrutLineHeight: 1,
        lineStrutLeading: 0,
    };
    let rows: Table = table! {
        // A strut one font size tall: lines as tall as its font, or the text's where it is
        // less.
        lineStrutFontSize: row("30px", "15px", one(style! {
            lineStrutLineHeight: 1, lineStrutLeading: 0,
        })).amounts(|unit| Some(strut_length(unit))).over(2.0).unless("auto", "30px"),
        lineStrutLineHeight: row(2, 1, sized(style! { lineStrutLeading: 0 }))
            .numbers(2.0, 1.0)
            .unless("auto", 2)
            .unless("normal", 2),
        lineStrutLeading: row(1, 0, sized(style! { lineStrutLineHeight: 1 })).numbers(1.0, 0.0),
        // A font size of leading, shared evenly or put below the text.
        lineStrutLeadingDistribution: row(0.5, 0, sized(style! {
            lineStrutLineHeight: 1, lineStrutLeading: 1,
        })).numbers(0.5, 0.0).unless("auto", 0),
        // A strut of the font's own line height: 1.5em in DuiCellMath (ascent 1.1em, descent
        // 0.4em), 1em in DuiCellBoxes, and the system's in system-ui. The model writes a family
        // as a quoted name.
        lineStrutFontFamily: row("\"DuiCellMath\"", "\"DuiCellBoxes\"", families)
            .unless("auto", "\"DuiCellMath\""),
        // A strut shorter than the text's own 30px lines: exactly its height, or at least it.
        lineStrutMode: row("exact", "minimum", strut_scene(
            short, "Two lines of some text in a box",
        )),
    };
    Ok(rows
        .into_iter()
        .map(|(property, row)| (property, strut(row)))
        .collect())
}
