//! SVG presentation attributes for the typed styles of a vector element.
//!
//! Every renderer that hands inline vector content to an SVG rasterizer needs the same
//! conversion from model values to attribute text. Keeping it here means the painters
//! cannot disagree about which styles they draw.

use SvgStyle::{Attribute, Inert, Unsupported};
use dui_core::source_model::{self as sm, StyleProperty as P, StyleValue as V};

/// What one winning style means for an element of an inline vector drawing.
#[derive(Clone, Debug, PartialEq)]
pub enum SvgStyle {
    /// Write this presentation attribute over any authored one.
    Attribute(&'static str, String),
    /// The value changes the drawing but the rasterizer has no equivalent.
    Unsupported(&'static str),
    /// The property has no effect on this vector element, or its value is the default.
    Inert,
}

/// The style that has to differ from its initial value before `property` shows anything.
pub fn activated_by(property: P) -> Option<P> {
    Some(match property {
        P::ColumnDividerWidth
        | P::ColumnDividerColor
        | P::ColumnDividerInsetCapStart
        | P::ColumnDividerInsetCapEnd
        | P::ColumnDividerInsetJunctionStart
        | P::ColumnDividerInsetJunctionEnd
        | P::ColumnDividerBreak
        | P::ColumnDividerVisibility
        | P::DividerOverlap => P::ColumnDividerStyle,
        P::RowDividerWidth
        | P::RowDividerColor
        | P::RowDividerInsetCapStart
        | P::RowDividerInsetCapEnd
        | P::RowDividerInsetJunctionStart
        | P::RowDividerInsetJunctionEnd
        | P::RowDividerBreak
        | P::RowDividerVisibility => P::RowDividerStyle,
        P::PerspectiveOriginX | P::PerspectiveOriginY => P::PerspectiveDistance,
        P::TextStrokeColor => P::TextStrokeWidth,
        P::TextFitMinimumSize | P::TextFitMaximumSize => P::TextFit,
        P::TextBoxEdge => P::TextBoxTrim,
        P::TextEmphasisColor | P::TextEmphasisPosition => P::TextEmphasisMark,
        P::InitialLetterSink => P::InitialLetterSize,
        P::FontSizeAdjustMetric => P::FontSizeAdjust,
        P::ElevationAmbientColor
        | P::ElevationSpotColor
        | P::ElevationLight
        | P::ElevationUnderBox => P::Elevation,
        P::ContentTintMode => P::ContentTintColor,
        P::SurfaceMaterialTint => P::SurfaceMaterial,
        P::ScrollEdgeEffectLength => P::ScrollEdgeEffect,
        _ => return None,
    })
}

/// Styles that only vector drawings can show. On an ordinary box they are carried for
/// vector descendants and paint nothing themselves.
pub fn only_affects_vectors(property: P) -> bool {
    matches!(
        property,
        P::FillPaint
            | P::FillOpacity
            | P::StrokePaint
            | P::StrokeWidth
            | P::StrokeLineCap
            | P::StrokeLineJoin
            | P::StrokeMiterlimit
            | P::StrokeDashArray
            | P::StrokeDashOffset
            | P::StrokeOpacity
            | P::FillRule
            | P::ClipFillRule
            | P::GradientStopColor
            | P::GradientStopOpacity
            | P::TextAnchor
            | P::PaintOrder
            | P::EdgeRendering
            | P::StrokeScaling
            | P::DominantBaseline
            | P::AlignmentBaseline
            | P::MaskChannel
            | P::VectorColorInterpolation
            | P::FilterColorSpace
            | P::FilterFloodColor
            | P::FilterFloodOpacity
            | P::FilterLightingColor
            | P::ShapeX
            | P::ShapeY
            | P::ShapeCenterX
            | P::ShapeCenterY
            | P::ShapeRadius
            | P::ShapeRadiusX
            | P::ShapeRadiusY
            | P::PathMarkerStart
            | P::PathMarkerMid
            | P::PathMarkerEnd
            | P::PathData
            | P::VectorViewBox
            | P::StrokeAlignment
            | P::StrokeWaveAmplitude
            | P::StrokeWaveLength
    )
}

/// SVG 2 §13.7: the elements that draw markers at their vertices, and the elements that
/// pass the inherited marker properties on to them, among them `use` to its instance.
const MARKERS: &[&str] = &[
    "path", "line", "polyline", "polygon", "use", "svg", "g", "a", "defs", "symbol", "marker",
    "pattern", "clipPath", "mask", "switch",
];

/// SVG 2 §9 geometry properties `x`, `y`, `width` and `height` apply to these elements.
/// Chrome ignores the CSS properties on a nested `svg` and keeps its attributes; on the
/// outermost `svg` they size the layout box, so callers skip that element.
const POSITIONED: &[&str] = &["rect", "image", "foreignObject"];

/// The attribute a style becomes on `tag`, or `None` when the property is not one of the
/// vector styles this conversion covers. `length_px` resolves a non-percentage length
/// against the element.
pub fn svg_style(
    tag: &str,
    property: P,
    value: &V,
    length_px: impl Fn(&sm::Length) -> Option<f64>,
) -> Option<SvgStyle> {
    let declared = Declared {
        tag,
        value,
        length_px: &length_px,
    };
    declared
        .paint(property)
        .or_else(|| declared.stroke(property))
        .or_else(|| declared.text(property))
        .or_else(|| declared.geometry(property))
        .or_else(|| declared.filter(property))
}

/// Whether [`svg_style`] covers a property on `tag`. That depends on no value, so a caller can
/// ask before it reads one.
pub fn is_svg_style(tag: &str, property: P) -> bool {
    svg_style(tag, property, &V::Number { value: 0.0 }, |_| None).is_some()
}

const BASELINES: &[(&str, &str)] = &[
    ("text-top", "text-before-edge"),
    ("text-bottom", "text-after-edge"),
];

/// One declared value on one element, read as the attributes that need its kind.
struct Declared<'a> {
    tag: &'a str,
    value: &'a V,
    length_px: &'a dyn Fn(&sm::Length) -> Option<f64>,
}

impl Declared<'_> {
    fn color(&self, name: &'static str) -> SvgStyle {
        match self.value {
            V::Color { value, .. } => Attribute(name, value.clone()),
            V::Keyword { value } if value == "none" => Attribute(name, value.clone()),
            _ => Unsupported("the vector color is unresolved"),
        }
    }

