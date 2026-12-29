//! Compositing operators of a native canvas. In the model, as on the web canvas, `copy`,
//! `clear`, `source-in`, `source-out`, `destination-in`, `destination-atop` and `modulate`
//! also change what the shape does not cover. Core Graphics, SwiftUI and Skia change only
//! what it covers, and at an edge the share of the pixel that it covers (measured on macOS
//! 26 and with Flutter's Skia). So:
//! - `clear` removes the solid shape (`destination-out`), and `copy` then adds the shape
//!   (`lighter`), which weighs both by the coverage, whatever the shape is; an opaque color
//!   covers all there was, so `copy` is `source-over` then;
//! - the others are painted over the whole drawing in a clip to the shape;
//! - a picture covers its rectangle, so it is drawn in a clip to that.
use super::space::*;
use crate::drawing::shapes::Rect;
use dui_core::source_model::{
    DrawBlend as B, DrawCommand as C, DrawFillRule, DrawPaint, DrawPaintSource,
};

pub fn black() -> DrawPaintSource {
    DrawPaintSource::Color {
        color: "#000000ff".into(),
    }
}
fn beyond(blend: B) -> bool {
    matches!(
        blend,
        B::Copy
            | B::Clear
            | B::SourceIn
            | B::SourceOut
            | B::DestinationIn
            | B::DestinationAtop
            | B::Modulate
    )
}
/// The model's own name of a value that serializes as one.
fn name(value: impl serde::Serialize) -> String {
    serde_json::to_value(value)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_default()
}

fn paint(command: &mut C) -> Option<(&mut DrawPaint, &'static str)> {
    match command {
        C::Fill { paint, .. } => Some((paint, "fill")),
        C::Stroke { paint, .. } => Some((paint, "stroke")),
        C::Text { paint, .. } => Some((paint, "text")),
        C::TextBox { paint, .. } => Some((paint, "textBox")),
        C::Save
        | C::Restore
        | C::Transform { .. }
        | C::SetTransform { .. }
        | C::Clip { .. }
        | C::Clear { .. }
        | C::Image { .. }
        | C::Content
        | C::BeginLayer { .. }
        | C::EndLayer
        | C::Unsupported { .. } => None,
    }
}

fn within(command: C) -> Steps {
    if let C::Image {
        x,
        y,
        width,
        height,
        anchor,
        blend,
        ..
    } = &command
    {
        if !beyond(*blend) {
            return vec![command.into()];
        }
        let (Some(w), Some(h), [0., 0.]) = (width, height, anchor) else {
            let reason = format!(
                "the blend {} of a picture without a recorded size is not modeled",
                name(blend)
            );
            return vec![unsupported("image", reason)];
        };
        let box_ = Rect {
            left: *x,
            top: *y,
            right: x + w,
            bottom: y + h,
        };
        let cut = clip(box_.outline(None), DrawFillRule::Nonzero);
        return scope(vec![cut, command.into()]);
    }
    let mut own = command.clone();
    let Some((paint, op)) = paint(&mut own).filter(|(p, _)| beyond(p.blend)) else {
        return vec![command.into()];
    };
    let blend = paint.blend;
    let opaque = paint.opacity == 1.
        && matches!(&paint.source, DrawPaintSource::Color { color } if color.ends_with("ff"));
    if blend == B::Copy && opaque {
        paint.blend = B::SourceOver;
        return vec![own.into()];
    }
    if matches!(blend, B::Clear | B::Copy) {
        paint.source = black();
        paint.opacity = 1.;
        paint.blend = B::DestinationOut;
        let mut out = vec![own.into()];
        let mut added = command;
        if blend == B::Copy
            && let Some((paint, _)) = self::paint(&mut added)
        {
            paint.blend = B::Lighter;
            out.push(added.into())
        }
        return out;
    }
    let smooth = paint.antialias;
    if let C::Fill {
        path,
        paint,
        fill_rule,
    } = own.clone()
        && smooth
    {
        let whole = Step::Whole { paint, fill_rule };
        return scope(vec![clip(path.segments, fill_rule), whole]);
    }
    let reason = format!("the blend {} of a {op} is not modeled", name(blend));
    vec![unsupported("paint", reason)]
}

/// The steps of one recorded shape, text or picture with each operator kept to what the
/// shape covers. What a converter composites inside a layer of its own stays as it is.
pub fn bounded(steps: Steps) -> Steps {
    let mut depth = 0;
    let mut out = vec![];
    for step in steps {
        match step {
            Step::Layer(mut layer) => {
                depth += 1;
                if depth == 1 && beyond(layer.blend) {
                    let name = name(layer.blend);
                    let reason = format!("the blend {name} of a layer is not modeled");
                    out.push(unsupported("paint", reason));
                    layer.blend = B::SourceOver;
                }
                out.push(layer.into())
            }
            Step::Whole { paint, fill_rule } if depth == 0 && beyond(paint.blend) => {
                out.extend(whole(paint, fill_rule))
            }
            Step::Draw(command) => {
                if *command == C::EndLayer {
                    depth -= 1
                }
                if depth == 0 {
                    out.extend(within(*command))
                } else {
                    out.push(Step::Draw(command))
                }
            }
            step @ (Step::Whole { .. }
            | Step::Outside { .. }
            | Step::Filter(_)
            | Step::Mask { .. }
            | Step::Content(_)) => out.push(step),
        }
    }
    out
}
/// A whole fill already stands in the clip of its shape.
fn whole(mut paint: DrawPaint, fill_rule: DrawFillRule) -> Steps {
    let own = Step::Whole {
        paint: paint.clone(),
        fill_rule,
    };
    if !matches!(paint.blend, B::Clear | B::Copy) {
        return vec![own];
    }
    let added = (paint.blend == B::Copy).then(|| Step::Whole {
        paint: DrawPaint {
            blend: B::Lighter,
            ..paint.clone()
        },
        fill_rule,
    });
    paint.source = black();
    paint.opacity = 1.;
    paint.blend = B::DestinationOut;
    [Step::Whole { paint, fill_rule }]
        .into_iter()
        .chain(added)
        .collect()
}
