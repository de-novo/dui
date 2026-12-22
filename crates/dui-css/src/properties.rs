//! Built-CSS property coverage and shorthand expansion facts.

use crate::value::spacing;
use dui_core::source_model::{StyleProperty as P, StyleValue as V};
use std::collections::BTreeMap;

// Each supported property uses the same value parser as a source stylesheet.
const DIRECT: &[(&str, P)] = &[
    ("appearance", P::Appearance),
    ("container-type", P::ContainerType),
    ("-webkit-appearance", P::Appearance),
    ("visibility", P::Visibility),
    ("tab-size", P::TabSize),
    ("text-indent", P::TextIndent),
    ("text-wrap-style", P::LineBreakStrategy),
    ("field-sizing", P::FieldSizing),
    ("scrollbar-width", P::ScrollbarWidth),
    ("scrollbar-color", P::ScrollbarColor),
    ("scrollbar-gutter", P::ScrollbarGutter),
    ("zoom", P::Zoom),
    ("clip-path", P::ClipShape),
    ("clip", P::ClipShape),
    ("shape-outside", P::WrapShape),
    ("object-view-box", P::ImageCrop),
    ("border-shape", P::BoxShape),
    ("fill", P::FillPaint),
    ("fill-opacity", P::FillOpacity),
    ("stroke", P::StrokePaint),
    ("stroke-width", P::StrokeWidth),
    ("stroke-linecap", P::StrokeLineCap),
    ("stroke-linejoin", P::StrokeLineJoin),
    ("stroke-miterlimit", P::StrokeMiterlimit),
    ("stroke-dasharray", P::StrokeDashArray),
    ("stroke-dashoffset", P::StrokeDashOffset),
    ("stroke-opacity", P::StrokeOpacity),
    ("object-fit", P::ReplacedContentFit),
    ("object-position", P::ReplacedContentPosition),
    ("translate", P::Transform),
    ("rotate", P::Transform),
    ("scale", P::Transform),
    ("list-style-type", P::ListStyleType),
    ("list-style-image", P::ListStyleImage),
    ("list-style-position", P::ListStylePosition),
    ("transform", P::Transform),
    ("transform-origin", P::TransformOriginX),
    ("transform-origin", P::TransformOriginY),
    ("transform-origin", P::TransformOriginZ),
    ("order", P::Order),
    ("text-align", P::TextAlign),
    ("border-collapse", P::BorderCollapse),
    ("table-layout", P::TableLayout),
    ("border-spacing", P::BorderSpacing),
    ("caption-side", P::CaptionSide),
    ("vertical-align", P::VerticalAlign),
    ("text-transform", P::TextTransform),
    ("white-space", P::WhiteSpace),
    ("word-break", P::WordBreak),
    ("overflow-wrap", P::OverflowWrap),
    ("word-wrap", P::OverflowWrap),
    ("backdrop-filter", P::BackdropBlur),
    ("-webkit-box-reflect", P::Reflection),
    ("border-style", P::BorderStyle),
    ("border-top-width", P::BorderTopWidth),
    ("border-top-color", P::BorderTopColor),
    ("border-top-style", P::BorderTopStyle),
    ("border-right-width", P::BorderRightWidth),
    ("border-right-color", P::BorderRightColor),
    ("border-right-style", P::BorderRightStyle),
    ("border-bottom-width", P::BorderBottomWidth),
    ("border-bottom-color", P::BorderBottomColor),
    ("border-bottom-style", P::BorderBottomStyle),
    ("border-left-width", P::BorderLeftWidth),
    ("border-left-color", P::BorderLeftColor),
    ("border-left-style", P::BorderLeftStyle),
    ("outline-width", P::OutlineWidth),
    ("outline-style", P::OutlineStyle),
    ("outline-color", P::OutlineColor),
    ("outline-offset", P::OutlineOffset),
    ("position", P::Position),
    ("top", P::Top),
    ("right", P::Right),
    ("bottom", P::Bottom),
    ("left", P::Left),
    ("z-index", P::ZIndex),
    ("isolation", P::Isolation),
    ("background-image", P::FillLayers),
    ("mask-image", P::MaskLayers),
    ("filter", P::Filter),
    ("background-clip", P::BackgroundClip),
    ("background-image", P::DotRadius),
    ("background-image", P::DotColor),
    ("background-size", P::TileWidth),
    ("background-size", P::TileHeight),
    ("box-shadow", P::BoxShadow),
    ("box-shadow", P::ShadowX),
    ("box-shadow", P::ShadowY),
    ("box-shadow", P::ShadowBlur),
    ("box-shadow", P::ShadowSpread),
    ("box-shadow", P::ShadowColor),
    ("box-sizing", P::BoxSizing),
    ("border-top-left-radius", P::BorderTopLeftRadius),
    ("border-top-right-radius", P::BorderTopRightRadius),
    ("border-bottom-right-radius", P::BorderBottomRightRadius),
    ("border-bottom-left-radius", P::BorderBottomLeftRadius),
    ("display", P::Display),
    ("float", P::Float),
    ("clear", P::Clear),
    ("grid-template-columns", P::GridTemplateColumns),
    ("grid-template-columns", P::GridColumnMinimum),
    ("grid-template-rows", P::GridTemplateRows),
    ("grid-template-areas", P::GridTemplateAreas),
    ("grid-auto-flow", P::GridAutoFlow),
    ("grid-auto-columns", P::GridAutoColumns),
    ("grid-auto-rows", P::GridAutoRows),
    ("grid-column-start", P::GridColumnStart),
    ("grid-column-end", P::GridColumnEnd),
    ("grid-row-start", P::GridRowStart),
    ("grid-row-end", P::GridRowEnd),
    ("overflow-x", P::OverflowX),
    ("overflow-y", P::OverflowY),
    ("gap", P::Gap),
    ("row-gap", P::RowGap),
    ("column-gap", P::ColumnGap),
    ("column-count", P::ColumnCount),
    ("column-width", P::ColumnWidth),
    ("column-fill", P::ColumnFill),
    ("column-span", P::ColumnSpan),
    ("break-inside", P::BreakInside),
    ("flex-shrink", P::Shrink),
    ("flex-basis", P::FlexBasis),
    ("color", P::Color),
    ("color-scheme", P::ColorScheme),
    ("background-color", P::Background),
    ("border-color", P::BorderColor),
    ("border-width", P::BorderWidth),
    ("border-radius", P::BorderRadius),
    ("opacity", P::Opacity),
    ("font-family", P::FontFamily),
    ("font-style", P::FontStyle),
    ("text-decoration-line", P::TextDecorationLine),
    ("text-decoration-color", P::TextDecorationColor),
    ("text-decoration-style", P::TextDecorationStyle),
    ("text-decoration-thickness", P::TextDecorationThickness),
    ("text-underline-offset", P::TextUnderlineOffset),
    ("text-underline-position", P::TextUnderlinePosition),
    ("text-decoration-skip-ink", P::TextDecorationSkipInk),
    ("font-size", P::FontSize),
    ("font-weight", P::FontWeight),
    ("line-height", P::LineHeight),
    ("letter-spacing", P::LetterSpacing),
    ("word-spacing", P::WordSpacing),
    ("text-shadow", P::TextShadow),
    ("width", P::Width),
    ("height", P::Height),
    ("min-width", P::MinWidth),
    ("max-width", P::MaxWidth),
    ("min-height", P::MinHeight),
    ("max-height", P::MaxHeight),
    ("aspect-ratio", P::AspectRatio),
    ("flex-direction", P::Direction),
    ("direction", P::WritingDirection),
    // CSS Sizing 4 §6.2; expansion moves them to the axis of the proven writing mode.
    ("contain-intrinsic-inline-size", P::ContainedIntrinsicWidth),
    ("contain-intrinsic-block-size", P::ContainedIntrinsicHeight),
    ("align-items", P::AlignItems),
    ("justify-items", P::JustifyItems),
    ("justify-self", P::JustifySelf),
    ("align-self", P::AlignSelf),
    ("align-content", P::AlignContent),
    ("justify-content", P::JustifyContent),
    ("flex-wrap", P::Wrap),
    ("flex-grow", P::Grow),
    ("padding-top", P::PaddingTop),
    ("padding-bottom", P::PaddingBottom),
    ("padding-inline-start", P::PaddingStart),
    ("padding-inline-end", P::PaddingEnd),
    ("margin-top", P::MarginTop),
    ("margin-bottom", P::MarginBottom),
    ("margin-inline-start", P::MarginStart),
    ("margin-inline-end", P::MarginEnd),
];

