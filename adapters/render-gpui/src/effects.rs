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

const GROUP_REASON: &str = "this effect needs an offscreen group, and the CPU group raster \
     cannot draw every part of the subtree (text effects, controls, embedded content, \
     transforms, blend modes or patterned lines)";
const FILTER_UNREAD: &str = "the filter list has a value the painter cannot read";
const BLEND_REASON: &str = "mixing with what is behind the element needs the backdrop pixels, \
     which GPUI does not expose; the CPU group raster cannot draw every part of the subtree";
const BACKDROP_REASON: &str = "filtering what is behind the element needs the backdrop pixels, \
     which GPUI does not expose; the CPU group raster cannot draw every part of the subtree";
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

pub(crate) fn layers<'a>(values: &'a Values, name: &str) -> &'a [Value] {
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
        Some(value) => listed(value, env),
    }
}

/// The steps of a `filters` value.
fn listed(value: &RValue, env: &RenderEnv) -> Option<Vec<Step>> {
    let RValue::FillLayers(value) = value else {
        return None;
    };
    color_filter::steps(value, |length| {
        crate::length_sum::measured(length, |term| {
            (term.get("unit").and_then(Value::as_str) != Some("percent"))
                .then(|| crate::fill_length_px(Some(term), 0.0, env))
        })
        .filter(|value| value.is_finite())
    })
}

