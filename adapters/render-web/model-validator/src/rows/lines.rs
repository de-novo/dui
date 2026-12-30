//! Native text rules that CSS has no property for, each proved against a CSS construction of
//! its own that draws the platform's documented meaning: the room a box keeps for lines, bounds
//! on the line height, where the leading goes, spacing after paragraphs, glyphs stretched or
//! leaned, a strikethrough of its own color and style, a box as wide as its longest line, the
//! distance of the first and last baselines from the box edges, and how wide a text counts.
use super::{Case, Table, row};
use crate::{
    Result,
    css::{amount, is, js, word},
    scene::{Decl, SceneNode, div},
    scenes::{over, stage},
    style, table,
};

fn para(style: Vec<Decl>, text: &str) -> SceneNode {
    let own = style! {
        width: "150px", background: "#ddddff", fontSize: "16px", lineHeight: "20px",
    };
    stage([div(over(own, style)).target().text(text)])
}

fn number(case: &Case, property: &str) -> f64 {
    case.own(property)
        .filter(|own| own["kind"] == "number")
        .map_or(0.0, amount)
}

fn length(case: &Case, property: &str) -> Option<String> {
    let own = case.own(property);
    case.text(property)
        .filter(|_| is(own, "length") || is(own, "clamp"))
}

/// `NSParagraphStyle` minimum and maximum line height: the line height between them.
fn line_bounds_css(case: &Case) -> Vec<String> {
    let Some(height) = length(case, "lineHeight") else {
        return Vec::new();
    };
    let least = length(case, "minLineBoxHeight");
    let most = length(case, "maxLineBoxHeight");
    let height = match (least, most) {
        (Some(least), Some(most)) => format!("clamp({least}, {height}, {most})"),
        (Some(least), None) => format!("max({least}, {height})"),
        (None, Some(most)) => format!("min({height}, {most})"),
        (None, None) => return Vec::new(),
    };
    vec![format!("line-height: {height}")]
}

fn box_rows() -> Table {
    let longest = div(style! { background: "#ddddff", fontSize: "16px", whiteSpace: "pre" });
    table! {
        // Android `minLines`: the content box is at least that many line heights tall.
        minLines: row(3, 1, para(Vec::new(), "one line")).numbers(3.0, 1.0).draw(|case| {
            let lines = Some(number(case, "minLines")).filter(|lines| *lines > 0.0);
            let height = lines.map(|lines| format!("min-height: calc({} * 1lh)", js(lines)));
            height.into_iter().collect()
        }),
        // The lines stand 1px apart, so any least height draws them further apart.
        minLineBoxHeight: row("10px", "5px", para(
            style! { lineHeight: "1px" }, "two lines of text that wrap",
        )).small_lengths().draw(line_bounds_css).own_text(),
        // The lines stand 60px apart, so any small greatest height draws them closer.
        maxLineBoxHeight: row("10px", "5px", para(
            style! { lineHeight: "60px" }, "two lines of text",
        )).small_lengths().draw(line_bounds_css).own_text(),
        // Flutter `TextWidthBasis.longestLine`: lines ending at forced breaks set the width.
        textWidthBasis: row("longest-line", "available", stage([
            longest.target().text("short\na longer line"),
        ])).own_text().draw(|case| {
            let longest = word(Some(case.value)) == Some("longest-line");
            vec![format!("width: {}", if longest { "max-content" } else { "auto" })]
        }),
    }
}

