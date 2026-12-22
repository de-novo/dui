//! Which group effects the shared painter draws, and the CPU paint of a box's background
//! when it needs one: mask layers, background blend modes and filters that need a group.
//!
//! GPUI has no offscreen group. A box whose only paint is its own background (no content,
//! border, box shadow or outline) is drawn whole on the CPU, so masks and every filter
//! function are exact for it. Colour filters that never clamp are exact for any subtree
//! (see `color_filter`). Everything else is reported with the reason it cannot be drawn.
use crate::color_filter::{self, Matrix, Step};
use crate::paint_order::Effect;
use crate::raster::{self, Pixel, Raster};
use crate::{RValue, RenderEnv, blend, shared};
use gpui::{Bounds, Pixels, Window, point, px, size};
use serde_json::Value;
use std::collections::BTreeMap;

type Values = BTreeMap<String, RValue>;

const MASK_REASON: &str = "a mask on content other than the box's own background needs an \
     offscreen group, which GPUI does not have";
const FILTER_REASON: &str = "this filter list needs an offscreen group, and only a box whose \
     sole paint is its own background is drawn into one";
const FILTER_UNREAD: &str = "the filter list has a value the painter cannot read";
const BLEND_REASON: &str =
    "mixing with what is behind the element needs the backdrop pixels, which GPUI does not expose";
const TEXT_CLIP_REASON: &str = "background-clip: text paints the background in the background \
     phase; a descendant box with its own paint would be painted below it";

const INLINE_TEXT_CLIP_REASON: &str = "background-clip: text on an inline box: its text is \
     drawn with the lines of its block, which open no glyph background for the inline box";

/// Whether the element is a non-atomic inline box that does not float: its text belongs to
/// the lines of its block container.
fn inline_box(node: &Value, values: &Values) -> bool {
    let tag = node.get("tag").and_then(Value::as_str).unwrap_or("div");
    let display = keyword(values, "display").unwrap_or_else(|| dui_layout::default_display(tag));
    display == "inline" && keyword(values, "float").is_none_or(|float| float == "none")
}

fn keyword<'a>(values: &'a Values, name: &str) -> Option<&'a str> {
    match values.get(name) {
        Some(RValue::Keyword(keyword)) => Some(keyword),
        _ => None,
    }
}

fn length(values: &Values, name: &str) -> Option<f32> {
    match values.get(name) {
        Some(RValue::Length(crate::LengthValue::Px(value))) => Some(*value),
        _ => None,
    }
}

fn color(values: &Values, name: &str) -> Option<u32> {
    match values.get(name) {
        Some(RValue::Color(color)) => Some(*color),
        _ => None,
    }
}

fn layers<'a>(values: &'a Values, name: &str) -> &'a [Value] {
    match values.get(name) {
        Some(RValue::FillLayers(value)) => value
            .get("layers")
            .and_then(Value::as_array)
            .map_or(&[], Vec::as_slice),
        _ => &[],
    }
}

/// The filter steps of a box, `Some(empty)` without a filter, `None` when unreadable.
pub(crate) fn steps(values: &Values, env: &RenderEnv) -> Option<Vec<Step>> {
    match values.get("filter") {
        None => Some(Vec::new()),
        Some(RValue::FillLayers(value)) => color_filter::steps(value, |length| {
            (length.get("unit").and_then(Value::as_str) != Some("percent"))
                .then(|| crate::fill_length_px(Some(length), 0.0, env))
                .filter(|value| value.is_finite())
        }),
        Some(_) => None,
    }
}

/// The colour matrix a box's whole subtree paints through, when that is exact.
pub(crate) fn matrix(values: &Values, env: &RenderEnv) -> Option<Matrix> {
    let steps = steps(values, env)?;
    if steps.is_empty() {
        return None;
    }
    color_filter::exact(&steps)
}

/// What the filter and mask of a box mean for its descendants. A filter also contains every
/// positioned descendant (Filter Effects 1 §FilterProperty).
pub(crate) fn effect(values: &Values, env: &RenderEnv) -> Effect {
    let filtered = steps(values, env).is_none_or(|steps| !steps.is_empty());
    Effect {
        group: filtered || !layers(values, "maskLayers").is_empty(),
        holds_fixed: filtered,
    }
}

