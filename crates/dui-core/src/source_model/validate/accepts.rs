//! Which style values each property accepts.

use crate::source_model::property::StyleProperty;
use crate::source_model::value::StyleValue;

/// Which values a property takes. Unresolved values are accepted everywhere.
pub(crate) fn accepts(property: StyleProperty, value: &StyleValue) -> bool {
    use StyleProperty as P;
    // CSS Sizing 3 §4.1: `max-content` and `min-content` are the intrinsic
    // size constraints; like `fit` (fit-content) they size the box from its
    // content rather than the containing block.
    const SIZE: &[&str] = &["auto", "fill", "fit", "max-content", "min-content"];
    // CSS Box Sizing: `none` is the initial value of the maximum sizes and means no limit.
    const MAX_SIZE: &[&str] = &["auto", "fill", "fit", "max-content", "min-content", "none"];
    if let Some(style) = property.simple() {
        return style.accepts(value);
    }
    match property {
        P::GridTemplateColumns | P::GridTemplateRows | P::GridAutoColumns | P::GridAutoRows => {
            return matches!(
                value,
                StyleValue::Tracks { .. } | StyleValue::Unresolved { .. }
            );
        }
        P::GridTemplateAreas => {
            return match value {
                StyleValue::GridAreas { rows } => {
                    crate::source_model::grid_template_area_rects(rows).is_ok()
                }
                StyleValue::Keyword { value } => matches!(value.as_str(), "none" | "inherit"),
                StyleValue::Unresolved { .. } => true,
                StyleValue::Length { .. }
                | StyleValue::Clamp { .. }
                | StyleValue::LengthExpression { .. }
                | StyleValue::TextShadows { .. }
                | StyleValue::BorderSpacing { .. }
                | StyleValue::Color { .. }
                | StyleValue::Number { .. }
                | StyleValue::Tracks { .. }
                | StyleValue::GridLine { .. }
                | StyleValue::Transforms { .. }
                | StyleValue::FillLayers { .. }
                | StyleValue::Filters { .. }
                | StyleValue::Image { .. }
                | StyleValue::ClipShape { .. }
                | StyleValue::ScrollbarColor { .. }
                | StyleValue::FontFeatures { .. }
                | StyleValue::FontVariationAxes { .. }
                | StyleValue::DashPattern { .. }
                | StyleValue::NineSlice { .. }
                | StyleValue::ImageSlice { .. }
                | StyleValue::Reflection { .. }
                | StyleValue::Position { .. }
                | StyleValue::Token { .. } => false,
            };
        }
        P::Transform => {
            return matches!(
                value,
                StyleValue::Transforms { .. } | StyleValue::Unresolved { .. }
            );
        }
        P::FillLayers => {
            return match value {
                StyleValue::FillLayers { layers } => layers.iter().all(|layer| {
                    layer.mode.is_none()
                        && layer.composite.is_none()
                        && layer.clip != Some(crate::source_model::FillBox::NoClip)
                        && layer.origin != Some(crate::source_model::FillBox::NoClip)
                }),
                StyleValue::Unresolved { .. } => true,
                _ => false,
            };
        }
        // CSS Borders 4 §border-shape: one or two basic shapes, each with an optional box.
        P::BoxShape => {
            return match value {
                StyleValue::ClipShape { clips } => {
                    (1..=2).contains(&clips.len())
                        && clips.iter().all(|clip| match clip.shape {
                            crate::source_model::ClipShape::Inset(_)
                            | crate::source_model::ClipShape::Xywh(_)
                            | crate::source_model::ClipShape::Rect(_)
                            | crate::source_model::ClipShape::Circle(_)
                            | crate::source_model::ClipShape::Ellipse(_)
                            | crate::source_model::ClipShape::Polygon(_)
                            | crate::source_model::ClipShape::Path(_) => true,
                            crate::source_model::ClipShape::Box(_)
                            | crate::source_model::ClipShape::Ray(_) => false,
                        })
                }
                StyleValue::Keyword { value } => value == "none" || value == "inherit",
                StyleValue::Unresolved { .. } => true,
                _ => false,
            };
        }
        P::ForegroundLayers => {
            return match value {
                StyleValue::FillLayers { layers } => layers.iter().all(|layer| {
                    layer.mode.is_none()
                        && layer.composite.is_none()
                        && layer.clip != Some(crate::source_model::FillBox::NoClip)
                        && layer.origin != Some(crate::source_model::FillBox::NoClip)
                }),
                StyleValue::Keyword { value } => value == "none" || value == "inherit",
                StyleValue::Unresolved { .. } => true,
                _ => false,
            };
        }
        P::MaskLayers => {
            return match value {
                StyleValue::FillLayers { layers } => layers.iter().all(|layer| {
                    layer.blend_mode.is_none()
                        && layer.origin != Some(crate::source_model::FillBox::NoClip)
                }),
                StyleValue::Unresolved { .. } => true,
                _ => false,
            };
        }
        P::Filter => {
            return matches!(
                value,
                StyleValue::Filters { .. } | StyleValue::Unresolved { .. }
            );
        }
        P::ListStyleImage => {
            return match value {
                StyleValue::Image { .. } | StyleValue::Unresolved { .. } => true,
                StyleValue::Keyword { value } => value == "none" || value == "inherit",
                _ => false,
            };
        }
        P::ClipShape => {
            return match value {
                // A ray is a path, not an area, so it clips nothing.
                StyleValue::ClipShape { clips } => clips
                    .iter()
                    .all(|clip| !matches!(clip.shape, crate::source_model::ClipShape::Ray(_))),
                StyleValue::Unresolved { .. } => true,
                _ => false,
            };
        }
        P::OffsetPath => {
            return match value {
                StyleValue::ClipShape { clips } => clips.len() == 1,
                StyleValue::Keyword { value } => value == "none" || value == "inherit",
                StyleValue::Unresolved { .. } => true,
                _ => false,
            };
        }
        // CSS Shapes 1 §6.1: a float area is an area, so a ray, which is a path, is no
        // float shape; nor are the SVG boxes, which a float does not have.
        P::WrapShape => {
            return match value {
                StyleValue::ClipShape { clips } => {
                    clips.len() == 1
                        && clips.iter().all(|clip| {
                            !matches!(clip.shape, crate::source_model::ClipShape::Ray(_))
                                && wrap_shape_box(clip.reference_box)
                                && match &clip.shape {
                                    crate::source_model::ClipShape::Box(shaped) => {
                                        wrap_shape_box(Some(shaped.shaped_box))
                                    }
                                    crate::source_model::ClipShape::Inset(_)
                                    | crate::source_model::ClipShape::Xywh(_)
                                    | crate::source_model::ClipShape::Rect(_)
                                    | crate::source_model::ClipShape::Circle(_)
                                    | crate::source_model::ClipShape::Ellipse(_)
                                    | crate::source_model::ClipShape::Polygon(_)
                                    | crate::source_model::ClipShape::Path(_)
                                    | crate::source_model::ClipShape::Ray(_) => true,
                                }
                        })
                }
                StyleValue::Keyword { value } => value == "none" || value == "inherit",
                StyleValue::Unresolved { .. } => true,
                _ => false,
            };
        }
        // CSS Images 5 §object-view-box: a <basic-shape-rect> with no box.
        P::ImageCrop => {
            return match value {
                StyleValue::ClipShape { clips } => {
                    clips.len() == 1
                        && clips.iter().all(|clip| {
                            clip.reference_box.is_none()
                                && match clip.shape {
                                    crate::source_model::ClipShape::Inset(_)
                                    | crate::source_model::ClipShape::Xywh(_)
                                    | crate::source_model::ClipShape::Rect(_) => true,
                                    crate::source_model::ClipShape::Box(_)
                                    | crate::source_model::ClipShape::Circle(_)
                                    | crate::source_model::ClipShape::Ellipse(_)
                                    | crate::source_model::ClipShape::Polygon(_)
                                    | crate::source_model::ClipShape::Path(_)
                                    | crate::source_model::ClipShape::Ray(_) => false,
                                }
                        })
                }
                StyleValue::Keyword { value } => value == "none" || value == "inherit",
                StyleValue::Unresolved { .. } => true,
                _ => false,
            };
        }
        P::ImageSlice => {
            return matches!(
                value,
                StyleValue::ImageSlice { .. } | StyleValue::Unresolved { .. }
            ) || matches!(value, StyleValue::Keyword { value } if value == "none" || value == "inherit");
        }
        P::ScrollbarColor => {
            return match value {
                StyleValue::ScrollbarColor { .. } | StyleValue::Unresolved { .. } => true,
                StyleValue::Keyword { value } => value == "auto" || value == "inherit",
                _ => false,
            };
        }
        P::FontFeatures => {
            return match value {
                StyleValue::FontFeatures { .. } | StyleValue::Unresolved { .. } => true,
                // Both union properties are inherited (CSS Fonts 4 marks every input
                // inherited), so the renderer resolves an `inherit` request against
                // the parent chain like any other inherited property.
                StyleValue::Keyword { value } => value == "inherit",
                _ => false,
            };
        }
        P::FontVariationAxes => {
            return match value {
                StyleValue::FontVariationAxes { .. } | StyleValue::Unresolved { .. } => true,
                StyleValue::Keyword { value } => value == "inherit",
                _ => false,
            };
        }
        P::BorderImage | P::MaskBorder => {
            return match value {
                StyleValue::NineSlice { .. } | StyleValue::Unresolved { .. } => true,
                StyleValue::Keyword { value } => value == "none" || value == "inherit",
                _ => false,
            };
        }
        P::Reflection => {
            return match value {
                StyleValue::Reflection { .. } | StyleValue::Unresolved { .. } => true,
                StyleValue::Keyword { value } => value == "none" || value == "inherit",
                _ => false,
            };
        }
        P::StrokeDashArray => {
            return match value {
                StyleValue::DashPattern { .. } | StyleValue::Unresolved { .. } => true,
                StyleValue::Keyword { value } => value == "none" || value == "inherit",
                _ => false,
            };
        }
        P::TextShadow => {
            return match value {
                StyleValue::TextShadows { .. } | StyleValue::Unresolved { .. } => true,
                StyleValue::Keyword { value } => value == "inherit",
                _ => false,
            };
        }
        P::BorderSpacing => {
            return match value {
                StyleValue::BorderSpacing { .. } | StyleValue::Unresolved { .. } => true,
                StyleValue::Keyword { value } => value == "inherit",
                _ => false,
            };
        }
        P::ReplacedContentPosition => {
            return match value {
                StyleValue::Position { .. } | StyleValue::Unresolved { .. } => true,
                StyleValue::Keyword { value } => value == "inherit",
                _ => false,
            };
        }
        P::BackgroundClip => {
            return match value {
                StyleValue::Keyword { value } => matches!(
                    value.as_str(),
                    "border-box" | "padding-box" | "content-box" | "text" | "inherit"
                ),
                StyleValue::Unresolved { .. } => true,
                _ => false,
            };
        }
        P::TextDecorationLine => {
            return match value {
                StyleValue::Keyword { value } => {
                    value == "inherit"
                        || value == "none"
                        || canonical_ordered_keywords(
                            value,
                            &["underline", "overline", "line-through"],
                        )
                }
                StyleValue::Unresolved { .. } => true,
                _ => false,
            };
        }
        P::TextUnderlinePosition => {
            return match value {
                StyleValue::Keyword { value } => {
                    value == "inherit" || underline_position_keywords(value)
                }
                StyleValue::Unresolved { .. } => true,
                _ => false,
            };
        }
        P::GridColumnStart | P::GridRowStart => {
            return match value {
                StyleValue::Number { value } => {
                    value.is_finite() && value.fract() == 0.0 && *value >= 1.0
                }
                StyleValue::Keyword { value } => {
                    value == "auto" || value == "inherit" || grid_span_keyword(value)
                }
                StyleValue::GridLine { name, index, span } => {
                    crate::source_model::is_valid_grid_line_name(name)
                        && match (*span, *index) {
                            (true, Some(n)) => n >= 1,
                            (false, Some(n)) => n != 0,
                            (_, None) => true,
                        }
                }
                StyleValue::Unresolved { .. } => true,
                StyleValue::Length { .. }
                | StyleValue::Clamp { .. }
                | StyleValue::LengthExpression { .. }
                | StyleValue::TextShadows { .. }
                | StyleValue::BorderSpacing { .. }
                | StyleValue::Color { .. }
                | StyleValue::Tracks { .. }
                | StyleValue::GridAreas { .. }
                | StyleValue::Transforms { .. }
                | StyleValue::FillLayers { .. }
                | StyleValue::Filters { .. }
                | StyleValue::Image { .. }
                | StyleValue::ClipShape { .. }
                | StyleValue::ScrollbarColor { .. }
                | StyleValue::FontFeatures { .. }
                | StyleValue::FontVariationAxes { .. }
                | StyleValue::DashPattern { .. }
                | StyleValue::NineSlice { .. }
                | StyleValue::ImageSlice { .. }
                | StyleValue::Reflection { .. }
                | StyleValue::Position { .. }
                | StyleValue::Token { .. } => false,
            };
        }
        P::GridColumnEnd | P::GridRowEnd => {
            return match value {
                StyleValue::Number { value } => {
                    value.is_finite() && value.fract() == 0.0 && *value != 0.0
                }
                StyleValue::Keyword { value } => {
                    value == "auto" || value == "inherit" || grid_span_keyword(value)
                }
                StyleValue::GridLine { name, index, span } => {
                    crate::source_model::is_valid_grid_line_name(name)
                        && match (*span, *index) {
                            (true, Some(n)) => n >= 1,
                            (false, Some(n)) => n != 0,
                            (_, None) => true,
                        }
                }
                StyleValue::Unresolved { .. } => true,
                StyleValue::Length { .. }
                | StyleValue::Clamp { .. }
                | StyleValue::LengthExpression { .. }
                | StyleValue::TextShadows { .. }
                | StyleValue::BorderSpacing { .. }
                | StyleValue::Color { .. }
                | StyleValue::Tracks { .. }
                | StyleValue::GridAreas { .. }
                | StyleValue::Transforms { .. }
                | StyleValue::FillLayers { .. }
                | StyleValue::Filters { .. }
                | StyleValue::Image { .. }
                | StyleValue::ClipShape { .. }
                | StyleValue::ScrollbarColor { .. }
                | StyleValue::FontFeatures { .. }
                | StyleValue::FontVariationAxes { .. }
                | StyleValue::DashPattern { .. }
                | StyleValue::NineSlice { .. }
                | StyleValue::ImageSlice { .. }
                | StyleValue::Reflection { .. }
                | StyleValue::Position { .. }
                | StyleValue::Token { .. } => false,
            };
        }
        P::GridColumnSpan | P::GridRowSpan => {
            return match value {
                StyleValue::Number { value } => {
                    value.is_finite() && value.fract() == 0.0 && *value >= 1.0
                }
                StyleValue::Keyword { value } => value == "inherit",
                StyleValue::Unresolved { .. } => true,
                StyleValue::Length { .. }
                | StyleValue::Clamp { .. }
                | StyleValue::LengthExpression { .. }
                | StyleValue::TextShadows { .. }
                | StyleValue::BorderSpacing { .. }
                | StyleValue::Color { .. }
                | StyleValue::Tracks { .. }
                | StyleValue::GridAreas { .. }
                | StyleValue::GridLine { .. }
                | StyleValue::Transforms { .. }
                | StyleValue::FillLayers { .. }
                | StyleValue::Filters { .. }
                | StyleValue::Image { .. }
                | StyleValue::ClipShape { .. }
                | StyleValue::ScrollbarColor { .. }
                | StyleValue::FontFeatures { .. }
                | StyleValue::FontVariationAxes { .. }
                | StyleValue::DashPattern { .. }
                | StyleValue::NineSlice { .. }
                | StyleValue::ImageSlice { .. }
                | StyleValue::Reflection { .. }
                | StyleValue::Position { .. }
                | StyleValue::Token { .. } => false,
            };
        }
        _ => {}
    }
    let (length, number, color, keywords): (bool, bool, bool, Option<&[&str]>) = match property {
        P::Display => (
            false,
            false,
            false,
            Some(&[
                "grid",
                "flex",
                "inline-flex",
                "block",
                "inline",
                "inline-block",
                "inline-grid",
                "flow-root",
                "contents",
                "table",
                "inline-table",
                "table-cell",
                "table-row",
                "table-row-group",
                "table-header-group",
                "table-footer-group",
                "table-column",
                "table-column-group",
                "table-caption",
                "list-item",
                "none",
            ]),
        ),
        P::OverflowX | P::OverflowY => (
            false,
            false,
            false,
            Some(&["auto", "scroll", "hidden", "clip", "visible"]),
        ),
        P::Appearance => (
            false,
            false,
            false,
            Some(&["none", "auto", "textfield", "menulist", "button"]),
        ),
        P::Visibility => (
            false,
            false,
            false,
            Some(&["visible", "hidden", "collapse"]),
        ),
        P::TabSize => (true, true, false, Some(&[])),
        P::TextIndent => (true, false, false, Some(&[])),
        P::LineBreakStrategy => (false, false, false, Some(&["greedy", "balance", "pretty"])),
        P::ScrollbarWidth => (false, false, false, Some(&["auto", "thin", "none"])),
        P::ScrollbarGutter => (
            false,
            false,
            false,
            Some(&["auto", "stable", "stable both-edges"]),
        ),
        P::FieldSizing => (false, false, false, Some(&["fixed", "content"])),
        P::Zoom => (false, true, false, Some(&[])),
        P::ReplacedContentFit => (
            false,
            false,
            false,
            Some(&["fill", "contain", "cover", "none", "scale-down"]),
        ),
        // CSS Lists 3: counter-style names are open-ended custom idents, so the keyword
        // set cannot be closed; `none` is the layout-relevant absence of a marker.
        P::ListStyleType => (false, false, false, None),
        P::ListStylePosition => (false, false, false, Some(&["inside", "outside"])),
        P::ListStyleImage => unreachable!("image values return before the scalar table"),
        P::GridColumnMinimum => (true, false, false, Some(&["single"])),
        P::ColumnCount => (false, true, false, Some(&["auto"])),
        P::ColumnWidth => (true, false, false, Some(&["auto"])),
        P::ColumnFill => (
            false,
            false,
            false,
            Some(&["auto", "balance", "balance-all"]),
        ),
        P::ColumnSpan => (false, false, false, Some(&["none", "all"])),
        P::BreakInside => (
            false,
            false,
            false,
            Some(&[
                "auto",
                "avoid",
                "avoid-page",
                "avoid-column",
                "avoid-region",
            ]),
        ),
        P::Position => (
            false,
            false,
            false,
            Some(&["static", "relative", "absolute", "fixed", "sticky"]),
        ),
        P::Top | P::Right | P::Bottom | P::Left => (true, false, false, Some(&["auto"])),
        P::ZIndex => (false, true, false, Some(&["auto"])),
        P::DotColor | P::ShadowColor => (false, false, true, Some(&[])),
        P::BoxShadow => (false, false, false, None),
        P::DotRadius
        | P::TileWidth
        | P::TileHeight
        | P::ShadowX
        | P::ShadowY
        | P::ShadowBlur
        | P::ShadowSpread
        | P::BorderTopLeftRadius
        | P::BorderTopRightRadius
        | P::BorderBottomRightRadius
        | P::BorderBottomLeftRadius => (true, false, false, Some(&[])),
        P::Direction => (
            false,
            false,
            false,
            Some(&["row", "column", "row-reverse", "column-reverse", "overlay"]),
        ),
        P::AlignItems => (
            false,
            false,
            false,
            Some(&["start", "center", "end", "stretch", "baseline"]),
        ),
        P::JustifyContent => (
            false,
            false,
            false,
            Some(&[
                "start",
                "center",
                "end",
                "stretch",
                "spaceBetween",
                "spaceAround",
                "spaceEvenly",
            ]),
        ),
        P::JustifyItems => (
            false,
            false,
            false,
            Some(&["start", "center", "end", "stretch", "baseline"]),
        ),
        P::JustifySelf | P::AlignSelf => (
            false,
            false,
            false,
            Some(&[
                "auto",
                "start",
                "center",
                "end",
                "stretch",
                "baseline",
                "anchorCenter",
            ]),
        ),
        P::AlignContent => (
            false,
            false,
            false,
            Some(&[
                "start",
                "center",
                "end",
                "stretch",
                "baseline",
                "spaceBetween",
                "spaceAround",
                "spaceEvenly",
            ]),
        ),
        P::Wrap => (
            false,
            false,
            false,
            Some(&[
                "wrap",
                "nowrap",
                "wrap-reverse",
                "balance",
                "balance-reverse",
            ]),
        ),
        P::Shrink | P::Order | P::Grow | P::Opacity | P::FontWeight => {
            (false, true, false, Some(&[]))
        }
        P::FlexBasis => (
            true,
            false,
            false,
            Some(&[
                "auto",
                "min-content",
                "max-content",
                "content",
                "fit-content",
            ]),
        ),
        P::RowGap
        | P::ColumnGap
        | P::Gap
        | P::PaddingTop
        | P::PaddingBottom
        | P::PaddingStart
        | P::PaddingEnd
        | P::BorderRadius
        | P::BorderWidth
        | P::TransformOriginX
        | P::TransformOriginY
        | P::LineSpacing => (true, false, false, Some(&[])),
        P::LetterSpacing | P::WordSpacing => (true, false, false, Some(&["normal"])),
        P::MarginTop | P::MarginBottom | P::MarginStart | P::MarginEnd => {
            (true, false, false, Some(&["auto"]))
        }
        P::Width | P::Height | P::MinWidth | P::MinHeight => (true, false, false, Some(SIZE)),
        P::MaxWidth | P::MaxHeight => (true, false, false, Some(MAX_SIZE)),
        P::AspectRatio => (false, true, false, Some(&["auto"])),
        P::Color | P::Background | P::BorderColor => (false, false, true, Some(&[])),
        P::FontFamily => (false, false, false, None),
        P::FontSize => (
            true,
            false,
            false,
            Some(&[
                "xx-small",
                "x-small",
                "small",
                "medium",
                "large",
                "x-large",
                "xx-large",
                "xxx-large",
                "smaller",
                "larger",
            ]),
        ),
        P::FontStyle => (false, false, false, Some(&["normal", "italic"])),
        P::LineHeight => (true, true, false, Some(&["normal"])),
        P::TextDecorationLine => {
            unreachable!("text decoration lines return before the scalar table")
        }
        P::TextDecorationColor => (false, false, true, Some(&[])),
        P::TextDecorationStyle => (
            false,
            false,
            false,
            Some(&["solid", "double", "dotted", "dashed", "wavy"]),
        ),
        P::TextDecorationThickness => (true, false, false, Some(&[])),
        P::TextUnderlineOffset => (true, false, false, Some(&["auto"])),
        P::TextUnderlinePosition => {
            unreachable!("underline positions return before the scalar table")
        }
        P::TextDecorationSkipInk => (false, false, false, Some(&["auto", "none", "all"])),
        P::BorderCollapse => (false, false, false, Some(&["collapse", "separate"])),
        P::CaptionSide => (false, false, false, Some(&["top", "bottom"])),
        P::TableLayout => (false, false, false, Some(&["auto", "fixed"])),
        P::WordBreak => (
            false,
            false,
            false,
            Some(&["normal", "break-all", "keep-all", "break-word"]),
        ),
        P::OverflowWrap => (
            false,
            false,
            false,
            Some(&["normal", "break-word", "anywhere"]),
        ),
        P::VerticalAlign => (
            true,
            false,
            false,
            Some(&[
                "baseline",
                "top",
                "middle",
                "bottom",
                "text-top",
                "text-bottom",
                "sub",
                "super",
                "baseline-middle",
            ]),
        ),
        P::TextTransform => (
            false,
            false,
            false,
            Some(&["none", "uppercase", "lowercase", "capitalize"]),
        ),
        P::WhiteSpace => (
            false,
            false,
            false,
            Some(&[
                "normal",
                "pre",
                "nowrap",
                "pre-wrap",
                "pre-line",
                "break-spaces",
            ]),
        ),
        P::BorderStyle
        | P::BorderTopStyle
        | P::BorderRightStyle
        | P::BorderBottomStyle
        | P::BorderLeftStyle => (
            false,
            false,
            false,
            Some(&[
                "none", "hidden", "dotted", "dashed", "solid", "double", "groove", "ridge",
                "inset", "outset",
            ]),
        ),
        P::BorderTopWidth
        | P::BorderRightWidth
        | P::BorderBottomWidth
        | P::BorderLeftWidth
        | P::BackdropBlur => (true, false, false, Some(&[])),
        P::BorderTopColor | P::BorderRightColor | P::BorderBottomColor | P::BorderLeftColor => {
            (false, false, true, Some(&[]))
        }
        P::OutlineColor => (false, false, true, Some(&[])),
        P::OutlineStyle => (
            false,
            false,
            false,
            Some(&[
                "auto", "none", "dotted", "dashed", "solid", "double", "groove", "ridge", "inset",
                "outset",
            ]),
        ),
        P::OutlineWidth => (true, false, false, Some(&[])),
        P::OutlineOffset => (true, false, false, Some(&[])),
        P::TextAlign => (
            false,
            false,
            false,
            Some(&[
                "start",
                "center",
                "end",
                "justify",
                "left",
                "right",
                "-webkit-left",
                "-webkit-center",
                "-webkit-right",
            ]),
        ),
        P::Float => (
            false,
            false,
            false,
            Some(&["left", "right", "none", "inline-start", "inline-end"]),
        ),
        P::Clear => (
            false,
            false,
            false,
            Some(&[
                "left",
                "right",
                "both",
                "none",
                "inline-start",
                "inline-end",
            ]),
        ),
        P::WritingDirection => (false, false, false, Some(&["ltr", "rtl"])),
        P::ColorScheme => (false, false, false, Some(&["normal", "light", "dark"])),
        P::BoxSizing => (false, false, false, Some(&["content-box", "border-box"])),
        P::Isolation => (false, false, false, Some(&["auto", "isolate"])),
        P::FontOpticalSize => (true, false, false, Some(&["auto"])),
        P::GridAutoFlow => (false, false, false, Some(&["row", "column"])),
        P::ContainerType => (
            false,
            false,
            false,
            Some(&["normal", "size", "inline-size"]),
        ),
        // CSS Overflow 4 §max-lines: only positive integers; `none` is the absence of a limit.
        P::MaxLines => (false, true, false, Some(&["none"])),
        // CSS Overflow 4 §block-ellipsis. A custom string is not modeled yet.
        P::BlockEllipsis => (false, false, false, Some(&["ellipsis", "no-ellipsis"])),
        // SVG 2 §13.2 <paint>: a solid color, the `none` absence of paint, or the
        // `currentcolor` keyword the expansion resolves against the element's own color.
        // Paint servers and context paints never enter the scalar model as keywords.
        P::FillPaint | P::StrokePaint => (false, false, true, Some(&["none", "currentcolor"])),
        P::FillOpacity | P::StrokeOpacity => (false, true, false, Some(&[])),
        // SVG 2 §13.5.3: lengths only; unitless numbers convert to absolute user-unit
        // lengths at computed-value time, so no number form remains in the model.
        P::StrokeWidth | P::StrokeDashOffset => (true, false, false, Some(&[])),
        P::StrokeLineCap => (false, false, false, Some(&["butt", "round", "square"])),
        P::StrokeLineJoin => (false, false, false, Some(&["miter", "round", "bevel"])),
        P::StrokeMiterlimit => (false, true, false, Some(&[])),
        // CSS Overflow 3 §text-overflow. Strings and two-edge lists are valid input
        // but need glyph coverage or an edge-pair representation, so they stay unresolved.
        P::InlineTruncation => (false, false, false, Some(&["clip", "ellipsis"])),
        P::GridAutoRows
        | P::GridAutoColumns
        | P::GridTemplateColumns
        | P::GridTemplateRows
        | P::GridTemplateAreas
        | P::GridColumnStart
        | P::GridColumnEnd
        | P::GridColumnSpan
        | P::GridRowStart
        | P::GridRowEnd
        | P::GridRowSpan
        | P::Transform
        | P::FillLayers
        | P::MaskLayers
        | P::Filter
        | P::OffsetPath
        | P::WrapShape
        | P::ImageCrop
        | P::ImageSlice
        | P::ForegroundLayers
        | P::BoxShape
        | P::ClipShape
        | P::ScrollbarColor
        | P::FontFeatures
        | P::FontVariationAxes
        | P::BorderSpacing
        | P::TextShadow
        | P::ReplacedContentPosition
        | P::BackgroundClip
        | P::StrokeDashArray
        | P::BorderImage
        | P::MaskBorder
        | P::Reflection
        | simple_style_properties!() => {
            unreachable!(
                "grid, transform, fill, clip, font-map, position and background-clip values return before the scalar table"
            )
        }
    };
    match value {
        StyleValue::Length { value, unit } => {
            length
                && (!matches!(property, P::ColumnWidth)
                    || *unit != crate::source_model::LengthUnit::Percent)
                && (!matches!(property, P::TabSize)
                    || (value.is_finite()
                        && *value >= 0.0
                        && *unit != crate::source_model::LengthUnit::Percent))
                && (!matches!(property, P::OutlineWidth)
                    || (value.is_finite()
                        && *value >= 0.0
                        && *unit != crate::source_model::LengthUnit::Percent))
                && (!matches!(property, P::OutlineOffset)
                    || *unit != crate::source_model::LengthUnit::Percent)
                && (!matches!(property, P::StrokeWidth) || (value.is_finite() && *value >= 0.0))
        }
        StyleValue::Clamp {
            min,
            preferred,
            max,
        } => {
            length
                && (!matches!(property, P::ColumnWidth)
                    || (min.unit != crate::source_model::LengthUnit::Percent
                        && preferred.unit != crate::source_model::LengthUnit::Percent
                        && max.unit != crate::source_model::LengthUnit::Percent))
                && (!matches!(property, P::TabSize)
                    || (min.value >= 0.0
                        && preferred.value >= 0.0
                        && max.value >= 0.0
                        && min.unit != crate::source_model::LengthUnit::Percent
                        && preferred.unit != crate::source_model::LengthUnit::Percent
                        && max.unit != crate::source_model::LengthUnit::Percent))
                && (!matches!(property, P::OutlineWidth)
                    || (min.value >= 0.0
                        && preferred.value >= 0.0
                        && max.value >= 0.0
                        && min.unit != crate::source_model::LengthUnit::Percent
                        && preferred.unit != crate::source_model::LengthUnit::Percent
                        && max.unit != crate::source_model::LengthUnit::Percent))
                && (!matches!(property, P::OutlineOffset)
                    || (min.unit != crate::source_model::LengthUnit::Percent
                        && preferred.unit != crate::source_model::LengthUnit::Percent
                        && max.unit != crate::source_model::LengthUnit::Percent))
        }
        StyleValue::LengthExpression { expression } => {
            length
                && (!matches!(property, P::ColumnWidth | P::TabSize)
                    || !expression.contains_percentage())
        }
        StyleValue::BorderSpacing { .. } | StyleValue::TextShadows { .. } => false,
        StyleValue::Number { value } => {
            number
                && (!matches!(property, P::Order | P::ZIndex) || value.fract() == 0.0)
                && (!matches!(property, P::AspectRatio) || (value.is_finite() && *value > 0.0))
                && (!matches!(property, P::TabSize) || (value.is_finite() && *value >= 0.0))
                && (!matches!(property, P::Zoom) || (value.is_finite() && *value >= 0.0))
                && (!matches!(property, P::ColumnCount | P::MaxLines)
                    || (value.is_finite() && *value >= 1.0 && value.fract() == 0.0))
                && (!matches!(property, P::FillOpacity | P::StrokeOpacity)
                    || (value.is_finite() && *value >= 0.0 && *value <= 1.0))
                && (!matches!(property, P::StrokeMiterlimit)
                    || (value.is_finite() && *value >= 0.0))
        }
        StyleValue::Color { .. } => color,
        StyleValue::Keyword { value } => {
            value == "inherit" || keywords.is_none_or(|allowed| allowed.contains(&value.as_str()))
        }
        StyleValue::Unresolved { .. } => true,
        StyleValue::Tracks { .. }
        | StyleValue::GridAreas { .. }
        | StyleValue::GridLine { .. }
        | StyleValue::Transforms { .. }
        | StyleValue::FillLayers { .. }
        | StyleValue::Filters { .. }
        | StyleValue::Image { .. }
        | StyleValue::ClipShape { .. }
        | StyleValue::ScrollbarColor { .. }
        | StyleValue::FontFeatures { .. }
        | StyleValue::FontVariationAxes { .. }
        | StyleValue::DashPattern { .. }
        | StyleValue::NineSlice { .. }
        | StyleValue::ImageSlice { .. }
        | StyleValue::Reflection { .. }
        | StyleValue::Position { .. }
        | StyleValue::Token { .. } => false,
    }
}