    fn number(&self, name: &'static str) -> SvgStyle {
        match self.value {
            V::Number { value } => Attribute(name, value.to_string()),
            _ => Unsupported("the vector number is unresolved"),
        }
    }

    fn length_text(&self, value: &sm::Length) -> Option<String> {
        if value.unit == sm::LengthUnit::Percent {
            Some(format!("{}%", value.value))
        } else {
            (self.length_px)(value).map(|px| px.to_string())
        }
    }

    fn length(&self, name: &'static str) -> SvgStyle {
        match self.value {
            V::Length { value, unit } => self
                .length_text(&sm::Length {
                    value: *value,
                    unit: *unit,
                })
                .map_or(Unsupported("the vector length is unresolved"), |text| {
                    Attribute(name, text)
                }),
            V::Keyword { value } if value == "auto" => Attribute(name, value.clone()),
            _ => Unsupported("the vector length is unresolved"),
        }
    }

    /// Model keywords that differ from the SVG spelling are listed; others are the same.
    fn keyword(&self, name: &'static str, spelling: &[(&str, &str)]) -> SvgStyle {
        match self.value {
            V::Keyword { value } => Attribute(
                name,
                spelling
                    .iter()
                    .find(|(model, _)| model == value)
                    .map_or(value.as_str(), |(_, svg)| svg)
                    .to_owned(),
            ),
            _ => Unsupported("the vector keyword is unresolved"),
        }
    }

    fn reference(&self, name: &'static str) -> SvgStyle {
        match self.value {
            V::Keyword { value } if value == "none" => Attribute(name, value.clone()),
            V::Keyword { value } if sm::element_reference_id(value).is_some() => {
                Attribute(name, format!("url({value})"))
            }
            _ => Unsupported("the element reference is unresolved"),
        }
    }

    fn is_default(&self, default: &str) -> bool {
        matches!(self.value, V::Keyword { value } if value == default)
    }

    fn on(&self, tags: &[&str], style: SvgStyle) -> SvgStyle {
        if tags.contains(&self.tag) {
            style
        } else {
            Inert
        }
    }

    /// Paints, opacities, rules of filling and what is shown at all.
    fn paint(&self, property: P) -> Option<SvgStyle> {
        Some(match property {
            P::Color => self.color("color"),
            P::FillPaint => self.color("fill"),
            P::StrokePaint => self.color("stroke"),
            P::Opacity => self.number("opacity"),
            P::FillOpacity => self.number("fill-opacity"),
            P::StrokeOpacity => self.number("stroke-opacity"),
            P::FillRule => self.keyword("fill-rule", &[]),
            P::ClipFillRule => self.keyword("clip-rule", &[]),
            P::GradientStopColor => self.on(&["stop"], self.color("stop-color")),
            P::GradientStopOpacity => self.on(&["stop"], self.number("stop-opacity")),
            P::PaintOrder => self.keyword("paint-order", &[]),
            P::EdgeRendering => self.keyword(
                "shape-rendering",
                &[
                    ("speed", "optimizeSpeed"),
                    ("crisp", "crispEdges"),
                    ("precise", "geometricPrecision"),
                ],
            ),
            P::MaskChannel => self.on(&["mask"], self.keyword("mask-type", &[])),
            // SVG 1.1 §12.7.4; inherited, so containers pass it on to their gradients.
            P::VectorColorInterpolation => self.keyword(
                "color-interpolation",
                &[("srgb", "sRGB"), ("linear-rgb", "linearRGB")],
            ),
            // Chrome hides a `display: none` graphic or group but still draws a marker that is.
            // A resource that is `display: none` is left out by the caller.
            P::Display if self.tag == "marker" => Inert,
            P::Display => match self.value {
                V::Keyword { value } if value == "none" => Attribute("display", value.clone()),
                V::Keyword { .. } => Attribute("display", "inline".into()),
                _ => Unsupported("the vector display is unresolved"),
            },
            P::Visibility => match self.value {
                V::Keyword { value }
                    if matches!(value.as_str(), "visible" | "hidden" | "collapse") =>
                {
                    Attribute("visibility", value.clone())
                }
                _ => Unsupported("the vector visibility is unresolved"),
            },
            _ => return None,
        })
    }