/// Whether the box paints nothing but its own background.
fn background_only(values: &Values, content: bool) -> bool {
    if content
        || shared::casts_shadow(values)
        || matches!(values.get("borderImage"), Some(RValue::NineSlice(_)))
    {
        return false;
    }
    if keyword(values, "outlineStyle").is_some_and(|style| style != "none") {
        return false;
    }
    ["Top", "Right", "Bottom", "Left"].iter().all(|side| {
        let width = length(values, &format!("border{side}Width"))
            .or_else(|| length(values, "borderWidth"))
            .unwrap_or(0.0);
        let style = keyword(values, &format!("border{side}Style"))
            .or_else(|| keyword(values, "borderStyle"))
            .unwrap_or("none");
        width <= 0.0 || matches!(style, "none" | "hidden")
    })
}

/// The nodes drawn inside an element: its children and its generated boxes.
fn drawn_children(node: &Value) -> impl Iterator<Item = &Value> {
    let generated = node.get("generatedBoxes");
    node.get("children")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .chain(
            ["before", "after", "firstLetter", "firstLine"]
                .into_iter()
                .filter_map(move |side| generated?.get(side)),
        )
}

/// Model elements whose content is drawn by something other than their background.
fn model_content(node: &Value) -> bool {
    let tag = node.get("tag").and_then(Value::as_str).unwrap_or_default();
    drawn_children(node).next().is_some()
        || matches!(
            tag,
            "svg"
                | "img"
                | "input"
                | "textarea"
                | "select"
                | "button"
                | "meter"
                | "progress"
                | "video"
                | "canvas"
                | "iframe"
                | "object"
                | "embed"
        )
}

const BOX_PAINT: &[&str] = &[
    "background",
    "backgroundColor",
    "fillLayers",
    "boxShadow",
    "borderImage",
    "borderWidth",
    "borderTopWidth",
    "borderRightWidth",
    "borderBottomWidth",
    "borderLeftWidth",
    "outlineStyle",
];

fn descendant_box_paint(node: &Value) -> bool {
    drawn_children(node).any(|child| {
        child
            .get("style")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .any(|declaration| {
                declaration
                    .get("property")
                    .and_then(Value::as_str)
                    .is_some_and(|property| BOX_PAINT.contains(&property))
            })
            || descendant_box_paint(child)
    })
}

fn blend_modes(values: &Values) -> impl Iterator<Item = &str> {
    layers(values, "fillLayers")
        .iter()
        .filter_map(|layer| layer.get("blendMode").and_then(Value::as_str))
}

/// Whether the shared painter draws `property` of this model element: `Some(Ok)` when it
/// does, `Some(Err(reason))` when it cannot, `None` when this module has no say.
pub(crate) fn support(
    node: &Value,
    values: &Values,
    property: &str,
    env: &RenderEnv,
) -> Option<Result<(), &'static str>> {
    let content = model_content(node);
    Some(match property {
        "maskLayers" => {
            if layers(values, "maskLayers").is_empty() || background_only(values, content) {
                Ok(())
            } else {
                Err(MASK_REASON)
            }
        }
        "filter" => match steps(values, env) {
            None => Err(FILTER_UNREAD),
            Some(steps) => {
                if steps.is_empty()
                    || color_filter::exact(&steps).is_some()
                    || background_only(values, content)
                {
                    Ok(())
                } else {
                    Err(FILTER_REASON)
                }
            }
        },
        "backgroundClip" if keyword(values, property) == Some("text") => {
            if inline_box(node, values) {
                Err(INLINE_TEXT_CLIP_REASON)
            } else if descendant_box_paint(node) {
                Err(TEXT_CLIP_REASON)
            } else {
                Ok(())
            }
        }
        "textStrokeWidth" | "textStrokeColor" => Ok(()),

        "paintOrder" if stroked_text(values) && stroke_first(values) => {
            Err("the stroke of text is drawn over its fill, not below it")
        }
        // Nothing inside the box blends with its backdrop, so isolating it changes nothing.
        "isolation" => Ok(()),
        "blendMode" => {
            if keyword(values, property).is_none_or(|mode| mode == "normal") {
                Ok(())
            } else {
                Err(BLEND_REASON)
            }
        }
        "fillLayers" if blend_modes(values).any(|mode| mode != "normal") => {
            if blend_modes(values).all(blend::known) {
                Ok(())
            } else {
                Err("unknown background blend mode")
            }
        }
        _ => return None,
    })
}