/// Every CSS longhand that sets one model property by itself.
pub fn direct() -> impl Iterator<Item = (&'static str, P)> {
    DIRECT.iter().copied().chain(
        crate::simple::SIMPLE_CSS
            .iter()
            .map(|row| (row.css_property, row.property)),
    )
}

pub fn flex_basis(raw: &str) -> Option<V> {
    if matches!(
        raw,
        "auto" | "min-content" | "max-content" | "content" | "fit-content"
    ) {
        return Some(V::Keyword { value: raw.into() });
    }
    crate::value::size_value(P::Width, raw)
        .filter(|v| matches!(v, V::Length { .. } | V::Clamp { .. }))
}

pub const BORDER_STYLES: &[&str] = &[
    "none", "hidden", "dotted", "dashed", "solid", "double", "groove", "ridge", "inset", "outset",
];
pub const EDGES: &[(&str, [P; 3])] = &[
    (
        "border-top",
        [P::BorderTopWidth, P::BorderTopColor, P::BorderTopStyle],
    ),
    (
        "border-right",
        [
            P::BorderRightWidth,
            P::BorderRightColor,
            P::BorderRightStyle,
        ],
    ),
    (
        "border-bottom",
        [
            P::BorderBottomWidth,
            P::BorderBottomColor,
            P::BorderBottomStyle,
        ],
    ),
    (
        "border-left",
        [P::BorderLeftWidth, P::BorderLeftColor, P::BorderLeftStyle],
    ),
];
pub fn edge_properties(name: &str) -> Option<Vec<P>> {
    let general = [P::BorderWidth, P::BorderColor, P::BorderStyle];
    let part = match name {
        "border" => None,
        "border-width" => Some(0),
        "border-color" => Some(1),
        "border-style" => Some(2),
        _ => {
            for (side, props) in EDGES {
                if name == *side {
                    return Some(general.into_iter().chain(*props).collect());
                }
                if let Some(suffix) = name.strip_prefix(side) {
                    let i = match suffix {
                        "-width" => 0,
                        "-color" => 1,
                        "-style" => 2,
                        _ => continue,
                    };
                    return Some(vec![general[i], props[i]]);
                }
            }
            return None;
        }
    };
    Some(match part {
        None => general
            .into_iter()
            .chain(EDGES.iter().flat_map(|(_, props)| *props))
            .collect(),
        Some(i) => std::iter::once(general[i])
            .chain(EDGES.iter().map(|(_, props)| props[i]))
            .collect(),
    })
}