pub(super) fn accepts_refinement(property: StyleProperty, value: &StyleValue) -> bool {
    if accepts(property, value) {
        return true;
    }
    property == StyleProperty::TextDecorationThickness
        && matches!(
            value,
            StyleValue::Keyword { value } if value == "auto" || value == "from-font"
        )
}

fn underline_position_keywords(value: &str) -> bool {
    let tokens = value.split_ascii_whitespace().collect::<Vec<_>>();
    match tokens.as_slice() {
        ["auto"] | ["from-font"] | ["under"] | ["left"] | ["right"] => true,
        [base, side] => matches!(*base, "from-font" | "under") && matches!(*side, "left" | "right"),
        _ => false,
    }
}

fn canonical_ordered_keywords(value: &str, order: &[&str]) -> bool {
    let tokens = value.split_ascii_whitespace().collect::<Vec<_>>();
    if tokens.is_empty() || tokens.len() > order.len() {
        return false;
    }
    let mut position = 0usize;
    for token in tokens {
        let Some(found) = order.iter().position(|candidate| *candidate == token) else {
            return false;
        };
        if found < position {
            return false;
        }
        position = found + 1;
    }
    true
}

fn grid_span_keyword(value: &str) -> bool {
    value
        .strip_prefix("span ")
        .and_then(|span| span.parse::<i32>().ok())
        .is_some_and(|span| span >= 1)
}