fn stroked_text(values: &Values) -> bool {
    matches!(values.get("textStrokeWidth"),
        Some(RValue::Length(crate::LengthValue::Px(width))) if *width > 0.0)
}

/// Whether `paintOrder` puts the stroke below the fill. Parts it does not name follow in
/// the order fill, stroke, markers (SVG 2 §13.8).
fn stroke_first(values: &Values) -> bool {
    let named = keyword(values, "paintOrder").unwrap_or_default();
    named
        .split_whitespace()
        .find(|part| matches!(*part, "fill" | "stroke"))
        == Some("stroke")
}

fn frame(node: &dui_layout::BoxNode) -> Bounds<Pixels> {
    Bounds {
        origin: point(px(node.x as f32), px(node.y as f32)),
        size: size(px(node.width as f32), px(node.height as f32)),
    }
}

/// Composes a box's background colour and fill layers into `raster`, blending each layer
/// with what is below it.
pub(crate) fn background(
    raster: &mut Raster,
    bounds: Bounds<Pixels>,
    values: &Values,
    env: &RenderEnv,
) -> Option<()> {
    let radii = shared::elliptical_radii(values, bounds);
    if let Some(color) = color(values, "backgroundColor").or_else(|| color(values, "background")) {
        let ink = raster::color_pixel(color);
        let clip = keyword(values, "backgroundClip").unwrap_or("border-box");
        let (area, radii) = shared::background_area(values, bounds, clip);
        raster.for_each_in(area, radii, |pixel, _, _| *pixel = ink);
    }
    let dots = crate::fill_layers::dot_pattern(values);
    let dots = dots
        .as_ref()
        .and_then(|dots| dots.get("layers"))
        .and_then(Value::as_array)
        .map_or(&[][..], Vec::as_slice);
    for layer in layers(values, "fillLayers").iter().chain(dots) {
        let mode = layer
            .get("blendMode")
            .and_then(Value::as_str)
            .unwrap_or("normal");
        raster::layer(
            raster,
            layer,
            bounds,
            values,
            env,
            ("paddingBox", "borderBox"),
            radii,
            |pixel, source| blend::composite(pixel, source, mode),
        )?;
    }
    Some(())
}

/// The mask value of every pixel: each layer's alpha or luminance, composited in order.
fn mask(
    raster: &Raster,
    bounds: Bounds<Pixels>,
    values: &Values,
    env: &RenderEnv,
) -> Option<Vec<f32>> {
    let mut total: Option<Vec<f32>> = None;
    for layer in layers(values, "maskLayers") {
        let mut paint = raster.empty_like();
        raster::layer(
            &mut paint,
            layer,
            bounds,
            values,
            env,
            ("borderBox", "borderBox"),
            shared::EllipticalRadii::default(),
            raster::over,
        )?;
        let luminance = layer.get("mode").and_then(Value::as_str) == Some("luminance");
        let values: Vec<f32> = paint
            .pixels
            .iter()
            .map(|&[red, green, blue, alpha]: &Pixel| {
                if luminance {
                    // Premultiplied components already carry the alpha factor.
                    (0.2125 * red + 0.7154 * green + 0.0721 * blue).clamp(0.0, 1.0)
                } else {
                    alpha
                }
            })
            .collect();
        let composite = layer
            .get("composite")
            .and_then(Value::as_str)
            .unwrap_or("add");
        total = Some(match total {
            // The bottom layer has nothing below it; its operator is ignored.
            None => values,
            Some(below) => below
                .iter()
                .zip(values)
                .map(|(&b, a)| match composite {
                    "subtract" => a * (1.0 - b),
                    "intersect" => a * b,
                    "exclude" => a * (1.0 - b) + b * (1.0 - a),
                    _ => a + b * (1.0 - a),
                })
                .collect(),
        });
    }
    total
}