pub fn alpha_mix(raw: &str, vars: &BTreeMap<&str, Option<&str>>) -> Option<V> {
    let mut args = raw
        .strip_prefix("color-mix(")?
        .strip_suffix(')')?
        .split(',')
        .map(str::trim);
    let space = args.next()?;
    if !matches!(space, "in srgb" | "in oklab" | "in oklch") {
        return None;
    }
    let (base, weight) = args.next()?.rsplit_once(' ')?;
    if args.next()? != "transparent" || args.next().is_some() || !weight.ends_with('%') {
        return None;
    }
    let base = if let Some(key) = base.strip_prefix("var(").and_then(|v| v.strip_suffix(')')) {
        vars.get(key)?.as_ref()?
    } else {
        base
    };
    crate::value::color(&format!("color-mix({space}, {base} {weight}, transparent)"))
}
pub fn css_words(raw: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = None;
    let mut depth = 0usize;
    for (index, c) in raw.char_indices() {
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => depth = depth.saturating_sub(1),
            c if c.is_ascii_whitespace() && depth == 0 => {
                if let Some(from) = start.take() {
                    out.push(&raw[from..index]);
                }
            }
            _ => {}
        }
        if !c.is_ascii_whitespace() && start.is_none() {
            start = Some(index);
        }
    }
    if let Some(from) = start {
        out.push(&raw[from..]);
    }
    out
}

pub fn four_sides(raw: &str) -> Option<[&str; 4]> {
    let tokens = css_words(raw);
    match tokens.as_slice() {
        [a] => Some([a, a, a, a]),
        [a, b] => Some([a, b, a, b]),
        [a, b, c] => Some([a, b, c, b]),
        [a, b, c, d] => Some([a, b, c, d]),
        _ => None,
    }
}
pub use crate::legacy::{LEGACY_NAME_ALIASES, canonical_property_name};

/// Both model properties describe the same CSS declaration. Only a
/// concrete track list or a supported auto-fit minimum selects one of them.
pub fn grid_column_projection(value: &V) -> Option<P> {
    match value {
        V::Tracks { .. } => Some(P::GridTemplateColumns),
        V::Length { value, .. } if value.is_finite() && *value >= 0.0 => Some(P::GridColumnMinimum),
        _ => None,
    }
}

/// The model value that a CSS property is only one input of. Each input cascades on its own
/// (CSS Cascade 5 §6), so an inline declaration cannot decide the whole value.
pub fn composition_input(name: &str) -> Option<P> {
    let name = canonical_property_name(name);
    if matches!(name, "transform" | "translate" | "rotate" | "scale") {
        Some(P::Transform)
    } else if crate::border_image::input_property(name) {
        Some(P::BorderImage)
    } else if crate::mask_border::input_property(name) {
        Some(P::MaskBorder)
    } else {
        None
    }
}