/// `<shape-box>` of CSS Shapes 1 §6.1: the four CSS boxes. Absent is the margin box.
fn wrap_shape_box(reference: Option<crate::source_model::ClipShapeReferenceBox>) -> bool {
    use crate::source_model::ClipShapeReferenceBox as B;
    match reference {
        None | Some(B::MarginBox | B::BorderBox | B::PaddingBox | B::ContentBox) => true,
        Some(B::FillBox | B::StrokeBox | B::ViewBox) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::accepts;
    use crate::source_model::{StyleProperty, StyleValue};

    #[test]
    fn zoom_accepts_only_nonnegative_finite_numbers_or_inherit() {
        for value in [0.0, 0.5, 1.0, 2.0] {
            assert!(accepts(StyleProperty::Zoom, &StyleValue::Number { value }));
        }
        assert!(!accepts(
            StyleProperty::Zoom,
            &StyleValue::Number { value: -0.5 }
        ));
        assert!(accepts(
            StyleProperty::Zoom,
            &StyleValue::Keyword {
                value: "inherit".to_owned()
            }
        ));
    }

    #[test]
    fn word_spacing_takes_a_length_or_a_part_of_the_font_size() {
        // CSS Text 4 §8.1: a percentage counts from the used font size.
        use crate::source_model::LengthUnit;
        let accepts_unit = |unit| {
            accepts(
                StyleProperty::WordSpacing,
                &StyleValue::Length { value: -1., unit },
            )
        };
        assert!(accepts_unit(LengthUnit::Px));
        assert!(accepts_unit(LengthUnit::Percent));
    }

    #[test]
    fn outline_values_follow_their_css_ui_value_types() {
        use crate::source_model::LengthUnit;
        let length = |value, unit| StyleValue::Length { value, unit };
        let keyword = |value: &str| StyleValue::Keyword {
            value: value.to_owned(),
        };
        assert!(accepts(
            StyleProperty::OutlineColor,
            &StyleValue::Color {
                value: "#112233".into(),
                css: None,
            }
        ));
        for style in [
            "none", "dotted", "dashed", "solid", "double", "groove", "ridge", "inset", "outset",
        ] {
            assert!(accepts(StyleProperty::OutlineStyle, &keyword(style)));
        }
        for width in ["thin", "medium", "thick"] {
            assert!(!accepts(StyleProperty::OutlineWidth, &keyword(width)));
        }
        assert!(accepts(
            StyleProperty::OutlineWidth,
            &length(2.0, LengthUnit::Px)
        ));
        assert!(accepts(
            StyleProperty::OutlineOffset,
            &length(-2.0, LengthUnit::Px)
        ));
        assert!(accepts(StyleProperty::OutlineStyle, &keyword("inherit")));
        assert!(accepts(StyleProperty::OutlineStyle, &keyword("auto")));
        assert!(!accepts(StyleProperty::OutlineColor, &keyword("auto")));
        assert!(!accepts(StyleProperty::OutlineColor, &keyword("invert")));
        assert!(!accepts(
            StyleProperty::OutlineWidth,
            &length(-1.0, LengthUnit::Px)
        ));
        assert!(!accepts(
            StyleProperty::OutlineWidth,
            &length(10.0, LengthUnit::Percent)
        ));
        assert!(!accepts(
            StyleProperty::OutlineOffset,
            &length(10.0, LengthUnit::Percent)
        ));
    }
}