/// Paints the box's background when it needs the CPU: background blend modes, a mask, or
/// a filter that needs a group. Returns `false` when the GPU background paint should run.
/// `content` says whether the box paints anything besides its background.
#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_background(
    node: &dui_layout::BoxNode,
    values: &Values,
    env: &RenderEnv,
    opacity: f32,
    scale: f32,
    content: bool,
    window: &mut Window,
) -> bool {
    if keyword(values, "backgroundClip") == Some("text") {
        // Painted through the glyphs instead; see `glyph_paint`.
        return true;
    }
    let alone = background_only(values, content);
    let masked = alone && !layers(values, "maskLayers").is_empty();
    let group: Vec<Step> = if alone {
        steps(values, env)
            .filter(|steps| color_filter::exact(steps).is_none())
            .unwrap_or_default()
    } else {
        Vec::new()
    };
    let blended = blend_modes(values).any(|mode| mode != "normal");
    if !masked && group.is_empty() && !blended {
        return false;
    }
    let bounds = frame(node);
    let [left, top, right, bottom] = crate::effect_group::extent(&group).map(|v| v * scale);
    let area = Bounds {
        origin: point(bounds.left() - px(left), bounds.top() - px(top)),
        size: size(
            bounds.size.width + px(left + right),
            bounds.size.height + px(top + bottom),
        ),
    };
    let device = window.scale_factor();
    let current = color(values, "color").unwrap_or(0x000000ff);
    let key = format!(
        "box:{bounds:?}@{device}*{opacity}/{scale}/{}x{}/{}:{:?}|{:?}|{:?}|{:?}|{:?}|{:?}",
        env.width,
        env.height,
        env.root_font_size,
        values
            .get("backgroundColor")
            .or_else(|| values.get("background")),
        values.get("fillLayers"),
        values.get("maskLayers"),
        values.get("filter"),
        shared::elliptical_radii(values, bounds),
        current,
    );
    let painted = raster::paint_cached(key, window, || {
        let mut raster = Raster::new(area, device)?;
        background(&mut raster, bounds, values, env)?;
        crate::effect_group::apply(&mut raster, &group, scale * device, current);
        if masked {
            let coverage = mask(&raster, bounds, values, env)?;
            for (pixel, coverage) in raster.pixels.iter_mut().zip(coverage) {
                *pixel = pixel.map(|value| value * coverage);
            }
        }
        for pixel in &mut raster.pixels {
            *pixel = pixel.map(|value| value * opacity);
        }
        Some(raster)
    });
    if painted.is_none() {
        eprintln!("unrenderable box effect: raster limits or an unreadable layer");
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn values(entries: &[(&str, RValue)]) -> Values {
        entries
            .iter()
            .map(|(name, value)| ((*name).to_owned(), value.clone()))
            .collect()
    }

    fn raster() -> (Raster, Bounds<Pixels>) {
        let bounds = Bounds {
            origin: point(px(0.0), px(0.0)),
            size: size(px(20.0), px(10.0)),
        };
        (Raster::new(bounds, 1.0).expect("raster"), bounds)
    }

    #[test]
    fn mask_layers_composite_bottom_up_by_alpha_or_luminance() {
        let (out, bounds) = raster();
        let left_half = |extra: Value| {
            let mut layer = json!({
                "paint":{"kind":"solid","color":"#000000ff"},
                "size":{"kind":"explicit","width":{"value":10,"unit":"px"},"height":{"value":10,"unit":"px"}},
                "repeat":{"x":"noRepeat","y":"noRepeat"}
            });
            if let (Some(layer), Some(extra)) = (layer.as_object_mut(), extra.as_object()) {
                layer.extend(extra.clone());
            }
            layer
        };
        let env = RenderEnv::default();
        let at = |layers: Vec<Value>| {
            let values = values(&[(
                "maskLayers",
                RValue::FillLayers(json!({ "layers": layers })),
            )]);
            let mask = mask(&out, bounds, &values, &env).expect("mask");
            let round = |value: f32| (value * 1.0e4).round() / 1.0e4;
            (round(mask[5]), round(mask[15]))
        };
        // One layer: only the left half shows.
        assert_eq!(at(vec![left_half(json!({}))]), (1.0, 0.0));
        // A full layer subtracting the left half leaves the right half.
        assert_eq!(
            at(vec![
                left_half(json!({})),
                json!({"paint":{"kind":"solid","color":"#000000ff"},"composite":"subtract"})
            ]),
            (0.0, 1.0)
        );
        assert_eq!(
            at(vec![
                left_half(json!({})),
                json!({"paint":{"kind":"solid","color":"#00000080"},"composite":"intersect"})
            ]),
            (0.502, 0.0)
        );
        assert_eq!(
            at(vec![
                left_half(json!({})),
                json!({"paint":{"kind":"solid","color":"#000000ff"},"composite":"exclude"})
            ]),
            (0.0, 1.0)
        );
        // Black is opaque but has no luminance.
        assert_eq!(at(vec![left_half(json!({"mode":"luminance"}))]), (0.0, 0.0));
        assert_eq!(
            at(vec![
                json!({"paint":{"kind":"solid","color":"#ffffffff"},"mode":"luminance"})
            ])
            .0,
            1.0
        );
        // The bottom layer's operator is ignored.
        assert_eq!(
            at(vec![left_half(json!({"composite":"intersect"}))]),
            (1.0, 0.0)
        );
    }

    #[test]
    fn background_layers_blend_with_the_colour_below() {
        let (mut out, bounds) = raster();
        let values = values(&[
            ("backgroundColor", RValue::Color(0x808080ff)),
            (
                "fillLayers",
                RValue::FillLayers(
                    json!({"layers":[{"paint":{"kind":"solid","color":"#ff0000"},"blendMode":"multiply"}]}),
                ),
            ),
        ]);
        background(&mut out, bounds, &values, &RenderEnv::default()).expect("background");
        let pixel = out.pixels[0];
        assert!((pixel[0] - 128.0 / 255.0).abs() < 1.0e-6 && pixel[1] == 0.0 && pixel[3] == 1.0);
    }

    #[test]
    fn support_explains_what_needs_a_group() {
        let env = RenderEnv::default();
        let blur = RValue::FillLayers(
            json!({"kind":"filters","operations":[{"kind":"blur","radius":{"value":2,"unit":"px"}}]}),
        );
        let grey = RValue::FillLayers(
            json!({"kind":"filters","operations":[{"kind":"grayscale","amount":1}]}),
        );
        let leaf = json!({"kind":"element","tag":"div","children":[]});
        let parent = json!({"kind":"element","tag":"div","children":[{"kind":"text","text":"a"}]});
        let with = |value: &RValue| values(&[("filter", value.clone())]);
        assert_eq!(support(&leaf, &with(&blur), "filter", &env), Some(Ok(())));
        assert_eq!(
            support(&parent, &with(&blur), "filter", &env),
            Some(Err(FILTER_REASON))
        );
        assert_eq!(support(&parent, &with(&grey), "filter", &env), Some(Ok(())));
        let bordered = values(&[
            ("filter", blur.clone()),
            ("borderWidth", RValue::Length(crate::LengthValue::Px(1.0))),
            ("borderStyle", RValue::Keyword("solid".into())),
        ]);
        assert_eq!(
            support(&leaf, &bordered, "filter", &env),
            Some(Err(FILTER_REASON))
        );
        let multiply = values(&[("blendMode", RValue::Keyword("multiply".into()))]);
        assert_eq!(
            support(&leaf, &multiply, "blendMode", &env),
            Some(Err(BLEND_REASON))
        );
        let clipped = values(&[("backgroundClip", RValue::Keyword("text".into()))]);
        let boxed = json!({"kind":"element","tag":"p","children":[
            {"kind":"element","tag":"span","style":[{"property":"backgroundColor"}],"children":[]}
        ]});
        assert_eq!(
            support(&parent, &clipped, "backgroundClip", &env),
            Some(Ok(()))
        );
        assert_eq!(
            support(&boxed, &clipped, "backgroundClip", &env),
            Some(Err(TEXT_CLIP_REASON))
        );
        assert_eq!(support(&leaf, &clipped, "color", &env), None);
        // A first letter in the line, unlike a floated one, has no glyph background.
        let letter = json!({"kind":"element","tag":"dui:first-letter","children":[]});
        assert_eq!(
            support(&letter, &clipped, "backgroundClip", &env),
            Some(Err(INLINE_TEXT_CLIP_REASON))
        );
        let mut floated = clipped.clone();
        floated.insert("float".into(), RValue::Keyword("left".into()));
        floated.insert("display".into(), RValue::Keyword("block".into()));
        assert_eq!(
            support(&letter, &floated, "backgroundClip", &env),
            Some(Ok(()))
        );
    }
}