pub fn projected(name: &str, value: &V) -> Vec<P> {
    if name == "grid-template-columns"
        && let Some(property) = grid_column_projection(value)
    {
        return vec![property];
    }
    affected(name)
}

pub fn affected(name: &str) -> Vec<P> {
    let name = canonical_property_name(name);
    match name {
        "gap" | "grid-gap" => return vec![P::Gap, P::RowGap, P::ColumnGap],
        "row-gap" | "grid-row-gap" => return vec![P::RowGap],
        "column-gap" | "grid-column-gap" => return vec![P::ColumnGap],
        "columns" => return vec![P::ColumnWidth, P::ColumnCount],
        "page-break-inside" | "-webkit-column-break-inside" => return vec![P::BreakInside],
        _ => {}
    }
    match name {
        "grid" => {
            return vec![
                P::GridTemplateColumns,
                P::GridColumnMinimum,
                P::GridTemplateRows,
                P::GridTemplateAreas,
                P::GridAutoFlow,
                P::GridAutoColumns,
                P::GridAutoRows,
            ];
        }
        "grid-template" => {
            return vec![
                P::GridTemplateColumns,
                P::GridColumnMinimum,
                P::GridTemplateRows,
                P::GridTemplateAreas,
            ];
        }
        "grid-column" => return vec![P::GridColumnStart, P::GridColumnEnd],
        "grid-row" => return vec![P::GridRowStart, P::GridRowEnd],
        "grid-area" => {
            return vec![
                P::GridRowStart,
                P::GridColumnStart,
                P::GridRowEnd,
                P::GridColumnEnd,
            ];
        }
        "transform-origin" => {
            return vec![
                P::TransformOriginX,
                P::TransformOriginY,
                P::TransformOriginZ,
            ];
        }
        "list-style" => {
            return vec![P::ListStyleType, P::ListStyleImage, P::ListStylePosition];
        }
        "background-image" => return vec![P::FillLayers, P::DotColor, P::DotRadius],
        "background-size" => return vec![P::FillLayers, P::TileWidth, P::TileHeight],
        "background-position"
        | "background-position-x"
        | "background-position-y"
        | "background-repeat"
        | "background-origin"
        | "background-blend-mode" => {
            return vec![P::FillLayers];
        }
        "background-clip" => return vec![P::FillLayers, P::BackgroundClip],
        "mask" | "mask-mode" | "mask-position" | "mask-size" | "mask-repeat" | "mask-origin"
        | "mask-clip" | "mask-composite" => return vec![P::MaskLayers],
        "box-shadow" => {
            return vec![P::BoxShadow];
        }
        "inset" => return vec![P::Top, P::Right, P::Bottom, P::Left],
        "border-radius" => {
            let corners = crate::corner_radius::CORNERS.iter();
            return [P::BorderRadius]
                .into_iter()
                .chain(corners.flat_map(|(_, horizontal, vertical)| [*horizontal, *vertical]))
                .collect();
        }
        _ => {}
    }
    if name.starts_with("border-")
        && name.ends_with("-radius")
        && let Some((_, corner)) = DIRECT
            .iter()
            .find(|(css, _)| *css == name && *css != "border-radius")
    {
        let vertical = crate::corner_radius::vertical(name);
        return [P::BorderRadius, *corner]
            .into_iter()
            .chain(vertical)
            .collect();
    }
    if let Some(edges) = edge_properties(name) {
        return edges;
    }
    if let Some(props) = spacing(name) {
        return props.to_vec();
    }
    if name == "grid-template-columns" {
        return vec![P::GridTemplateColumns, P::GridColumnMinimum];
    }
    if let Some((_, prop)) = direct().find(|(css, _)| *css == name) {
        return vec![prop];
    }
    if let Some(targets) = crate::simple_shorthand::targets(name) {
        // A corner shorthand also writes radii, which are not simple styles.
        let mut written = Vec::new();
        for target in targets {
            let properties = crate::simple::property(target)
                .map_or_else(|| affected(target), |property| vec![property]);
            for property in properties {
                if !written.contains(&property) {
                    written.push(property);
                }
            }
        }
        return written;
    }
    match name {
        "overflow" => vec![P::OverflowX],
        "background" => vec![
            P::Background,
            P::FillLayers,
            P::BackgroundClip,
            P::DotRadius,
            P::DotColor,
            P::TileWidth,
            P::TileHeight,
        ],
        "border" | "border-top" | "border-bottom" | "border-left" | "border-right"
        | "border-inline" | "border-block" => vec![P::BorderWidth, P::BorderColor],
        "text-decoration" => vec![
            P::TextDecorationLine,
            P::TextDecorationThickness,
            P::TextDecorationStyle,
            P::TextDecorationColor,
        ],
        "outline" => vec![P::OutlineWidth, P::OutlineStyle, P::OutlineColor],
        "font" => vec![P::FontSize, P::LineHeight, P::FontFamily, P::FontWeight],
        "flex" => vec![P::Grow, P::Shrink, P::FlexBasis],
        "flex-flow" => vec![P::Direction, P::Wrap],
        "place-items" => vec![P::AlignItems, P::JustifyItems],
        "place-self" => vec![P::AlignSelf, P::JustifySelf],
        "place-content" => vec![P::AlignContent, P::JustifyContent],
        "padding-block" | "padding-block-start" | "padding-block-end" => {
            vec![P::PaddingTop, P::PaddingBottom]
        }
        "padding-left" | "padding-right" => vec![P::PaddingStart, P::PaddingEnd],
        "margin-block" | "margin-block-start" | "margin-block-end" => {
            vec![P::MarginTop, P::MarginBottom]
        }
        "margin-left" | "margin-right" => vec![P::MarginStart, P::MarginEnd],
        "inline-size" | "block-size" => vec![P::Width, P::Height],
        "contain-intrinsic-inline-size" | "contain-intrinsic-block-size" => {
            vec![P::ContainedIntrinsicWidth, P::ContainedIntrinsicHeight]
        }
        "min-inline-size" | "min-block-size" => vec![P::MinWidth, P::MinHeight],
        "max-inline-size" | "max-block-size" => vec![P::MaxWidth, P::MaxHeight],
        "all" => direct().map(|(_, p)| p).collect(),
        // A border image's width is the size of its slices, not of the border.
        "border-image" => vec![P::BorderImage],
        "-webkit-mask-box-image" => vec![P::MaskBorder],
        n if crate::mask_border::longhand(n) => vec![P::MaskBorder],
        "-webkit-box-reflect" => vec![P::Reflection],
        // A logical corner names a physical one only once the writing mode is known.
        n if crate::simple::logical_corner_shape(n).is_some()
            || crate::simple_shorthand::targets(n).is_some_and(|targets| {
                targets
                    .iter()
                    .any(|t| crate::simple::logical_corner_shape(t).is_some())
            }) =>
        {
            vec![
                P::CornerTopLeftShape,
                P::CornerTopRightShape,
                P::CornerBottomRightShape,
                P::CornerBottomLeftShape,
            ]
        }
        n if crate::border_image::longhand(n) => vec![P::BorderImage],
        n if n.starts_with("border-") && n.ends_with("-width") => vec![P::BorderWidth],
        n if n.starts_with("border-") && n.ends_with("-color") => vec![P::BorderColor],
        // The writing mode decides which corner a logical radius reaches.
        n if n.starts_with("border-") && n.ends_with("-radius") => affected("border-radius"),
        _ => vec![],
    }
}

