//! Text in a drawing. A `text` stands where the call puts its baseline. A `textBox` is laid
//! out by the platform's text system: a `rect` gives the box its lines wrap in and are
//! clipped to, a `point` draws them unwrapped, and `range` paints only the characters
//! between two UTF-16 offsets, where the whole text puts them. `glyphs` are what TextKit 1
//! has when it draws, side by side with one look.
use super::paint::{checked, filled, stroke};
use super::read::*;
use super::space::*;
use crate::FactValue as V;
use dui_core::source_model::{DrawCommand as C, DrawFont, DrawTextBaseline};

fn font(v: &V) -> Option<DrawFont> {
    let font = part(v, "font");
    Some(DrawFont {
        families: list(font, "families")?
            .iter()
            .map(|f| f.text().map(str::to_owned))
            .collect::<Option<_>>()?,
        size: font
            .field("size")
            .and_then(V::number)
            .filter(|n| n.is_finite())?,
        weight: number_or(font, "weight", 400.),
        italic: flag(font, "italic"),
    })
}
fn outlined(v: &V) -> Read<Option<dui_core::source_model::DrawStroke>> {
    let paint = part(v, "paint");
    (text(paint, "style") == Some("stroke"))
        .then(|| stroke(paint))
        .transpose()
}

pub fn line(v: &V) -> Read<Steps> {
    let paint = match checked(part(v, "paint")) {
        Err(Halt::Unmodeled(reason)) => return Ok(vec![unsupported("paint", reason)]),
        paint => paint?,
    };
    let Some(font) = font(v) else {
        let reason = "the text's font was not recorded";
        return Ok(vec![unsupported("text", reason)]);
    };
    Ok(vec![
        C::Text {
            text: said(v.field("text")),
            x: number(v, "x"),
            y: number(v, "y"),
            font,
            align: choice(v, "align", "left")?,
            baseline: DrawTextBaseline::Alphabetic,
            right_to_left: flag(v, "rightToLeft"),
            paint,
            stroke: outlined(v)?,
            max_width: None,
            exact_positions: has_option(v, "disablesSubpixelQuantization"),
        }
        .into(),
    ])
}

/// Where the block stands, and its size when it has one.
fn placement(v: &V, [ax, ay]: [f64; 2]) -> Option<([f64; 2], [Option<f64>; 2])> {
    if flag(v, "rect") {
        let [x, y, w, h] = place(edges(part(v, "rect")));
        let known = [x, y, w, h].iter().all(|n| n.is_finite());
        return known.then_some(([x + ax * w, y + ay * h], [Some(w), Some(h)]));
    }
    let point = part(v, "point");
    let at = [number(point, "x"), number(point, "y")];
    at.iter()
        .all(|n| n.is_finite())
        .then_some((at, [None, None]))
}

pub fn block(v: &V) -> Read<Steps> {
    let paint = match checked(part(v, "paint")) {
        Err(Halt::Unmodeled(reason)) => return Ok(vec![unsupported("paint", reason)]),
        paint => paint?,
    };
    let refuse = |reason: &str| Ok(vec![unsupported("textBox", reason)]);
    let Some(font) = font(v) else {
        return refuse("the text's font was not recorded");
    };
    let Some(content) = text(v, "text") else {
        return refuse("the text was not recorded as a plain string");
    };
    let anchor = pair_or(v, "anchor", 0.);
    let Some(([x, y], [width, height])) = placement(v, anchor) else {
        return refuse("the text's rectangle or point was not recorded");
    };
    let align = text_or(v, "align", "start");
    let Some(align) = named(align) else {
        return refuse(&format!("the alignment {align} is not modeled"));
    };
    let offset = |n: f64| {
        if n >= 0. && n.fract() == 0. && n <= f64::from(u32::MAX) {
            Ok(n as u32)
        } else {
            invalid("a text range counts characters")
        }
    };
    let range = if flag(v, "range") {
        let [from, to] = numbers(part(v, "range"))?;
        Some([offset(from)?, offset(to)?])
    } else {
        None
    };
    let lines = number(v, "maxLines");
    Ok(vec![
        C::TextBox {
            text: content.into(),
            x,
            y,
            width,
            height,
            anchor,
            font,
            line_height: Some(number(v, "lineHeight")).filter(|n| n.is_finite()),
            align,
            right_to_left: flag(v, "rightToLeft"),
            paint,
            max_lines: (lines > 0.).then(|| offset(lines).ok()).flatten(),
            range,
            stroke: outlined(v)?,
        }
        .into(),
    ])
}

/// The parts in the order in which TextKit paints them. `boxes` lie under the text, `lines`
/// (underlines and what strikes through) over it.
pub fn glyphs(v: &V) -> Read<Steps> {
    if !["runs", "boxes", "pictures", "lines"]
        .iter()
        .any(|key| list(v, key).is_some())
    {
        let reason = "the places of the glyphs were not recorded";
        return Ok(vec![unsupported("glyphs", reason)]);
    }
    let box_ = |v: &V| filled(rect(part(v, "rect")).outline(None), part(v, "paint"));
    let mut out = vec![];
    let mut draw = |key, with: &dyn Fn(&V) -> Read<Steps>| -> Read<()> {
        for one in list(v, key).unwrap_or_default() {
            out.extend(with(one)?)
        }
        Ok(())
    };
    draw("boxes", &box_)?;
    draw("runs", &line)?;
    draw("pictures", &super::image::image)?;
    draw("lines", &box_)?;
    Ok(out)
}