    /// Strokes, their markers and the parts of an outline they cover.
    fn stroke(&self, property: P) -> Option<SvgStyle> {
        Some(match property {
            P::StrokeWidth => self.length("stroke-width"),
            P::StrokeDashOffset => self.length("stroke-dashoffset"),
            P::StrokeMiterlimit => self.number("stroke-miterlimit"),
            P::StrokeLineCap => self.keyword("stroke-linecap", &[]),
            P::StrokeLineJoin => self.keyword("stroke-linejoin", &[]),
            P::StrokeDashArray => {
                if let V::DashPattern { dashes } = self.value {
                    dashes
                        .iter()
                        .map(|dash| dash.single().and_then(|length| self.length_text(length)))
                        .collect::<Option<Vec<_>>>()
                        .map_or(Unsupported("the dash pattern is unresolved"), |dashes| {
                            Attribute("stroke-dasharray", dashes.join(" "))
                        })
                } else {
                    self.keyword("stroke-dasharray", &[])
                }
            }
            P::StrokeScaling if self.is_default("scaled") => Inert,
            // SVG 2 §13.1: a fixed stroke is drawn in the host coordinate space.
            P::StrokeScaling => Attribute("vector-effect", "non-scaling-stroke".into()),
            P::PathMarkerStart => self.on(MARKERS, self.reference("marker-start")),
            P::PathMarkerMid => self.on(MARKERS, self.reference("marker-mid")),
            P::PathMarkerEnd => self.on(MARKERS, self.reference("marker-end")),
            P::PathTrimStart if matches!(self.value, V::Number { value } if *value == 0.0) => Inert,
            P::PathTrimEnd if matches!(self.value, V::Number { value } if *value == 1.0) => Inert,
            P::PathTrimStart | P::PathTrimEnd => {
                Unsupported("the SVG rasterizer cannot trim an outline by length")
            }
            P::StrokeAlignment => stroke_alignment(self.value),
            // The wave a stroke is drawn as has no SVG attribute; the serializer reads these
            // two, in user units, and draws the wave itself.
            P::StrokeWaveAmplitude if matches!(self.value, V::Length { value, .. } if *value == 0.0) => {
                Inert
            }
            P::StrokeWaveLength if matches!(self.value, V::Length { value, .. } if *value == 0.0) => {
                Inert
            }
            P::StrokeWaveAmplitude => self.length("stroke-wave-amplitude"),
            P::StrokeWaveLength => self.length("stroke-wave-length"),
            _ => return None,
        })
    }

    /// Fonts, spacing, direction and baselines of text.
    fn text(&self, property: P) -> Option<SvgStyle> {
        Some(match property {
            P::FontSize => self.length("font-size"),
            P::FontFamily => self.keyword("font-family", &[]),
            P::FontStyle => self.keyword("font-style", &[]),
            P::FontWeight => match self.value {
                V::Keyword { value } => Attribute("font-weight", value.clone()),
                _ => self.number("font-weight"),
            },
            P::LetterSpacing if self.is_default("normal") => {
                Attribute("letter-spacing", "0".into())
            }
            P::LetterSpacing => self.length("letter-spacing"),
            P::WordSpacing if self.is_default("normal") => Attribute("word-spacing", "0".into()),
            P::WordSpacing => self.length("word-spacing"),
            P::TextAnchor => self.keyword("text-anchor", &[]),
            // SVG 2 §11.10.1: the inline base direction decides which side `start` and `end`
            // anchor, and the order of bidirectional runs.
            // Containers pass the direction on to their text, as the page passes it to the
            // outermost drawing.
            P::WritingDirection => self.on(
                &[
                    "svg", "g", "a", "switch", "symbol", "text", "tspan", "textPath",
                ],
                self.keyword("direction", &[]),
            ),
            P::DominantBaseline => self.keyword("dominant-baseline", BASELINES),
            P::AlignmentBaseline => self.keyword("alignment-baseline", BASELINES),
            _ => return None,
        })
    }

    /// The place, size and outline of a shape.
    fn geometry(&self, property: P) -> Option<SvgStyle> {
        Some(match property {
            // Chrome moves a `use` instance by CSS `x` and `y`, but ignores its CSS size.
            P::ShapeX if self.tag == "use" => self.length("x"),
            P::ShapeY if self.tag == "use" => self.length("y"),
            P::ShapeX => self.on(POSITIONED, self.length("x")),
            P::ShapeY => self.on(POSITIONED, self.length("y")),
            // SVG 2 §9: `auto` is 0 on a rectangle and the intrinsic size on an image.
            P::Width | P::Height => {
                let name = if property == P::Width {
                    "width"
                } else {
                    "height"
                };
                match self.value {
                    V::Keyword { value } if value == "auto" => match self.tag {
                        "rect" | "foreignObject" => Attribute(name, "0".into()),
                        "image" => Unsupported("an automatic image size needs its intrinsic size"),
                        _ => Inert,
                    },
                    _ if POSITIONED.contains(&self.tag) => self.length(name),
                    _ => Inert,
                }
            }
            P::ShapeCenterX => self.on(&["circle", "ellipse"], self.length("cx")),
            P::ShapeCenterY => self.on(&["circle", "ellipse"], self.length("cy")),
            P::ShapeRadius => self.on(&["circle"], self.length("r")),
            P::ShapeRadiusX => self.on(&["ellipse", "rect"], self.length("rx")),
            P::ShapeRadiusY => self.on(&["ellipse", "rect"], self.length("ry")),
            P::PathData => self.on(&["path"], path_data(self.value)),
            P::VectorViewBox => self.on(
                &["svg", "symbol", "marker", "pattern"],
                view_box(self.value),
            ),
            _ => return None,
        })
    }

    /// The colors of filter primitives.
    fn filter(&self, property: P) -> Option<SvgStyle> {
        Some(match property {
            P::FilterColorSpace => match self.value {
                V::Keyword { value } => Attribute(
                    "color-interpolation-filters",
                    if filters_in_linear_light(value) {
                        "linearRGB"
                    } else {
                        "sRGB"
                    }
                    .into(),
                ),
                _ => Unsupported("the filter color space is unresolved"),
            },
            P::FilterFloodColor => self.on(&["feFlood", "feDropShadow"], self.color("flood-color")),
            P::FilterFloodOpacity => {
                self.on(&["feFlood", "feDropShadow"], self.number("flood-opacity"))
            }
            P::FilterLightingColor => self.on(
                &["feDiffuseLighting", "feSpecularLighting"],
                self.color("lighting-color"),
            ),
            _ => return None,
        })
    }
}

/// The `d` attribute of a path from one `path()` shape, or no outline for `none`.
fn path_data(value: &V) -> SvgStyle {
    match value {
        V::ClipShape { clips } => match clips.as_slice() {
            [
                sm::ClipShapeClip {
                    shape: sm::ClipShape::Path(path),
                    reference_box: None,
                },
            ] => SvgStyle::Attribute("d", path_text(&path.path.segments)),
            _ => SvgStyle::Unsupported("the path data is not one path"),
        },
        V::Keyword { value } if value == "none" => SvgStyle::Attribute("d", String::new()),
        _ => SvgStyle::Unsupported("the path data is unresolved"),
    }
}