/// The filter steps for what is behind a box, `Some(empty)` without any: a list, or the
/// standard deviation of a blur alone. `None` when unreadable.
pub(crate) fn backdrop_steps(values: &Values, env: &RenderEnv) -> Option<Vec<Step>> {
    match values.get("backdropBlur") {
        None => Some(Vec::new()),
        Some(RValue::Keyword(word)) if word == "none" => Some(Vec::new()),
        Some(RValue::Length(crate::LengthValue::Px(deviation))) if deviation.is_finite() => {
            Some(if *deviation > 0.0 {
                vec![Step::Blur(*deviation)]
            } else {
                Vec::new()
            })
        }
        Some(value) => listed(value, env),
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

/// Whether the box's text clip or colour filter changes the glyphs painted in it.
pub(crate) fn glyph_effect(values: &Values, env: &RenderEnv) -> bool {
    crate::glyph_paint::clips_text(values) || matrix(values, env).is_some()
}

/// Declared properties whose paint the CPU group raster does not draw.
const GROUP_REFUSED: &[&str] = &[
    "textShadow",
    "textStrokeWidth",
    "textDecorationLine",
    "textEmphasisStyle",
    "borderImage",
    "clipShape",
];

/// Whether a transform only moves a box and scales it equally, which the CPU group draws
/// (CSS Transforms 1 §12, CSS Transforms 2 §12).
fn moves_and_scales(value: Option<&Value>) -> bool {
    let zero = |length: Option<&Value>| {
        length.is_none_or(|length| length.get("value").and_then(Value::as_f64) == Some(0.0))
    };
    value
        .and_then(|value| value.get("operations"))
        .and_then(Value::as_array)
        .is_some_and(|operations| {
            operations.iter().all(|operation| {
                if let Some(axes) = operation.get("translate") {
                    return zero(axes.get("z"));
                }
                let Some(axes) = operation.get("scale") else {
                    return false;
                };
                let factor = |axis: &str| axes.get(axis).and_then(Value::as_f64);
                matches!((factor("x"), factor("y")), (Some(x), Some(y)) if x == y && x > 0.0)
                    && factor("z").is_none_or(|z| z == 1.0)
            })
        })
}

/// Whether a list item has no marker: its `list-style-type` is `none`.
fn unmarked(node: &Value) -> bool {
    node.get("style")
        .and_then(Value::as_array)
        .is_some_and(|style| {
            style.iter().any(|declaration| {
                declaration.get("property").and_then(Value::as_str) == Some("listStyleType")
                    && declaration
                        .get("value")
                        .and_then(|value| value.get("value"))
                        .and_then(Value::as_str)
                        == Some("none")
            })
        })
}

/// Whether a style list sets different colours on the sides of the border.
fn mixed_border_colors(style: &[Value]) -> bool {
    let mut colors = style.iter().filter_map(|declaration| {
        let property = declaration.get("property").and_then(Value::as_str)?;
        (property.starts_with("border") && property.ends_with("Color"))
            .then(|| declaration.get("value"))
            .flatten()
    });
    colors
        .next()
        .is_some_and(|first| colors.any(|color| color != first))
}

fn refused_declaration(declaration: &Value) -> bool {
    let Some(property) = declaration.get("property").and_then(Value::as_str) else {
        return false;
    };
    let word = declaration
        .get("value")
        .and_then(|value| value.get("value"))
        .and_then(Value::as_str);
    GROUP_REFUSED.contains(&property)
        || (property == "transform" && !moves_and_scales(declaration.get("value")))
        // Markers and truncated text are not drawn by the CPU group.
        || (property == "display" && word == Some("list-item"))
        || (property == "textOverflow" && word.is_some_and(|mode| mode != "clip"))
        || (property == "blendMode" && word.is_some_and(|mode| !blend::known(mode)))
        || (property == "visibility" && word.is_some_and(|mode| mode != "visible"))
        || ((property.ends_with("Style") && property.starts_with("border")
            || property == "outlineStyle")
            && word.is_some_and(|style| !matches!(style, "solid" | "none" | "hidden")))
}

/// Whether the model subtree has paint the CPU group raster of `shared::group` does not
/// draw. The painter checks the laid-out subtree again before it draws.
fn group_refusal(node: &Value, values: &Values) -> bool {
    let own = matches!(values.get("textShadow"), Some(RValue::TextShadows(layers)) if !layers.is_empty())
        || matches!(values.get("textStrokeWidth"), Some(RValue::Length(crate::LengthValue::Px(width))) if *width > 0.0)
        || keyword(values, "textDecorationLine").is_some_and(|line| line != "none")
        || matches!(values.get("borderImage"), Some(RValue::NineSlice(_)));
    fn inside(node: &Value) -> bool {
        drawn_children(node).any(|child| {
            let tag = child.get("tag").and_then(Value::as_str).unwrap_or_default();
            matches!(
                tag,
                "button"
                    | "input"
                    | "select"
                    | "textarea"
                    | "meter"
                    | "progress"
                    | "video"
                    | "canvas"
                    | "iframe"
                    | "object"
                    | "embed"
            ) || child
                .get("style")
                .and_then(Value::as_array)
                .is_some_and(|style| {
                    style.iter().any(refused_declaration) || mixed_border_colors(style)
                })
                || tag == "li" && !unmarked(child)
                || inside(child)
        })
    }
    own || inside(node)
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
pub(crate) fn background_only(values: &Values, content: bool) -> bool {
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
pub(crate) fn drawn_children(node: &Value) -> impl Iterator<Item = &Value> {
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

/// Whether the box itself has a style that paints.
pub(crate) fn box_paint(node: &Value) -> bool {
    let style = node.get("style").and_then(Value::as_array);
    let property = |declaration: &Value| -> bool {
        let name = declaration.get("property").and_then(Value::as_str);
        name.is_some_and(|property| BOX_PAINT.contains(&property))
    };
    style.into_iter().flatten().any(property)
}

fn descendant_box_paint(node: &Value) -> bool {
    drawn_children(node).any(|child| box_paint(child) || descendant_box_paint(child))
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
            let mask = layers(values, "maskLayers");
            if mask.is_empty() {
                Ok(())
            } else if let Some(reason) = mask.iter().find_map(|layer| unreadable(layer, env)) {
                Err(reason)
            } else if !background_only(values, content) && group_refusal(node, values) {
                Err(GROUP_REASON)
            } else {
                Ok(())
            }
        }
        "filter" => match steps(values, env) {
            None => Err(FILTER_UNREAD),
            Some(steps) => {
                if color_filter::exact(&steps).is_some() && emoji_inside(node) {
                    Err(EMOJI_REASON)
                } else if steps.is_empty()
                    || color_filter::exact(&steps).is_some()
                    || background_only(values, content)
                    || !group_refusal(node, values)
                {
                    Ok(())
                } else {
                    Err(GROUP_REASON)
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
        // The fade layout gives a scroll container, drawn on its CPU group.
        "scrollEdgeEffect" | "scrollEdgeEffectLength" => {
            if group_refusal(node, values) {
                Err(GROUP_REASON)
            } else {
                crate::shared::edge_fade::support(values)
            }
        }
        // Drawn by the CPU group raster of `shared::group`.
        "maskBorder" | "reflection" => {
            if group_refusal(node, values) {
                Err(GROUP_REASON)
            } else {
                Ok(())
            }
        }
        "textStrokeWidth" | "textStrokeColor" => Ok(()),
        // Nothing inside the box blends with its backdrop, so isolating it changes nothing.
        "isolation" => Ok(()),
        // `group` is the CPU group opacity is drawn as; `per-draw` fades each step on the GPU.
        "opacityCompositing" => Ok(()),
        // Drawn inside the CPU group of the isolated ancestor or the page; the painter
        // reports the ancestor groups it cannot draw.
        "blendMode" => match keyword(values, property) {
            None | Some("normal") => Ok(()),
            Some(mode) if !blend::known(mode) => Err("unknown blend mode"),
            Some(_) if group_refusal(node, values) => Err(BLEND_REASON),
            Some(_) => Ok(()),
        },
        "backdropBlur" => {
            if backdrop_steps(values, env).is_none() {
                Err("the backdrop filter value cannot be read")
            } else if group_refusal(node, values) {
                Err(BACKDROP_REASON)
            } else {
                Ok(())
            }
        }
        "surfaceMaterial" if !crate::shared::draws_material(values) => return None,
        "lensMagnification" | "lensFocusOffsetX" | "lensFocusOffsetY" | "surfaceMaterial" => {
            if group_refusal(node, values) {
                Err(BACKDROP_REASON)
            } else {
                Ok(())
            }
        }
        "fillLayers" if blend_modes(values).any(|mode| mode != "normal") => {
            // A layer the painter cannot read keeps the reason `fill_layers` reports.
            if let Some(RValue::FillLayers(value)) = values.get("fillLayers")
                && crate::fill_layers::validate(value, env).is_some()
            {
                return None;
            }
            if blend_modes(values).all(blend::known) {
                Ok(())
            } else {
                Err("unknown background blend mode")
            }
        }
        _ => return None,
    })
}

pub(crate) const EMOJI_REASON: &str =
    "GPUI paints colour emoji without the colour filter, so the filtered text keeps its emoji";

/// Why the painter cannot read one fill or mask layer, if it cannot.
pub(crate) fn unreadable(layer: &Value, env: &RenderEnv) -> Option<&'static str> {
    let wrapped = serde_json::json!({ "layers": [layer] });
    if crate::fill_layers::validate(&wrapped, env).is_some() {
        return Some("a mask layer has a paint the painter cannot read");
    }
    let paint = layer.get("paint")?;
    (paint.get("kind").and_then(Value::as_str) == Some("image")
        && raster::intrinsic(paint, env).is_none())
    .then_some("a mask image cannot be read, so the mask is not drawn")
}

/// Colour emoji: the pictographic blocks and the regional indicators.
fn emoji(c: char) -> bool {
    matches!(c as u32, 0x1F000..=0x1FAFF | 0x2600..=0x27BF | 0x2B00..=0x2BFF)
}

fn emoji_inside(node: &Value) -> bool {
    let text = |part: &Value| {
        part.get("value")
            .and_then(Value::as_str)
            .is_some_and(|text| text.chars().any(emoji))
    };
    node.get("parts")
        .and_then(Value::as_array)
        .is_some_and(|parts| parts.iter().any(text))
        || drawn_children(node).any(emoji_inside)
}

/// The padding and border widths, which place the padding and content boxes.
pub(crate) fn insets(values: &Values) -> String {
    values
        .iter()
        .filter(|(name, _)| {
            name.starts_with("padding") || (name.starts_with("border") && name.ends_with("Width"))
        })
        .map(|(name, value)| format!("{name}={value:?}"))
        .collect::<Vec<_>>()
        .join(",")
}

/// The area a box's paint can reach once its filter has spread it: blur and drop
/// shadows reach past the border box, and what moves the edges takes all of it. `scale` is the
/// device pixels per model pixel.
pub(crate) fn filter_reach(
    bounds: Bounds<Pixels>,
    border_box: Bounds<Pixels>,
    values: &Values,
    env: &RenderEnv,
    scale: f32,
) -> Bounds<Pixels> {
    let Some(steps) = steps(values, env) else {
        return bounds;
    };
    let whole = steps
        .iter()
        .any(|step| matches!(step, Step::EdgeStretch(_) | Step::EdgeExtend(_)));
    let bounds = if whole {
        bounds.union(&border_box)
    } else {
        bounds
    };
    let [left, top, right, bottom] = crate::effect_group::extent(&steps).map(|v| v * scale);
    Bounds {
        origin: point(bounds.left() - px(left), bounds.top() - px(top)),
        size: size(
            bounds.size.width + px(left + right),
            bounds.size.height + px(top + bottom),
        ),
    }
}

/// Whether `paintOrder` puts the stroke below the fill. Parts it does not name follow in
/// the order fill, stroke, markers (SVG 2 §13.8).
pub(crate) fn stroke_first(values: &Values) -> bool {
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
        raster.for_each_in(area, radii, |pixel, _, share| {
            raster::mix(pixel, ink, share)
        });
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
        // An unreadable layer is skipped, as the GPU path skips it.
        let _ = raster::layer(
            raster,
            layer,
            bounds,
            values,
            env,
            ("paddingBox", "borderBox"),
            radii,
            |pixel, source| blend::composite(pixel, source, mode),
        );
    }
    Some(())
}

/// The mask value of every pixel: each layer's alpha or luminance, composited in order.
pub(crate) fn mask(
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

/// What the CPU draws of a box's background: the filter steps of its group, whether its
/// mask applies, and the property a failure is reported under.
struct BoxEffect {
    group: Vec<Step>,
    masked: bool,
    effect: &'static str,
}

impl BoxEffect {
    /// The CPU effect of a box's background, or `None` when the GPU background paint runs.
    /// `content` says whether the box paints anything besides its background.
    fn of(values: &Values, env: &RenderEnv, content: bool) -> Option<Self> {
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
            return None;
        }
        if masked
            && let Some(reason) = layers(values, "maskLayers")
                .iter()
                .find_map(|layer| unreadable(layer, env))
        {
            // Drawn unmasked, as before; the report names the reason.
            raster::report("maskLayers", reason);
            return None;
        }
        let effect = if masked {
            "maskLayers"
        } else if group.is_empty() {
            "fillLayers"
        } else {
            "filter"
        };
        Some(Self {
            group,
            masked,
            effect,
        })
    }
}

/// Whether the background of a box that paints nothing else is several layers on the GPU.
/// Opacity applies to all of them together (CSS Color 4 §3.3).
pub(crate) fn paints_layers_apart(values: &Values, env: &RenderEnv) -> bool {
    let colored = ["backgroundColor", "background"]
        .iter()
        .find_map(|name| color(values, name))
        .is_some_and(|color| color & 0xff != 0);
    let dotted = values.contains_key("dotRadius");
    layers(values, "fillLayers").len() + usize::from(colored) + usize::from(dotted) > 1
        && BoxEffect::of(values, env, false).is_none()
}

/// Paints the box's background when it needs the CPU: background blend modes, a mask, or
/// a filter that needs a group. Returns `false` when the GPU background paint should run.
/// `content` says whether the box paints anything besides its background.
pub(crate) fn paint_background(
    node: &dui_layout::BoxNode,
    values: &Values,
    env: &RenderEnv,
    (opacity, scale): (f32, f32),
    content: bool,
    window: &mut Window,
) -> bool {
    if keyword(values, "backgroundClip") == Some("text") {
        // Painted through the glyphs instead; see `glyph_paint`.
        return true;
    }
    let Some(plan) = BoxEffect::of(values, env, content) else {
        return false;
    };
    let bounds = frame(node);
    let [left, top, right, bottom] = crate::effect_group::extent(&plan.group).map(|v| v * scale);
    let area = Bounds {
        origin: point(bounds.left() - px(left), bounds.top() - px(top)),
        size: size(
            bounds.size.width + px(left + right),
            bounds.size.height + px(top + bottom),
        ),
    };
    let Some(raster_scale) = raster::fitting_scale(area, window.scale_factor()) else {
        raster::report(plan.effect, "a box effect is too large for the CPU raster");
        return false;
    };
    // The raster is built near the origin so moving the box reuses it.
    let (area, offset) = raster::local(area, raster_scale);
    let bounds = Bounds {
        origin: bounds.origin - offset,
        size: bounds.size,
    };
    let key = background_key(values, env, (bounds, raster_scale), (opacity, scale));
    let painted = raster::paint_cached(key, offset, window, || {
        let at = (area, bounds, raster_scale);
        background_raster(values, env, at, (opacity, scale), &plan)
    });
    if painted.is_none() {
        // The GPU path draws the background without the effect rather than nothing.
        raster::report(
            plan.effect,
            "a box effect could not be drawn on the CPU raster",
        );
        return false;
    }
    true
}

/// The cache key of a box's CPU background: everything its raster is drawn from.
fn background_key(
    values: &Values,
    env: &RenderEnv,
    (bounds, raster_scale): (Bounds<Pixels>, f32),
    (opacity, scale): (f32, f32),
) -> String {
    let current = color(values, "color").unwrap_or(0x000000ff);
    format!(
        "box:{bounds:?}@{raster_scale}*{opacity}/{scale}/{}x{}/{}:{:?}|{:?}|{:?}|{:?}|{:?}|{current}|{}",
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
        insets(values),
    )
}

/// The values with their lengths in model pixels: the painted ones divided by `scale`.
fn unscaled(values: &Values, scale: f32) -> Values {
    values
        .iter()
        .map(|(name, value)| {
            let mut value = value.clone();
            value.scale_pixels(1.0 / scale);
            (name.clone(), value)
        })
        .collect()
}

/// The raster of a box's CPU background: its fill layers, the group's filter steps, the
/// mask and the opacity. `area` is the raster's extent and `bounds` the box, both local.
fn background_raster(
    values: &Values,
    env: &RenderEnv,
    (area, bounds, raster_scale): (Bounds<Pixels>, Bounds<Pixels>, f32),
    (opacity, scale): (f32, f32),
    plan: &BoxEffect,
) -> Option<Raster> {
    let mut raster = Raster::new(area, raster_scale)?;
    // Fill and mask layers hold model lengths, so they are evaluated in model pixels: the
    // box divided by the painter scale, on a raster with that many more pixels per unit.
    let model = Bounds {
        origin: point(bounds.origin.x / scale, bounds.origin.y / scale),
        size: size(bounds.size.width / scale, bounds.size.height / scale),
    };
    let unscaled = &unscaled(values, scale);
    let current = color(values, "color").unwrap_or(0x000000ff);
    raster.scale = raster_scale * scale;
    background(&mut raster, model, unscaled, env)?;
    raster.scale = raster_scale;
    crate::effect_group::apply(
        &mut raster,
        &plan.group,
        scale * raster_scale,
        current,
        bounds,
    );
    if plan.masked {
        raster.scale = raster_scale * scale;
        let coverage = mask(&raster, model, unscaled, env);
        raster.scale = raster_scale;
        for (pixel, coverage) in raster.pixels.iter_mut().zip(coverage?) {
            *pixel = pixel.map(|value| value * coverage);
        }
    }
    for pixel in &mut raster.pixels {
        *pixel = pixel.map(|value| value * opacity);
    }
    Some(raster)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_model_check_follows_what_the_cpu_group_draws() {
        // reports-6: what the model already shows is refused before painting.
        let with = |child: Value| json!({"children":[child]});
        let style = |property: &str, value: Value| {
            json!({"kind":"element","tag":"div","style":[{"property":property,"value":value}],
                "children":[]})
        };
        let values = Values::new();
        let moved = json!({"kind":"transforms","operations":[
            {"translate":{"x":{"value":4,"unit":"px"},"y":{"value":0,"unit":"px"}}},
            {"scale":{"x":2,"y":2}}]});
        assert!(!group_refusal(&with(style("transform", moved)), &values));
        let stretched = json!({"kind":"transforms","operations":[{"scale":{"x":2,"y":1}}]});
        assert!(group_refusal(&with(style("transform", stretched)), &values));
        let rotated = json!({"kind":"transforms","operations":[{"rotate":{"degrees":30}}]});
        assert!(group_refusal(&with(style("transform", rotated)), &values));
        let item = json!({"kind":"element","tag":"li","children":[]});
        assert!(group_refusal(&with(item), &values));
        let unmarked = style("listStyleType", json!({"kind":"keyword","value":"none"}));
        let mut unmarked = unmarked;
        unmarked["tag"] = json!("li");
        assert!(!group_refusal(&with(unmarked), &values));
        let ellipsis = style("textOverflow", json!({"kind":"keyword","value":"ellipsis"}));
        assert!(group_refusal(&with(ellipsis), &values));
        let sides = json!({"kind":"element","tag":"div","children":[],"style":[
            {"property":"borderTopColor","value":{"kind":"color","value":"#ff0000"}},
            {"property":"borderLeftColor","value":{"kind":"color","value":"#0000ff"}}]});
        assert!(group_refusal(&with(sides), &values));
    }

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
    fn a_blurred_box_off_screen_reaches_into_view() {
        let env = RenderEnv::default();
        let blur = values(&[(
            "filter",
            RValue::FillLayers(
                json!({"kind":"filters","operations":[{"kind":"blur","radius":{"value":60,"unit":"px"}}]}),
            ),
        )]);
        let off_screen = Bounds {
            origin: point(px(-200.0), px(0.0)),
            size: size(px(200.0), px(200.0)),
        };
        let view = Bounds {
            origin: point(px(0.0), px(0.0)),
            size: size(px(400.0), px(400.0)),
        };
        assert!(!off_screen.intersects(&view));
        let reach = filter_reach(off_screen, off_screen, &blur, &env, 1.0);
        assert!(reach.intersects(&view));
        assert_eq!(reach.right(), px(180.0));
        assert_eq!(
            filter_reach(off_screen, off_screen, &values(&[]), &env, 1.0),
            off_screen
        );
    }

    #[test]
    fn unreadable_layers_and_emoji_keep_a_reason() {
        let env = RenderEnv::default();
        let leaf = json!({"kind":"element","tag":"i","children":[]});
        let missing = values(&[(
            "maskLayers",
            RValue::FillLayers(json!({"layers":[{"paint":{"kind":"image",
                "source":{"kind":"project","path":"missing-icon.svg"}}}]})),
        )]);
        assert!(matches!(
            support(&leaf, &missing, "maskLayers", &env),
            Some(Err(_))
        ));
        let grey = values(&[(
            "filter",
            RValue::FillLayers(
                json!({"kind":"filters","operations":[{"kind":"grayscale","amount":1}]}),
            ),
        )]);
        let thumb = json!({"kind":"element","tag":"div","children":[
            {"kind":"element","tag":"span","parts":[{"value":"\u{1F44D} Done"}],"children":[]}
        ]});
        assert_eq!(
            support(&thumb, &grey, "filter", &env),
            Some(Err(EMOJI_REASON))
        );
        // A blended list with a layer the painter cannot read keeps the fill layer reason.
        let blended = values(&[(
            "fillLayers",
            RValue::FillLayers(json!({"layers":[
                {"paint":{"kind":"linearGradient","interpolation":"unknown-space",
                    "stops":[{"color":"#000"},{"color":"#fff"}]}},
                {"paint":{"kind":"solid","color":"#ff0000"},"blendMode":"multiply"}
            ]})),
        )]);
        if crate::fill_layers::validate(
            &json!({"layers":[{"paint":{"kind":"linearGradient","interpolation":"unknown-space",
                "stops":[{"color":"#000"},{"color":"#fff"}]}}]}),
            &env,
        )
        .is_some()
        {
            assert_eq!(support(&leaf, &blended, "fillLayers", &env), None);
        }
    }

    #[test]
    fn box_raster_keys_name_the_padding_and_border_widths() {
        let thin = values(&[("paddingTop", RValue::Length(crate::LengthValue::Px(1.0)))]);
        let thick = values(&[("paddingTop", RValue::Length(crate::LengthValue::Px(4.0)))]);
        let border = values(&[(
            "borderLeftWidth",
            RValue::Length(crate::LengthValue::Px(8.0)),
        )]);
        assert_ne!(insets(&thin), insets(&thick));
        assert_ne!(insets(&border), insets(&values(&[])));
        let unrelated = values(&[("borderLeftColor", RValue::Color(0xff0000ff))]);
        assert_eq!(insets(&unrelated), insets(&values(&[])));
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
        assert_eq!(support(&parent, &with(&blur), "filter", &env), Some(Ok(())));
        let control = json!({"kind":"element","tag":"div","children":[
            {"kind":"element","tag":"input","children":[]}
        ]});
        assert_eq!(
            support(&control, &with(&blur), "filter", &env),
            Some(Err(GROUP_REASON))
        );
        let shadowed = json!({"kind":"element","tag":"div","children":[
            {"kind":"element","tag":"p","style":[{"property":"textShadow"}],"children":[]}
        ]});
        assert_eq!(
            support(&shadowed, &with(&blur), "filter", &env),
            Some(Err(GROUP_REASON))
        );
        assert_eq!(support(&parent, &with(&grey), "filter", &env), Some(Ok(())));
        let bordered = values(&[
            ("filter", blur.clone()),
            ("borderWidth", RValue::Length(crate::LengthValue::Px(1.0))),
            ("borderStyle", RValue::Keyword("solid".into())),
        ]);
        assert_eq!(support(&leaf, &bordered, "filter", &env), Some(Ok(())));
        // A blend mode is drawn by the group of its isolated ancestor, unless its own
        // subtree cannot be drawn there.
        let multiply = values(&[("blendMode", RValue::Keyword("multiply".into()))]);
        assert_eq!(support(&leaf, &multiply, "blendMode", &env), Some(Ok(())));
        assert_eq!(
            support(&control, &multiply, "blendMode", &env),
            Some(Err(BLEND_REASON))
        );
        let unknown = values(&[("blendMode", RValue::Keyword("dodge".into()))]);
        assert_eq!(
            support(&leaf, &unknown, "blendMode", &env),
            Some(Err("unknown blend mode"))
        );
        let frosted = values(&[("backdropBlur", RValue::Length(crate::LengthValue::Px(4.0)))]);
        assert_eq!(support(&leaf, &frosted, "backdropBlur", &env), Some(Ok(())));
        assert_eq!(
            support(&control, &frosted, "backdropBlur", &env),
            Some(Err(BACKDROP_REASON))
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