#[cfg(test)]
mod tests {
    use super::affected;
    use dui_core::source_model::StyleProperty as P;

    #[test]
    fn axis_gap_longhands_do_not_claim_the_uniform_gap_shorthand() {
        assert_eq!(affected("row-gap"), vec![P::RowGap]);
        assert_eq!(affected("column-gap"), vec![P::ColumnGap]);
        assert_eq!(affected("gap"), vec![P::Gap, P::RowGap, P::ColumnGap]);
    }

    #[test]
    fn a_border_image_width_does_not_set_the_border_width() {
        assert_eq!(affected("border-image-width"), vec![P::BorderImage]);
        assert_eq!(affected("border-image"), vec![P::BorderImage]);
        assert!(affected("border-top-width").contains(&P::BorderTopWidth));
    }

    #[test]
    fn corner_shorthands_affect_radii_and_shapes() {
        assert_eq!(
            affected("corner-top-left"),
            vec![
                P::BorderRadius,
                P::BorderTopLeftRadius,
                P::BorderTopLeftRadiusY,
                P::CornerTopLeftShape
            ]
        );
        let logical = affected("corner-start-start");
        assert!(logical.contains(&P::BorderRadius) && logical.contains(&P::CornerTopRightShape));
        assert!(logical.contains(&P::BorderTopLeftRadius));
        assert_eq!(
            affected("border-start-start-radius"),
            affected("border-radius")
        );
    }

    #[test]
    fn float_and_clear_are_modeled_direct_properties() {
        assert_eq!(affected("float"), vec![P::Float]);
        assert_eq!(affected("clear"), vec![P::Clear]);
    }
}