/// SVG path data of absolute path segments (SVG 2 §9.3).
pub fn path_text(segments: &[sm::PathSegment]) -> String {
    use sm::PathSegment as S;
    let parts: Vec<String> = segments
        .iter()
        .map(|segment| match segment {
            S::Move { x, y } => format!("M{x} {y}"),
            S::Line { x, y } => format!("L{x} {y}"),
            S::Cubic {
                x1,
                y1,
                x2,
                y2,
                x,
                y,
            } => format!("C{x1} {y1} {x2} {y2} {x} {y}"),
            S::Quadratic { x1, y1, x, y } => format!("Q{x1} {y1} {x} {y}"),
            S::Arc {
                rx,
                ry,
                rotation,
                large_arc,
                sweep,
                x,
                y,
            } => format!(
                "A{rx} {ry} {rotation} {} {} {x} {y}",
                u8::from(*large_arc),
                u8::from(*sweep)
            ),
            S::Close => "Z".to_owned(),
        })
        .collect();
    parts.join(" ")
}

/// The `viewBox` attribute from one rectangle in user units (SVG 2 §8.6).
fn view_box(value: &V) -> SvgStyle {
    let V::ClipShape { clips } = value else {
        return match value {
            V::Keyword { value } if value == "none" => SvgStyle::Inert,
            _ => SvgStyle::Unsupported("the view box is unresolved"),
        };
    };
    let [
        sm::ClipShapeClip {
            shape: sm::ClipShape::Xywh(rect),
            reference_box: None,
        },
    ] = clips.as_slice()
    else {
        return SvgStyle::Unsupported("the view box is not one rectangle");
    };
    let rect = &rect.xywh;
    let user = |length: &sm::LengthSum| {
        length
            .single()
            .filter(|length| length.unit == sm::LengthUnit::Px)
            .map(|length| length.value)
    };
    match (
        user(&rect.x),
        user(&rect.y),
        user(&rect.width),
        user(&rect.height),
    ) {
        (Some(x), Some(y), Some(width), Some(height)) => {
            SvgStyle::Attribute("viewBox", format!("{x} {y} {width} {height}"))
        }
        _ => SvgStyle::Unsupported("the view box is not in user units"),
    }
}

/// Where a stroke lies across its outline. The SVG Strokes draft spells the inside and
/// outside `stroke-alignment: inner | outer`; the serializer draws them, since the
/// rasterizer centers every stroke.
fn stroke_alignment(value: &V) -> SvgStyle {
    match value {
        V::Number { value } if *value == 0.0 => SvgStyle::Inert,
        V::Number { value } if *value == -1.0 => {
            SvgStyle::Attribute("stroke-alignment", "inner".into())
        }
        V::Number { value } if *value == 1.0 => {
            SvgStyle::Attribute("stroke-alignment", "outer".into())
        }
        V::Number { .. } => {
            SvgStyle::Unsupported("a stroke between its outline and one side is not drawn")
        }
        _ => SvgStyle::Unsupported("the stroke alignment is unresolved"),
    }
}

/// The typed transform inputs of one vector element.
#[derive(Clone, Copy, Debug, Default)]
pub struct SvgTransformInput<'a> {
    pub transform: Option<&'a V>,
    pub origin_x: Option<&'a V>,
    pub origin_y: Option<&'a V>,
    pub reference_box: Option<&'a V>,
    /// The width and height of the nearest viewport's user space: its `viewBox` size, or
    /// its size when it has no `viewBox`.
    pub viewport: Option<(f64, f64)>,
    /// The element's own box in its user space as `[x, y, width, height]`, measured by the
    /// renderer for the box [`svg_object_box`] names.
    pub object_box: Option<[f64; 4]>,
}

/// Which of an element's own boxes a transform reference box names. CSS Transforms 1 §6:
/// an SVG element has no CSS layout box, so `content-box` is its `fill-box` (the object
/// bounding box) and `border-box` its `stroke-box` (the stroke bounding box).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SvgObjectBox {
    Fill,
    Stroke,
}

/// The element's own box a transform is drawn around, or `None` for the view box (or a
/// reference box that is not resolved).
pub fn svg_object_box(reference_box: Option<&V>) -> Option<SvgObjectBox> {
    match reference_box {
        Some(V::Keyword { value }) => match value.as_str() {
            "fillBox" | "contentBox" => Some(SvgObjectBox::Fill),
            "strokeBox" | "borderBox" => Some(SvgObjectBox::Stroke),
            _ => None,
        },
        _ => None,
    }
}

