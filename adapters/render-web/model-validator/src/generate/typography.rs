//! Reference text for the cell tables. The CSS on a paragraph uses its winning
//! declarations, but the glyphs inside it can have a different font or decoration.
use super::{Result, TEXT, Value, box_css, css, json, word};
use crate::shown::font::{BOXES, MATH};

pub(super) fn fonts(names: &[Value], model: &mut Value, spec: &mut Value) -> Result<()> {
    let mut faces = Vec::new();
    let mut rules = String::new();
    for name in names {
        let font = match word(name) {
            "DuiCellBoxes" => BOXES,
            "DuiCellMath" => MATH,
            other => return Err(format!("unknown cell font {other}").into()),
        };
        let (mut face, rule) = font.rule(" format(\"truetype\")")?;
        rules.push_str(&rule);
        faces.push(face["fontFaces"][0].take());
    }
    model["documentStyle"] = json!({"fontFaces":faces});
    for view in spec["views"].as_array_mut().ok_or("missing views")? {
        for key in ["referenceHtml", "baselineHtml"] {
            let html = names
                .iter()
                .fold(word(&view[key]).to_owned(), |html, name| {
                    html.replace(word(name), &format!("{}Reference", word(name)))
                });
            view[key] = json!(format!("<style>{rules}</style>{html}"));
        }
    }
    Ok(())
}

/// Taller than a 15px text line, but shorter than the stage for every unit.
pub(super) fn strut_length(unit: &str) -> f64 {
    match unit {
        "px" | "dp" | "sp" => 30.,
        "pt" => 22.,
        "em" | "rem" | "lh" | "rlh" | "ic" => 1.5,
        _ if unit.contains('v') || unit.starts_with("cq") => 6.,
        _ => 3.,
    }
}

fn dimension(v: &Value) -> bool {
    matches!(v["kind"].as_str(), Some("length" | "clamp"))
}

struct Strut {
    declarations: Vec<String>,
    relative: bool,
    shift: f64,
}

impl Strut {
    // A numeric line height includes an explicit leading. A normal height
    // already includes the font's leading. CSS cannot mix the two here.
    fn from(values: &Value) -> Result<Option<Self>> {
        let height = &values["lineStrutLineHeight"];
        let leading = &values["lineStrutLeading"];
        let line = match (
            height["value"].as_str(),
            height["value"].as_f64(),
            leading["value"].as_f64(),
        ) {
            (Some("auto"), _, _) | (None, None, _) => None,
            (Some("normal"), _, None) => Some("normal".to_owned()),
            (_, Some(h), Some(l)) => Some((h + l).to_string()),
            _ => return Ok(None),
        };
        let size = &values["lineStrutFontSize"];
        let distribution = &values["lineStrutLeadingDistribution"];
        let shift = if distribution.is_null() || distribution["value"] == "auto" {
            0.
        } else if let Some(share) = distribution["value"].as_f64() {
            let h = height["value"].as_f64().ok_or("strut height")?;
            let px = size["value"].as_f64().ok_or("strut size")?;
            (share - 0.5) * (h - 1.) * px
        } else {
            return Ok(None);
        };
        let relative = matches!(
            size["unit"].as_str(),
            Some("em" | "ex" | "ch" | "cap" | "ic" | "lh" | "percent")
        );
        let mut declarations = Vec::new();
        for (p, name) in [
            ("lineStrutFontFamily", "font-family"),
            ("lineStrutFontSize", "font-size"),
        ] {
            let v = &values[p];
            if !v.is_null() && v["value"] != "auto" {
                declarations.push(format!("{name}: {}", css(v)?));
            }
        }
        if let Some(line) = line {
            declarations.push(format!("line-height: {line}"));
        }
        Ok(Some(Self {
            declarations,
            relative,
            shift,
        }))
    }