fn glyph_rows() -> Table {
    let broken = para(style! { whiteSpace: "pre" }, "line one\nline two");
    table! {
        // Android `textScaleX`: glyphs and advances stretch from the start of the text.
        glyphScaleX: row(1.5, 1, para(Vec::new(), "Ag scale"))
            .numbers(1.5, 1.0)
            .on_text(|text, case| {
                let scale = number(case, "glyphScaleX");
                if scale == 0.0 || scale == 1.0 {
                    return text.to_owned();
                }
                format!("<span style=\"display: inline-block; white-space: nowrap; transform-origin: 0 0; transform: scaleX({})\">{text}</span>", js(scale))
            }),
        // `NSAttributedString` obliqueness: glyphs lean by that much per unit of height about
        // their baseline, the bottom of a box trimmed to the alphabetic baseline.
        glyphSkewX: row(0.3, 0, para(Vec::new(), "Ag lean"))
            .numbers(0.3, 0.0)
            .on_text(|text, case| {
                let skew = number(case, "glyphSkewX");
                if skew == 0.0 {
                    return text.to_owned();
                }
                format!("<span style=\"display: inline-block; text-box: trim-end text alphabetic; transform-origin: 0 100%; transform: skewX({}rad)\">{text}</span>", js(-skew.atan()))
            }),
        // Flutter `TextLeadingDistribution`: all of the leading above the glyphs (1) or below
        // them (0). The glyphs, trimmed to their text edges, stand at the end or the start of a
        // box one line height tall.
        leadingDistribution: row(1, 0, para(style! { lineHeight: "40px" }, "Ag"))
            .numbers(1.0, 0.0)
            .on_text(|text, case| {
                let share = case.own("leadingDistribution");
                if !is(share, "number") || number(case, "leadingDistribution") == 0.5 {
                    return text.to_owned();
                }
                format!("<span style=\"display: block; text-box: trim-both text text\">{text}</span>")
            })
            .draw(|case| {
                let share = case.own("leadingDistribution");
                let place = match number(case, "leadingDistribution") {
                    _ if !is(share, "number") => return Vec::new(),
                    1.0 => "flex-end",
                    0.0 => "flex-start",
                    _ => return Vec::new(),
                };
                vec![
                    "display: flex".to_owned(),
                    "flex-direction: column".to_owned(),
                    format!("justify-content: {place}"),
                    "height: 1lh".to_owned(),
                ]
            }),
        // `NSParagraphStyle.paragraphSpacing`: room after each line that ends a paragraph.
        paragraphSpacing: row("10px", "0px", broken).on_text(|text, case| {
            let Some(room) = length(case, "paragraphSpacing") else {
                return text.to_owned();
            };
            text.replace('\n', &format!("<span style=\"display: block; height: {room}\"></span>"))
        }),
    }
}

/// The decoration lines of an element, without a strikethrough, if it has one.
fn lines_but_through(case: &Case) -> Option<String> {
    let lines = case.word("textDecorationLine")?.split(' ');
    let (through, rest): (Vec<&str>, Vec<&str>) = lines.partition(|line| *line == "line-through");
    (!through.is_empty()).then(|| rest.join(" "))
}

/// The strikethrough as a decoration of the text of its own, the element keeping the rest.
fn line_through_rows() -> Table {
    let struck = || {
        para(
            style! {
                textDecorationLine: "underline line-through", textDecorationColor: "#0000ff",
            },
            "Struck text",
        )
    };
    let own = |value: &str, contrast: &str| {
        row(value, contrast, struck())
            .draw(|case| {
                let rest = lines_but_through(case);
                rest.map(|rest| if rest.is_empty() { "none".to_owned() } else { rest })
                    .map(|rest| format!("text-decoration-line: {rest}"))
                    .into_iter()
                    .collect()
            })
            .on_text(|text, case| {
                if lines_but_through(case).is_none() {
                    return text.to_owned();
                }
                let set = |property: &str| case.text(property).filter(|own| own != "auto");
                let color = set("lineThroughColor")
                    .or_else(|| case.text("textDecorationColor"))
                    .unwrap_or_else(|| "currentcolor".to_owned());
                let shape = set("lineThroughStyle")
                    .or_else(|| case.text("textDecorationStyle"))
                    .unwrap_or_else(|| "solid".to_owned());
                format!("<span style=\"text-decoration-line: line-through; text-decoration-color: {color}; text-decoration-style: {shape}\">{text}</span>")
            })
    };
    table! {
        lineThroughColor: own("#ff0000", "auto"),
        lineThroughStyle: own("wavy", "solid"),
    }
}

fn baseline_rows() -> Table {
    // Tiny glyphs, so that the offsets of every unit lie past their own baseline.
    let tiny = || para(style! { fontSize: "4px", lineHeight: "normal" }, "Ag");
    let without = |property: &'static str, css: &'static str| {
        move |case: &Case| {
            let offset = length(case, property);
            offset.map(|_| css.to_owned()).into_iter().collect()
        }
    };
    table! {
        // Android `firstBaselineToTopHeight`: an empty strut whose bottom is the first
        // baseline.
        firstBaselineOffset: row("20px", "none", tiny())
            .draw(without("firstBaselineOffset", "padding-top: 0px"))
            .on_text(|text, case| match length(case, "firstBaselineOffset") {
                Some(offset) => format!("<span style=\"display: inline-block; height: {offset}\"></span>{text}"),
                None => text.to_owned(),
            }),
        // Android `lastBaselineToBottomHeight`: a strut reaching that far below the last
        // baseline.
        lastBaselineOffset: row("20px", "none", tiny())
            .draw(without("lastBaselineOffset", "padding-bottom: 0px"))
            .on_text(|text, case| match length(case, "lastBaselineOffset") {
                Some(offset) => format!("{text}<span style=\"display: inline-block; height: {offset}; vertical-align: calc(-1 * {offset})\"></span>"),
                None => text.to_owned(),
            }),
    }
}