/// The transform attribute of a vector element from its CSS transform, origin and
/// reference box (CSS Transforms 1 §6-§8). `None` means no transform is declared. An SVG
/// element has no CSS layout box, so its origin defaults to `0 0` and `content-box` and
/// `border-box` mean `fill-box` and `stroke-box`. A view box is positioned at the user-space
/// origin and has the viewport's size; a fill or stroke box needs the element's bounding
/// box, which only origin-independent translations do without.
pub fn svg_transform(
    tag: &str,
    input: SvgTransformInput<'_>,
    length_px: impl Fn(&sm::Length) -> Option<f64>,
) -> Option<SvgStyle> {
    use SvgStyle::{Attribute, Inert, Unsupported};
    let name = match tag {
        "linearGradient" | "radialGradient" => "gradientTransform",
        "pattern" => "patternTransform",
        _ => "transform",
    };
    let operations = match input.transform? {
        V::Transforms { operations } => operations,
        _ => return Some(Unsupported("the vector transform is unresolved")),
    };
    let view_box = match input.reference_box {
        None => true,
        Some(V::Keyword { value }) if value == "viewBox" => true,
        reference if svg_object_box(reference).is_some() => false,
        Some(_) => return Some(Unsupported("the transform reference box is unresolved")),
    };
    // The reference box: the view box at the user-space origin with the viewport's size,
    // or the element's own measured box.
    let reference = if view_box {
        input
            .viewport
            .map(|(width, height)| [0.0, 0.0, width, height])
    } else {
        input.object_box
    };
    use crate::transform::{affine, operations_matrix, plane};
    if operations
        .iter()
        .any(|operation| matches!(operation, sm::TransformOperation::TranslateInContainer(_)))
    {
        return Some(Unsupported(
            "a move by the size of a container is not drawn on a vector element, which has none",
        ));
    }
    if operations
        .iter()
        .any(|operation| matches!(operation, sm::TransformOperation::Offset(_)))
    {
        return Some(Unsupported(
            "a motion path offset on a vector element is not drawn",
        ));
    }
    if operations.is_empty() {
        return Some(Inert);
    }
    // Percentages refer to the reference box.
    let resolve = |length: &sm::Length, size: f64| {
        if length.unit == sm::LengthUnit::Percent {
            reference.map(|_| length.value / 100.0 * size)
        } else {
            length_px(length)
        }
    };
    let [left, top, width, height] = reference.unwrap_or_default();
    // The model keeps the list in paint-time order; the matrix composes it as written.
    let Some(matrix) = operations_matrix(operations, width, height, &resolve) else {
        let percentage = operations.iter().any(|operation| match operation {
            sm::TransformOperation::Translate(op) => {
                op.translate.x.unit == sm::LengthUnit::Percent
                    || op.translate.y.unit == sm::LengthUnit::Percent
            }
            sm::TransformOperation::Scale(_)
            | sm::TransformOperation::Rotate(_)
            | sm::TransformOperation::Skew(_)
            | sm::TransformOperation::Matrix(_)
            | sm::TransformOperation::Rotate3d(_)
            | sm::TransformOperation::Perspective(_)
            | sm::TransformOperation::Matrix3d(_)
            | sm::TransformOperation::Offset(_)
            | sm::TransformOperation::TranslateInContainer(_) => false,
        });
        return Some(Unsupported(if percentage && reference.is_none() {
            "a percentage translation needs the element's reference box"
        } else {
            "a transform length is unresolved in the drawing's user space"
        }));
    };
    // An SVG element is drawn in its parent's plane; a perspective has no plane image.
    let Some([a, b, c, d, e, f]) = affine(&plane(&matrix)) else {
        return Some(Unsupported(
            "a perspective transform of a vector element is not drawn",
        ));
    };
    let linear_identity = [a - 1.0, b, c, d - 1.0]
        .iter()
        .all(|value| value.abs() <= 1e-12);
    let origin = |value: Option<&V>, horizontal: bool| match value {
        None => Some(0.0),
        Some(V::Length { value, unit }) => resolve(
            &sm::Length {
                value: *value,
                unit: *unit,
            },
            if horizontal { width } else { height },
        ),
        Some(_) => None,
    };
    // The origin is placed in the reference box (CSS Transforms 1 §8).
    let (x, y) = if linear_identity {
        (0.0, 0.0)
    } else if reference.is_none() && !view_box {
        return Some(Unsupported(
            "a transform around a fill or stroke box origin needs the element's bounding box",
        ));
    } else if name != "transform" && (input.origin_x.is_some() || input.origin_y.is_some()) {
        return Some(Unsupported(
            "a paint server transform origin is not drawn by the SVG rasterizer",
        ));
    } else {
        match origin(input.origin_x, true).zip(origin(input.origin_y, false)) {
            Some((x, y)) => (left + x, top + y),
            None => return Some(Unsupported("the transform origin is unresolved")),
        }
    };
    let number = |value: f64| {
        let rounded = (value * 1e6).round() / 1e6;
        if rounded == 0.0 {
            "0".to_owned()
        } else {
            rounded.to_string()
        }
    };
    // translate(origin) · M · translate(-origin)
    let e = e + x - (a * x + c * y);
    let f = f + y - (b * x + d * y);
    Some(Attribute(
        name,
        format!(
            "matrix({} {} {} {} {} {})",
            number(a),
            number(b),
            number(c),
            number(d),
            number(e),
            number(f)
        ),
    ))
}

/// Whether filter primitives with this `filterColorSpace` work in linear light. Filter
/// Effects 1 lets a user agent choose for `auto`; Chrome draws it in sRGB (measured:
/// `feFuncR` with slope 0.4 on #808080 gives 51, as `srgb` does, not 83).
pub fn filters_in_linear_light(keyword: &str) -> bool {
    keyword == "linear-srgb"
}

/// The SVG spelling of an attribute that may use the JSX camel-case spelling. Attributes
/// whose SVG name is itself camel case, such as `viewBox`, are unchanged.
pub fn svg_attribute_name(name: &str) -> String {
    if name.contains(':') || !name.bytes().any(|byte| byte.is_ascii_uppercase()) {
        return name.to_owned();
    }
    let mut kebab = String::with_capacity(name.len() + 2);
    for character in name.chars() {
        if character.is_ascii_uppercase() {
            kebab.push('-');
        }
        kebab.push(character.to_ascii_lowercase());
    }
    if HYPHENATED_ATTRIBUTES.contains(&kebab.as_str()) {
        kebab
    } else {
        name.to_owned()
    }
}