    fn span(self, text: &str, values: &Value) -> Result<String> {
        let height = if values["lineStrutMode"]["value"] == "exact" {
            "0".into()
        } else {
            css(&values["lineHeight"])?
        };
        let size = css(&values["fontSize"])?;
        let mut style = format!(
            "font-family: initial; font-size: {size}; font-weight: normal; font-style: normal; line-height: {height}"
        );
        if self.shift != 0. {
            style.push_str(&format!("; position: relative; top: {}px", self.shift));
        }
        let span = format!(r#"<span style="{style}">{text}</span>"#);
        // em and similar units refer to the text's own font, so place the strut inside it.
        Ok(if self.relative {
            format!(
                r#"<div style="{}">{span}</div>"#,
                self.declarations.join("; ")
            )
        } else {
            span
        })
    }
}

fn shadow(value: &Value) -> Result<String> {
    // CSS lists the foremost layer first. The model paints it last.
    let layers = value["layers"].as_array().ok_or("missing shadows")?;
    let mut result = Vec::new();
    for layer in layers.iter().rev() {
        let mut parts = Vec::new();
        for field in ["x", "y", "blur"] {
            let mut length = layer[field].clone();
            length["kind"] = json!("length");
            parts.push(css(&length)?);
        }
        if let Some(color) = layer["color"].as_str() {
            parts.push(color.to_owned());
        }
        result.push(parts.join(" "));
    }
    Ok(result.join(", "))
}

pub(super) fn write(
    p: &str,
    v: &Value,
    values: &Value,
    has_text: bool,
    out: &mut Vec<String>,
) -> Result<()> {
    let row = &TEXT["rows"][p];
    if !has_text && row["ownTextOnly"] == true {
        return Ok(());
    }
    let winner = &values[p];
    match p {
        "minLines" => out.push(format!("min-height: calc({} * 1lh)", winner["value"])),
        "minLineBoxHeight" | "maxLineBoxHeight" => {
            if dimension(winner) {
                let height = css(&values["lineHeight"])?;
                let bound = css(winner)?;
                out.push(if p == "minLineBoxHeight" {
                    format!("line-height: max({bound}, {height})")
                } else {
                    format!("line-height: min({height}, {bound})")
                });
            }
        }
        "textWidthBasis" => out.push(
            if v["value"] == "longest-line" {
                "width: max-content"
            } else {
                "width: auto"
            }
            .into(),
        ),
        "leadingDistribution" => {
            if let Some(share) = winner["value"].as_f64() {
                let end = if share == 1. {
                    "flex-end"
                } else {
                    "flex-start"
                };
                out.extend([
                    "display: flex".into(),
                    "flex-direction: column".into(),
                    format!("justify-content: {end}"),
                    "height: 1lh".into(),
                ]);
            }
        }
        "lineThroughColor" | "lineThroughStyle" => {
            out.push("text-decoration-line: underline".into())
        }
        "firstBaselineOffset" | "lastBaselineOffset" => {
            if dimension(winner) {
                out.push(
                    if p == "firstBaselineOffset" {
                        "padding-top: 0px"
                    } else {
                        "padding-bottom: 0px"
                    }
                    .into(),
                );
            }
        }
        "letterSpacingEdges"
        | "textWidthRounding"
        | "glyphAdvanceRounding"
        | "paragraphSpacing"
        | "glyphScaleX"
        | "glyphSkewX" => {}
        _ if p.starts_with("lineStrut") => {
            if let Some(strut) = Strut::from(values)?
                && !strut.relative
            {
                out.extend(strut.declarations);
            }
        }
        "textShadow" if v["kind"] == "textShadows" => {
            out.push(format!("text-shadow: {}", shadow(v)?))
        }
        "textBoxTrim" if v["value"] != "none" => {
            out.push(format!("text-box-trim: trim-{}", word(&v["value"])))
        }
        "writingDirection" => out.push(format!("direction: {}", css(v)?)),
        "paddingStart"
            if values["writingMode"]["value"]
                .as_str()
                .is_some_and(|m| m != "horizontal-tb") =>
        {
            out.push(format!("padding-left: {}", css(v)?))
        }
        _ if !row.is_null() => out.push(format!("{}: {}", word(&row["css"]), css(v)?)),
        _ => box_css::write(p, v, values, out)?,
    }
    Ok(())
}

/// The width-test font advances every printable ASCII glyph by 0.6em.
fn rounded(text: &str, values: &Value, per_glyph: bool) -> Result<String> {
    let size = values["fontSize"]["value"]
        .as_f64()
        .ok_or("missing test font size")?;
    let advance = 0.6 * size;
    let span = |width: f64, content: &str| {
        format!(r#"<span style="display: inline-block; inline-size: {width}px">{content}</span>"#)
    };
    Ok(if per_glyph {
        text.chars()
            .map(|letter| span(advance.round(), &letter.to_string()))
            .collect()
    } else {
        span((text.len() as f64 * advance - 1e-3).ceil(), text)
    })
}

pub(super) fn markup(p: &str, text: &str, values: &Value) -> Result<String> {
    let own = &values[p];
    let value = &own["value"];
    Ok(match p {
        "glyphScaleX" if value != 1 => format!(
            r#"<span style="display: inline-block; white-space: nowrap; transform-origin: 0 0; transform: scaleX({value})">{text}</span>"#
        ),
        "glyphSkewX" if value != 0 => {
            let angle = -value.as_f64().ok_or("missing skew")?.atan();
            format!(
                r#"<span style="display: inline-block; text-box: trim-end text alphabetic; transform-origin: 0 100%; transform: skewX({angle}rad)">{text}</span>"#
            )
        }
        "leadingDistribution" if value.is_number() && value != 0.5 => {
            format!(r#"<span style="display: block; text-box: trim-both text text">{text}</span>"#)
        }
        "paragraphSpacing" if dimension(own) => text.replace(
            '\n',
            &format!(
                r#"<span style="display: block; height: {}"></span>"#,
                css(own)?
            ),
        ),
        "lineThroughColor" | "lineThroughStyle" => {
            let color = values["lineThroughColor"]["value"]
                .as_str()
                .filter(|s| *s != "auto")
                .unwrap_or(word(&values["textDecorationColor"]["value"]));
            let style = values["lineThroughStyle"]["value"]
                .as_str()
                .filter(|s| *s != "auto")
                .unwrap_or("solid");
            format!(
                r#"<span style="text-decoration-line: line-through; text-decoration-color: {color}; text-decoration-style: {style}">{text}</span>"#
            )
        }
        "firstBaselineOffset" if dimension(own) => format!(
            r#"<span style="display: inline-block; height: {}"></span>{text}"#,
            css(own)?
        ),
        "lastBaselineOffset" if dimension(own) => {
            let height = css(own)?;
            format!(
                r#"{text}<span style="display: inline-block; height: {height}; vertical-align: calc(-1 * {height})"></span>"#
            )
        }
        "letterSpacingEdges" if value == "trim" => {
            let (i, last) = text
                .char_indices()
                .next_back()
                .ok_or("empty spacing example")?;
            format!(
                r#"{}<span style="letter-spacing: 0">{last}</span>"#,
                &text[..i]
            )
        }
        "glyphAdvanceRounding" | "textWidthRounding" if value != "none" => {
            rounded(text, values, p == "glyphAdvanceRounding")?
        }
        _ if p.starts_with("lineStrut") => {
            if let Some(strut) = Strut::from(values)? {
                strut.span(text, values)?
            } else {
                text.into()
            }
        }
        _ => text.into(),
    })
}