/// The last character of an escaped text, an entity counted as one.
fn last_character(text: &str) -> usize {
    let entity = text.rfind('&').filter(|start| {
        let name = &text[start + 1..];
        let name = name.strip_suffix(';').unwrap_or_default();
        let name = name.strip_prefix('#').unwrap_or(name);
        !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric())
    });
    let last = text.char_indices().next_back();
    entity.unwrap_or_else(|| last.map_or(0, |(start, _)| start))
}

/// The font size of a text of printable ASCII that a rounding applies to.
fn rounded_size(text: &str, case: &Case, property: &str) -> Option<f64> {
    case.word(property).filter(|own| *own != "none")?;
    let plain = text.chars().all(|c| ('!'..='~').contains(&c));
    case.px("fontSize").filter(|_| plain)
}

fn inline_block(width: f64, text: &str) -> String {
    format!(
        "<span style=\"display: inline-block; inline-size: {}px\">{text}</span>",
        js(width)
    )
}

/// How wide a text counts, where the platforms differ from CSS. The scenes are one line of a
/// cell font of boxes 0.6em wide without kerning, so a span boundary changes no advance and
/// the reference takes every width from the font's table.
fn width_rows() -> Result<Table> {
    let boxes = |scene: SceneNode| scene.font("cell-boxes.ttf", "DuiCellBoxes");
    let spaced = div(style! {
        display: "inline-block", background: "#d0d8f0", letterSpacing: "6px",
    });
    let sized = div(style! {
        display: "inline-block", background: "#d0d8f0", fontFamily: "DuiCellBoxes",
        fontSize: "15.1px",
    });
    let line = div(style! {
        fontFamily: "DuiCellBoxes", fontSize: "15.8px", color: "#2060d0",
    });
    Ok(table! {
        // Android leaves out the letter spacing after the last letter of a line, so a line of n
        // letters has n - 1 spacings. The reference writes the last letter of each line with no
        // letter spacing, which CSS adds after every letter it spaces (CSS Text 3 §8.2). The
        // box is as wide as its line and aligned to the end of the page: the trimmed spacing
        // shows as a narrower box and as its text further to the end.
        letterSpacingEdges: row("trim", "keep", boxes(stage([
            div(style! { textAlign: "end", fontFamily: "DuiCellBoxes" })
                .with([spaced.target().text("Trim")]),
        ]))?)
            .unless("keep", "trim")
            .named("construction of a block of the text with an end margin of minus the letter spacing")
            .on_text(|text, case| {
                if case.word("letterSpacingEdges") != Some("trim") {
                    return text.to_owned();
                }
                let trimmed = text.split('\n').map(|line| {
                    let (start, last) = line.split_at(last_character(line));
                    if last.is_empty() {
                        return String::new();
                    }
                    format!("{start}<span style=\"letter-spacing: 0\">{last}</span>")
                });
                trimmed.collect::<Vec<_>>().join("\n")
            }),
        // Android with font hinting rounds the advance of each glyph to a pixel of the screen,
        // one per px in the captures. The reference sets each letter in an inline block of its
        // rounded advance: at 15.8px a box advances 9.48px and takes 9px, so 8 letters end
        // 3.84px sooner. A whole px rounds as a device pixel does.
        glyphAdvanceRounding: row("device-pixel", "none", boxes(stage([
            line.target().text("Rounding"),
        ]))?)
            .unless("none", "device-pixel")
            .unless("whole", "none")
            .named("construction of a span per letter whose letter spacing adds what rounding its advance adds")
            .on_text(|text, case| {
                let Some(size) = rounded_size(text, case, "glyphAdvanceRounding") else {
                    return text.to_owned();
                };
                let width = (0.6 * size).round();
                text.chars()
                    .map(|letter| inline_block(width, &letter.to_string()))
                    .collect()
            }),
        // AppKit rounds the width a text takes up to a whole px or a pixel of the screen, which
        // the captures have one of per px: 4 letters at 15.1px are 36.24px wide and take 37px.
        textWidthRounding: row("whole", "none", boxes(stage([
            sized.target().text("Size"),
        ]))?)
            .unless("none", "whole")
            .unless("device-pixel", "none")
            .named("construction of an inline block of the text at its measured width rounded up")
            .on_text(|text, case| {
                let Some(size) = rounded_size(text, case, "textWidthRounding") else {
                    return text.to_owned();
                };
                let count = f64::from(u32::try_from(text.len()).unwrap_or(u32::MAX));
                inline_block((count * 0.6 * size - 1e-3).ceil(), text)
            }),
    })
}

pub fn rows() -> Result<Table> {
    let mut rows = width_rows()?;
    for table in [
        box_rows(),
        glyph_rows(),
        line_through_rows(),
        baseline_rows(),
    ] {
        rows.extend(table);
    }
    Ok(rows)
}