/// Hyphenated SVG attributes (SVG 2 attribute index and Filter Effects 1).
const HYPHENATED_ATTRIBUTES: &[&str] = &[
    "alignment-baseline",
    "baseline-shift",
    "clip-path",
    "clip-rule",
    "color-interpolation",
    "color-interpolation-filters",
    "dominant-baseline",
    "fill-opacity",
    "fill-rule",
    "flood-color",
    "flood-opacity",
    "font-family",
    "font-size",
    "font-size-adjust",
    "font-stretch",
    "font-style",
    "font-variant",
    "font-weight",
    "image-rendering",
    "letter-spacing",
    "lighting-color",
    "marker-end",
    "marker-mid",
    "marker-start",
    "mask-type",
    "paint-order",
    "pointer-events",
    "shape-rendering",
    "stop-color",
    "stop-opacity",
    "stroke-dasharray",
    "stroke-dashoffset",
    "stroke-linecap",
    "stroke-linejoin",
    "stroke-miterlimit",
    "stroke-opacity",
    "stroke-width",
    "text-anchor",
    "text-decoration",
    "text-overflow",
    "text-rendering",
    "transform-origin",
    "unicode-bidi",
    "vector-effect",
    "white-space",
    "word-spacing",
    "writing-mode",
];

/// Whether `tag` names an SVG element the rasterizer draws or uses as a resource.
pub fn is_svg_content_tag(tag: &str) -> bool {
    matches!(
        tag,
        "svg"
            | "g"
            | "a"
            | "defs"
            | "symbol"
            | "switch"
            | "use"
            | "title"
            | "desc"
            | "circle"
            | "ellipse"
            | "line"
            | "path"
            | "polygon"
            | "polyline"
            | "rect"
            | "image"
            | "text"
            | "tspan"
            | "textPath"
            | "clipPath"
            | "mask"
            | "marker"
            | "pattern"
            | "linearGradient"
            | "radialGradient"
            | "stop"
            | "filter"
            | "feBlend"
            | "feColorMatrix"
            | "feComponentTransfer"
            | "feComposite"
            | "feConvolveMatrix"
            | "feDiffuseLighting"
            | "feDisplacementMap"
            | "feDistantLight"
            | "feDropShadow"
            | "feFlood"
            | "feFuncA"
            | "feFuncB"
            | "feFuncG"
            | "feFuncR"
            | "feGaussianBlur"
            | "feImage"
            | "feMerge"
            | "feMergeNode"
            | "feMorphology"
            | "feOffset"
            | "fePointLight"
            | "feSpecularLighting"
            | "feSpotLight"
            | "feTile"
            | "feTurbulence"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keyword(value: &str) -> V {
        V::Keyword {
            value: value.into(),
        }
    }

    fn style(tag: &str, property: P, value: V) -> Option<SvgStyle> {
        svg_style(tag, property, &value, |length| {
            (length.unit == sm::LengthUnit::Px).then_some(length.value)
        })
    }

    #[test]
    fn whether_a_style_is_covered_depends_on_no_value() {
        let schema = include_str!("../../../schemas/source-model.v1.schema.json");
        let schema: serde_json::Value = serde_json::from_str(schema).expect("schema");
        let names = &schema["$defs"]["styleProperty"]["enum"];
        let properties: Vec<P> = serde_json::from_value(names.clone()).expect("properties");
        let values = [
            keyword("none"),
            keyword("inherit"),
            V::Number { value: 1.0 },
            V::Length {
                value: 3.0,
                unit: sm::LengthUnit::Px,
            },
        ];
        for tag in ["svg", "path", "marker", "use", "text", "stop", "feFlood"] {
            for property in &properties {
                for value in &values {
                    assert_eq!(
                        is_svg_style(tag, *property),
                        style(tag, *property, value.clone()).is_some(),
                        "{property:?} on {tag}"
                    );
                }
            }
        }
        assert!(is_svg_style("path", P::FillPaint));
        assert!(!is_svg_style("path", P::BackgroundColor));
    }

    #[test]
    fn filter_color_space_auto_is_drawn_in_srgb_as_chrome_does() {
        // Chrome: feFuncR slope 0.4 on #808080 gives red 51 for `auto` and `srgb`, 83 for
        // `linear-srgb`.
        for (space, text) in [
            ("auto", "sRGB"),
            ("srgb", "sRGB"),
            ("linear-srgb", "linearRGB"),
        ] {
            assert_eq!(
                style("feComponentTransfer", P::FilterColorSpace, keyword(space)),
                Some(SvgStyle::Attribute(
                    "color-interpolation-filters",
                    text.into()
                ))
            );
        }
    }

    #[test]
    fn typed_values_become_svg_attribute_text() {
        for (tag, property, value, name, text) in [
            (
                "path",
                P::EdgeRendering,
                keyword("crisp"),
                "shape-rendering",
                "crispEdges",
            ),
            (
                "path",
                P::StrokeLineCap,
                keyword("round"),
                "stroke-linecap",
                "round",
            ),
            (
                "tspan",
                P::FontWeight,
                V::Number { value: 700.0 },
                "font-weight",
                "700",
            ),
            (
                "text",
                P::LetterSpacing,
                keyword("normal"),
                "letter-spacing",
                "0",
            ),
            (
                "text",
                P::DominantBaseline,
                keyword("text-top"),
                "dominant-baseline",
                "text-before-edge",
            ),
            (
                "path",
                P::StrokeDashArray,
                V::DashPattern {
                    dashes: vec![sm::LengthSum::px(4.0), sm::LengthSum::px(1.5)],
                },
                "stroke-dasharray",
                "4 1.5",
            ),
            (
                "circle",
                P::ShapeRadius,
                V::Length {
                    value: 25.0,
                    unit: sm::LengthUnit::Percent,
                },
                "r",
                "25%",
            ),
        ] {
            assert_eq!(
                style(tag, property, value),
                Some(SvgStyle::Attribute(name, text.into()))
            );
        }
    }

    #[test]
    fn values_without_an_equivalent_are_reported_and_inapplicable_ones_are_inert() {
        assert_eq!(
            style("path", P::StrokeScaling, keyword("fixed")),
            Some(SvgStyle::Attribute(
                "vector-effect",
                "non-scaling-stroke".into()
            ))
        );
        assert_eq!(
            style("path", P::StrokeScaling, keyword("scaled")),
            Some(SvgStyle::Inert)
        );
        // SVG 2 §8: `r` applies to circles and `x` does not move text.
        let ten = V::Length {
            value: 10.0,
            unit: sm::LengthUnit::Px,
        };
        assert_eq!(
            style("rect", P::ShapeRadius, ten.clone()),
            Some(SvgStyle::Inert)
        );
        assert_eq!(style("text", P::ShapeX, ten), Some(SvgStyle::Inert));
        // A typed display other than `none` must replace an authored display="none".
        assert_eq!(
            style("path", P::Display, keyword("block")),
            Some(SvgStyle::Attribute("display", "inline".into()))
        );
        assert_eq!(
            style("marker", P::Display, keyword("none")),
            Some(SvgStyle::Inert)
        );
    }

    #[test]
    fn text_direction_reaches_text_only() {
        // Chrome anchors `text-anchor: end` of `direction: rtl` text at its left edge.
        assert_eq!(
            style("text", P::WritingDirection, keyword("rtl")),
            Some(SvgStyle::Attribute("direction", "rtl".into()))
        );
        assert_eq!(
            style("rect", P::WritingDirection, keyword("rtl")),
            Some(SvgStyle::Inert)
        );
        // The outermost drawing takes the page's direction and passes it on.
        assert_eq!(
            style("svg", P::WritingDirection, keyword("rtl")),
            Some(SvgStyle::Attribute("direction", "rtl".into()))
        );
    }

    #[test]
    fn native_vector_concepts_become_attributes_the_serializer_draws() {
        let number = |value: f64| V::Number { value };
        assert_eq!(
            style("rect", P::StrokeAlignment, number(-1.0)),
            Some(SvgStyle::Attribute("stroke-alignment", "inner".into()))
        );
        assert_eq!(
            style("rect", P::StrokeAlignment, number(0.0)),
            Some(SvgStyle::Inert)
        );
        assert!(matches!(
            style("rect", P::StrokeAlignment, number(0.5)),
            Some(SvgStyle::Unsupported(_))
        ));
        let path = V::ClipShape {
            clips: vec![sm::ClipShapeClip {
                shape: sm::ClipShape::Path(sm::ClipShapePath {
                    path: sm::ClipShapePathShape {
                        segments: vec![
                            sm::PathSegment::Move { x: 0.0, y: 0.0 },
                            sm::PathSegment::Line { x: 4.0, y: 2.5 },
                            sm::PathSegment::Close,
                        ],
                        fill_rule: None,
                    },
                }),
                reference_box: None,
            }],
        };
        assert_eq!(
            style("path", P::PathData, path.clone()),
            Some(SvgStyle::Attribute("d", "M0 0 L4 2.5 Z".into()))
        );
        assert_eq!(style("rect", P::PathData, path), Some(SvgStyle::Inert));
        assert_eq!(
            style(
                "path",
                P::StrokeWaveAmplitude,
                V::Length {
                    value: 3.0,
                    unit: sm::LengthUnit::Px
                }
            ),
            Some(SvgStyle::Attribute("stroke-wave-amplitude", "3".into()))
        );
    }

    #[test]
    fn gradients_interpolate_in_the_declared_color_space() {
        assert_eq!(
            style(
                "linearGradient",
                P::VectorColorInterpolation,
                keyword("linear-rgb")
            ),
            Some(SvgStyle::Attribute(
                "color-interpolation",
                "linearRGB".into()
            ))
        );
        assert_eq!(
            style("g", P::VectorColorInterpolation, keyword("srgb")),
            Some(SvgStyle::Attribute("color-interpolation", "sRGB".into()))
        );
    }

    #[test]
    fn markers_and_nested_geometry_become_attributes() {
        assert_eq!(
            style("polyline", P::PathMarkerEnd, keyword("#arrow")),
            Some(SvgStyle::Attribute("marker-end", "url(#arrow)".into()))
        );
        assert_eq!(
            style("rect", P::PathMarkerStart, keyword("#arrow")),
            Some(SvgStyle::Inert)
        );
        let px = V::Length {
            value: 30.0,
            unit: sm::LengthUnit::Px,
        };
        // Chrome sizes and places a nested svg only by its attributes.
        assert_eq!(style("svg", P::Width, px.clone()), Some(SvgStyle::Inert));
        assert_eq!(style("svg", P::ShapeX, px.clone()), Some(SvgStyle::Inert));
        assert_eq!(
            style("svg", P::Height, keyword("auto")),
            Some(SvgStyle::Inert)
        );
        assert_eq!(
            style("use", P::ShapeX, px.clone()),
            Some(SvgStyle::Attribute("x", "30".into()))
        );
        assert_eq!(style("path", P::Width, px), Some(SvgStyle::Inert));
        assert_eq!(
            style("rect", P::Height, keyword("auto")),
            Some(SvgStyle::Attribute("height", "0".into()))
        );
        assert!(matches!(
            style("image", P::Width, keyword("auto")),
            Some(SvgStyle::Unsupported(_))
        ));
    }

    #[test]
    fn transforms_compose_with_their_origin_in_user_space() {
        let px = |value| sm::Length {
            value,
            unit: sm::LengthUnit::Px,
        };
        let percent = |value| V::Length {
            value,
            unit: sm::LengthUnit::Percent,
        };
        let rotate = V::Transforms {
            operations: vec![sm::TransformOperation::Rotate(sm::RotateOperation {
                rotate: sm::RotateDegrees { degrees: 90.0 },
            })],
        };
        let shift = V::Transforms {
            operations: vec![sm::TransformOperation::Translate(sm::TranslateOperation {
                translate: sm::TranslateAxes {
                    x: px(4.0),
                    y: sm::Length {
                        value: 50.0,
                        unit: sm::LengthUnit::Percent,
                    },
                    z: None,
                },
            })],
        };
        let transform = |tag: &str, input: SvgTransformInput<'_>| {
            svg_transform(tag, input, |length| {
                (length.unit == sm::LengthUnit::Px).then_some(length.value)
            })
        };
        let center = (percent(50.0), percent(50.0));
        let around_center = SvgTransformInput {
            transform: Some(&rotate),
            origin_x: Some(&center.0),
            origin_y: Some(&center.1),
            reference_box: None,
            viewport: Some((24.0, 16.0)),
            object_box: None,
        };
        assert_eq!(
            transform("g", around_center),
            Some(SvgStyle::Attribute(
                "transform",
                "matrix(0 1 -1 0 20 -4)".into()
            ))
        );
        // A fill box needs the bounding box unless the transform is a translation.
        let fill_box = keyword("fillBox");
        assert!(matches!(
            transform(
                "path",
                SvgTransformInput {
                    reference_box: Some(&fill_box),
                    ..around_center
                }
            ),
            Some(SvgStyle::Unsupported(_))
        ));
        // With the measured box, the origin is placed in it: a quarter turn around the
        // center of the box 10,20 40×20 moves the origin to 30,30.
        assert_eq!(
            transform(
                "path",
                SvgTransformInput {
                    reference_box: Some(&fill_box),
                    object_box: Some([10.0, 20.0, 40.0, 20.0]),
                    ..around_center
                }
            ),
            Some(SvgStyle::Attribute(
                "transform",
                "matrix(0 1 -1 0 60 0)".into()
            ))
        );
        assert_eq!(svg_object_box(Some(&fill_box)), Some(SvgObjectBox::Fill));
        assert_eq!(
            svg_object_box(Some(&keyword("borderBox"))),
            Some(SvgObjectBox::Stroke)
        );
        assert_eq!(svg_object_box(Some(&keyword("viewBox"))), None);
        assert_eq!(
            transform(
                "linearGradient",
                SvgTransformInput {
                    transform: Some(&shift),
                    viewport: Some((24.0, 16.0)),
                    ..SvgTransformInput::default()
                }
            ),
            Some(SvgStyle::Attribute(
                "gradientTransform",
                "matrix(1 0 0 1 4 8)".into()
            ))
        );
        assert_eq!(transform("g", SvgTransformInput::default()), None);
    }

    /// Chrome draws `translate(100 20) rotate(45)` on a 40×20 rect with the bounding box
    /// 86,20 to 128,63, and `translate(50px, 20px) scale(2)` from x = 50: the functions
    /// apply in written order, while the model keeps them in paint-time order.
    #[test]
    fn transform_lists_keep_their_written_order() {
        let px = |value| sm::Length {
            value,
            unit: sm::LengthUnit::Px,
        };
        let translate = |x, y| {
            sm::TransformOperation::Translate(sm::TranslateOperation {
                translate: sm::TranslateAxes {
                    x: px(x),
                    y: px(y),
                    z: None,
                },
            })
        };
        let compose = |operations: Vec<sm::TransformOperation>| {
            let value = V::Transforms { operations };
            svg_transform(
                "rect",
                SvgTransformInput {
                    transform: Some(&value),
                    ..SvgTransformInput::default()
                },
                |length| Some(length.value),
            )
        };
        // Paint-time order is the reverse of `translate(100 20) rotate(45)`.
        let turned = compose(vec![
            sm::TransformOperation::Rotate(sm::RotateOperation {
                rotate: sm::RotateDegrees { degrees: 45.0 },
            }),
            translate(100.0, 20.0),
        ]);
        let half = (std::f64::consts::FRAC_1_SQRT_2 * 1e6).round() / 1e6;
        assert_eq!(
            turned,
            Some(SvgStyle::Attribute(
                "transform",
                format!("matrix({half} {half} -{half} {half} 100 20)")
            ))
        );
        // The rect's corners (0,0), (40,0), (0,20), (40,20) span 86..128 by 20..63.
        let map = |x: f64, y: f64| (half * x - half * y + 100.0, half * x + half * y + 20.0);
        let corners = [
            map(0.0, 0.0),
            map(40.0, 0.0),
            map(0.0, 20.0),
            map(40.0, 20.0),
        ];
        let left = corners.iter().map(|c| c.0).fold(f64::INFINITY, f64::min);
        let bottom = corners
            .iter()
            .map(|c| c.1)
            .fold(f64::NEG_INFINITY, f64::max);
        assert_eq!((left.floor(), bottom.ceil()), (85.0, 63.0));
        let scaled = compose(vec![
            sm::TransformOperation::Scale(sm::ScaleOperation {
                scale: sm::ScaleAxes {
                    x: 2.0,
                    y: 2.0,
                    z: None,
                },
            }),
            translate(50.0, 20.0),
        ]);
        assert_eq!(
            scaled,
            Some(SvgStyle::Attribute(
                "transform",
                "matrix(2 0 0 2 50 20)".into()
            ))
        );
        let skew = compose(vec![sm::TransformOperation::Skew(sm::SkewOperation {
            skew: sm::SkewDegrees { x: 0.0, y: 0.0 },
        })]);
        assert_eq!(
            skew,
            Some(SvgStyle::Attribute(
                "transform",
                "matrix(1 0 0 1 0 0)".into()
            ))
        );
    }

    #[test]
    fn jsx_names_convert_only_when_svg_hyphenates_them() {
        for (jsx, svg) in [
            ("strokeLinecap", "stroke-linecap"),
            ("dominantBaseline", "dominant-baseline"),
            ("stopColor", "stop-color"),
            ("viewBox", "viewBox"),
            ("clipPathUnits", "clipPathUnits"),
            ("markerWidth", "markerWidth"),
            ("xlink:href", "xlink:href"),
            ("fill", "fill"),
        ] {
            assert_eq!(svg_attribute_name(jsx), svg);
        }
    }
}
