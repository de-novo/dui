//! The CSS name of each model property and the model properties of each CSS name.

use super::cache::{COMPLETION_PROPERTIES_CACHE, CSS_PROPERTY_IDS, CSS_PROPERTY_NEXT_ID};
use super::logical_competitors::writing_independent_competitors;
use crate::cascade::writing_mode;
use dui_core::source_model as sm;
use std::collections::BTreeSet;
use std::rc::Rc;

pub(crate) fn style_css_property(property: sm::StyleProperty) -> Option<&'static str> {
    use sm::StyleProperty as P;
    Some(match property {
        P::Order => "order",
        P::TextAlign => "text-align",
        P::BorderCollapse => "border-collapse",
        P::TableLayout => "table-layout",
        P::BorderSpacing => "border-spacing",
        P::CaptionSide => "caption-side",
        P::VerticalAlign => "vertical-align",
        P::TextTransform => "text-transform",
        P::WhiteSpace => "white-space",
        P::WordBreak => "word-break",
        P::OverflowWrap => "overflow-wrap",
        P::BackdropBlur => "backdrop-filter",
        P::BorderStyle => "border-style",
        P::BorderTopWidth => "border-top-width",
        P::BorderTopColor => "border-top-color",
        P::BorderTopStyle => "border-top-style",
        P::BorderRightWidth => "border-right-width",
        P::BorderRightColor => "border-right-color",
        P::BorderRightStyle => "border-right-style",
        P::BorderBottomWidth => "border-bottom-width",
        P::BorderBottomColor => "border-bottom-color",
        P::BorderBottomStyle => "border-bottom-style",
        P::BorderLeftWidth => "border-left-width",
        P::BorderLeftColor => "border-left-color",
        P::BorderLeftStyle => "border-left-style",
        P::Position => "position",
        P::Top => "top",
        P::Right => "right",
        P::Bottom => "bottom",
        P::Left => "left",
        P::ZIndex => "z-index",
        P::Display => "display",
        P::Float => "float",
        P::Clear => "clear",
        P::OverflowX => "overflow-x",
        P::OverflowY => "overflow-y",
        P::Gap => "gap",
        P::RowGap => "row-gap",
        P::ColumnGap => "column-gap",
        P::ColumnCount => "column-count",
        P::ColumnWidth => "column-width",
        P::ColumnFill => "column-fill",
        P::ColumnSpan => "column-span",
        P::BreakInside => "break-inside",
        P::Shrink => "flex-shrink",
        P::FlexBasis => "flex-basis",
        P::Grow => "flex-grow",
        P::Direction => "flex-direction",
        P::Wrap => "flex-wrap",
        P::AlignItems => "align-items",
        P::JustifyItems => "justify-items",
        P::JustifySelf => "justify-self",
        P::AlignSelf => "align-self",
        P::AlignContent => "align-content",
        P::JustifyContent => "justify-content",
        P::Color => "color",
        P::Background => "background-color",
        P::FillLayers => "background-image",
        P::BackgroundClip => "background-clip",
        P::MaskLayers => "mask-image",
        P::Filter => "filter",
        P::OffsetPath => "offset-path",
        P::WrapShape => "shape-outside",
        P::ImageCrop => "object-view-box",
        P::BoxShape => "border-shape",
        P::ColorScheme => "color-scheme",
        P::BorderColor => "border-color",
        P::BorderWidth => "border-width",
        P::BorderRadius => "border-radius",
        P::BorderTopLeftRadius | P::BorderTopLeftRadiusY => "border-top-left-radius",
        P::BorderTopRightRadius | P::BorderTopRightRadiusY => "border-top-right-radius",
        P::BorderBottomRightRadius | P::BorderBottomRightRadiusY => "border-bottom-right-radius",
        P::BorderBottomLeftRadius | P::BorderBottomLeftRadiusY => "border-bottom-left-radius",
        P::Opacity => "opacity",
        P::FontFamily => "font-family",
        P::FontSize => "font-size",
        P::FontWeight => "font-weight",
        P::FontStyle => "font-style",
        P::FontFeatures => "font-feature-settings",
        P::FontVariationAxes => "font-variation-settings",
        P::LineHeight => "line-height",
        P::LetterSpacing => "letter-spacing",
        P::WordSpacing => "word-spacing",
        P::TextShadow => "text-shadow",
        P::TextDecorationLine => "text-decoration-line",
        P::TextDecorationColor => "text-decoration-color",
        P::TextDecorationStyle => "text-decoration-style",
        P::TextDecorationThickness => "text-decoration-thickness",
        P::TextUnderlineOffset => "text-underline-offset",
        P::TextUnderlinePosition => "text-underline-position",
        P::TextDecorationSkipInk => "text-decoration-skip-ink",
        P::Width => "width",
        P::Height => "height",
        P::MinWidth => "min-width",
        P::MaxWidth => "max-width",
        P::MinHeight => "min-height",
        P::MaxHeight => "max-height",
        P::AspectRatio => "aspect-ratio",
        P::PaddingTop => "padding-top",
        P::PaddingBottom => "padding-bottom",
        P::PaddingStart => "padding-inline-start",
        P::PaddingEnd => "padding-inline-end",
        P::MarginTop => "margin-top",
        P::MarginBottom => "margin-bottom",
        P::MarginStart => "margin-inline-start",
        P::MarginEnd => "margin-inline-end",
        P::GridColumnMinimum | P::GridTemplateColumns => "grid-template-columns",
        P::GridTemplateRows => "grid-template-rows",
        P::GridTemplateAreas => "grid-template-areas",
        P::GridAutoFlow => "grid-auto-flow",
        P::GridAutoColumns => "grid-auto-columns",
        P::GridAutoRows => "grid-auto-rows",
        P::GridColumnStart => "grid-column-start",
        P::GridColumnEnd | P::GridColumnSpan => "grid-column-end",
        P::GridRowStart => "grid-row-start",
        P::GridRowEnd | P::GridRowSpan => "grid-row-end",
        P::BoxShadow
        | P::ShadowX
        | P::ShadowY
        | P::ShadowBlur
        | P::ShadowSpread
        | P::ShadowColor => "box-shadow",
        P::DotRadius | P::DotColor => "background-image",
        P::TileWidth | P::TileHeight => "background-size",
        P::BoxSizing => "box-sizing",
        P::Appearance => "appearance",
        P::ContainerType => "container-type",
        P::Visibility => "visibility",
        P::TabSize => "tab-size",
        P::TextIndent => "text-indent",
        P::LineBreakStrategy => "text-wrap-style",
        P::FieldSizing => "field-sizing",
        P::Zoom => "zoom",
        P::ClipShape => "clip-path",
        P::ScrollbarWidth => "scrollbar-width",
        P::ScrollbarColor => "scrollbar-color",
        P::ScrollbarGutter => "scrollbar-gutter",
        P::FillPaint => "fill",
        P::FillOpacity => "fill-opacity",
        P::StrokePaint => "stroke",
        P::StrokeWidth => "stroke-width",
        P::StrokeLineCap => "stroke-linecap",
        P::StrokeLineJoin => "stroke-linejoin",
        P::StrokeMiterlimit => "stroke-miterlimit",
        P::StrokeDashArray => "stroke-dasharray",
        P::StrokeDashOffset => "stroke-dashoffset",
        P::StrokeOpacity => "stroke-opacity",
        P::ReplacedContentFit => "object-fit",
        P::ReplacedContentPosition => "object-position",
        P::InlineTruncation => "text-overflow",
        P::WritingDirection => "direction",
        P::Isolation => "isolation",
        P::ListStyleType => "list-style-type",
        P::ListStyleImage => "list-style-image",
        P::ListStylePosition => "list-style-position",
        P::Transform => "transform",
        P::TransformOriginX | P::TransformOriginY | P::TransformOriginZ => "transform-origin",
        P::OutlineColor => "outline-color",
        P::OutlineStyle => "outline-style",
        P::OutlineWidth => "outline-width",
        P::OutlineOffset => "outline-offset",
        P::BorderImage => "border-image-source",
        P::MaskBorder => "-webkit-mask-box-image-source",
        P::Reflection => "-webkit-box-reflect",
        _ => return dui_css::simple::css_property(property),
    })
}

pub(crate) fn model_property_for_css_property(css_property: &str) -> Option<sm::StyleProperty> {
    use sm::StyleProperty as P;
    Some(match css_property {
        "order" => P::Order,
        "text-align" => P::TextAlign,
        "border-collapse" => P::BorderCollapse,
        "table-layout" => P::TableLayout,
        "border-spacing" => P::BorderSpacing,
        "caption-side" => P::CaptionSide,
        "vertical-align" => P::VerticalAlign,
        "text-transform" => P::TextTransform,
        "white-space" => P::WhiteSpace,
        "word-break" => P::WordBreak,
        "overflow-wrap" | "word-wrap" => P::OverflowWrap,
        "backdrop-filter" => P::BackdropBlur,
        "border-style" => P::BorderStyle,
        "border-top-width" => P::BorderTopWidth,
        "border-top-color" => P::BorderTopColor,
        "border-top-style" => P::BorderTopStyle,
        "border-right-width" => P::BorderRightWidth,
        "border-right-color" => P::BorderRightColor,
        "border-right-style" => P::BorderRightStyle,
        "border-bottom-width" => P::BorderBottomWidth,
        "border-bottom-color" => P::BorderBottomColor,
        "border-bottom-style" => P::BorderBottomStyle,
        "border-left-width" => P::BorderLeftWidth,
        "border-left-color" => P::BorderLeftColor,
        "border-left-style" => P::BorderLeftStyle,
        "position" => P::Position,
        // Schedule both spellings even if a physical declaration is the
        // only candidate. The decision still requires proven axis mapping.
        "top" | "inset-block-start" => P::Top,
        "right" | "inset-inline-end" => P::Right,
        "bottom" | "inset-block-end" => P::Bottom,
        "left" | "inset-inline-start" => P::Left,
        "z-index" => P::ZIndex,
        "display" => P::Display,
        "float" => P::Float,
        "clear" => P::Clear,
        "overflow-x" => P::OverflowX,
        "overflow-y" => P::OverflowY,
        "row-gap" => P::RowGap,
        "column-gap" => P::ColumnGap,
        "column-count" => P::ColumnCount,
        "column-width" => P::ColumnWidth,
        "column-fill" => P::ColumnFill,
        "column-span" => P::ColumnSpan,
        "break-inside" | "page-break-inside" | "-webkit-column-break-inside" => P::BreakInside,
        "flex-shrink" => P::Shrink,
        "flex-basis" => P::FlexBasis,
        "flex-grow" => P::Grow,
        "flex-direction" => P::Direction,
        "flex-wrap" => P::Wrap,
        "align-items" => P::AlignItems,
        "justify-items" => P::JustifyItems,
        "justify-self" => P::JustifySelf,
        "align-self" => P::AlignSelf,
        "align-content" => P::AlignContent,
        "justify-content" => P::JustifyContent,
        "color" => P::Color,
        "background-color" => P::Background,
        "background-image" => P::FillLayers,
        "mask-image" => P::MaskLayers,
        "filter" => P::Filter,
        "color-scheme" => P::ColorScheme,
        "border-color" => P::BorderColor,
        "border-width" => P::BorderWidth,
        "border-radius" => P::BorderRadius,
        "border-top-left-radius" => P::BorderTopLeftRadius,
        "border-top-right-radius" => P::BorderTopRightRadius,
        "border-bottom-right-radius" => P::BorderBottomRightRadius,
        "border-bottom-left-radius" => P::BorderBottomLeftRadius,
        "opacity" => P::Opacity,
        "font-family" => P::FontFamily,
        "font-size" => P::FontSize,
        "font-weight" => P::FontWeight,
        "font-style" => P::FontStyle,
        "line-height" => P::LineHeight,
        "letter-spacing" => P::LetterSpacing,
        "word-spacing" => P::WordSpacing,
        "text-shadow" => P::TextShadow,
        "text-decoration-line" => P::TextDecorationLine,
        "text-decoration-color" => P::TextDecorationColor,
        "text-decoration-style" => P::TextDecorationStyle,
        "text-decoration-thickness" => P::TextDecorationThickness,
        "text-underline-offset" => P::TextUnderlineOffset,
        "text-underline-position" => P::TextUnderlinePosition,
        "text-decoration-skip-ink" => P::TextDecorationSkipInk,
        "width" => P::Width,
        "height" => P::Height,
        "min-width" => P::MinWidth,
        "max-width" => P::MaxWidth,
        "min-height" => P::MinHeight,
        "max-height" => P::MaxHeight,
        "aspect-ratio" => P::AspectRatio,
        // Schedule both spellings even if a physical declaration is the
        // only candidate. The decision still requires proven axis mapping.
        "padding-top" | "padding-block-start" => P::PaddingTop,
        "padding-bottom" | "padding-block-end" => P::PaddingBottom,
        "padding-inline-start" | "padding-left" => P::PaddingStart,
        "padding-inline-end" | "padding-right" => P::PaddingEnd,
        "margin-top" | "margin-block-start" => P::MarginTop,
        "margin-bottom" | "margin-block-end" => P::MarginBottom,
        "margin-inline-start" | "margin-left" => P::MarginStart,
        "margin-inline-end" | "margin-right" => P::MarginEnd,
        "grid-template-columns" => P::GridTemplateColumns,
        "grid-template-rows" => P::GridTemplateRows,
        "grid-template-areas" => P::GridTemplateAreas,
        "grid-auto-flow" => P::GridAutoFlow,
        "grid-auto-columns" => P::GridAutoColumns,
        "grid-auto-rows" => P::GridAutoRows,
        "grid-column-start" => P::GridColumnStart,
        "grid-column-end" => P::GridColumnEnd,
        "grid-row-start" => P::GridRowStart,
        "grid-row-end" => P::GridRowEnd,
        "box-shadow" => P::BoxShadow,
        "box-sizing" => P::BoxSizing,
        "appearance" => P::Appearance,
        "container-type" => P::ContainerType,
        "visibility" => P::Visibility,
        "tab-size" => P::TabSize,
        "text-indent" => P::TextIndent,
        "text-wrap-style" => P::LineBreakStrategy,
        "field-sizing" => P::FieldSizing,
        "scrollbar-width" => P::ScrollbarWidth,
        "scrollbar-color" => P::ScrollbarColor,
        "scrollbar-gutter" => P::ScrollbarGutter,
        "zoom" => P::Zoom,
        "direction" => P::WritingDirection,
        "isolation" => P::Isolation,
        "list-style-type" => P::ListStyleType,
        "list-style-image" => P::ListStyleImage,
        "list-style-position" => P::ListStylePosition,
        "transform" | "translate" | "rotate" | "scale" => P::Transform,
        "clip-path" | "clip" => P::ClipShape,
        "shape-outside" => P::WrapShape,
        "object-view-box" => P::ImageCrop,
        "border-shape" => P::BoxShape,
        "outline-color" => P::OutlineColor,
        "outline-style" => P::OutlineStyle,
        "outline-width" => P::OutlineWidth,
        "outline-offset" => P::OutlineOffset,
        "border-image-source" => P::BorderImage,
        "-webkit-mask-box-image-source" => P::MaskBorder,
        "-webkit-box-reflect" => P::Reflection,
        "fill" => P::FillPaint,
        "fill-opacity" => P::FillOpacity,
        "stroke" => P::StrokePaint,
        "stroke-width" => P::StrokeWidth,
        "stroke-linecap" => P::StrokeLineCap,
        "stroke-linejoin" => P::StrokeLineJoin,
        "stroke-miterlimit" => P::StrokeMiterlimit,
        "stroke-dasharray" => P::StrokeDashArray,
        "stroke-dashoffset" => P::StrokeDashOffset,
        "stroke-opacity" => P::StrokeOpacity,
        "object-fit" => P::ReplacedContentFit,
        "object-position" => P::ReplacedContentPosition,
        "text-overflow" => P::InlineTruncation,
        _ => return dui_css::simple::property(css_property),
    })
}

pub(crate) fn model_properties_for_css_property(css_property: &str) -> Vec<sm::StyleProperty> {
    use sm::StyleProperty as P;
    match css_property {
        // Registry for CSS declarations whose computed value is represented by several
        // model properties. Cascade decisions are shared; projection below is per model
        // property, so the shared declaration never becomes one ambiguous scalar.
        "transform-origin" => vec![
            P::TransformOriginX,
            P::TransformOriginY,
            P::TransformOriginZ,
        ],
        "grid-template-columns" => vec![P::GridTemplateColumns, P::GridColumnMinimum],
        "background" => vec![
            P::Background,
            P::FillLayers,
            P::BackgroundClip,
            P::DotRadius,
            P::DotColor,
            P::TileWidth,
            P::TileHeight,
        ],
        "background-image" => vec![P::FillLayers, P::DotColor, P::DotRadius],
        "background-size" => vec![P::FillLayers, P::TileWidth, P::TileHeight],
        "background-clip" => vec![P::FillLayers, P::BackgroundClip],
        "mask" | "mask-mode" | "mask-position" | "mask-size" | "mask-repeat" | "mask-origin"
        | "mask-clip" | "mask-composite" => vec![P::MaskLayers],
        "box-shadow" => vec![
            P::BoxShadow,
            P::ShadowX,
            P::ShadowY,
            P::ShadowBlur,
            P::ShadowSpread,
            P::ShadowColor,
        ],
        _ if let Some(vertical) = dui_css::corner_radius::vertical(css_property) => {
            let horizontal = model_property_for_css_property(css_property);
            horizontal.into_iter().chain([vertical]).collect()
        }
        // A logical corner shape is decided as the physical corner it competes with.
        _ if let Some(physical) = dui_css::simple::logical_corner_shape(css_property) => {
            model_property_for_css_property(physical)
                .into_iter()
                .collect()
        }
        _ => model_property_for_css_property(css_property)
            .into_iter()
            .collect(),
    }
}

pub(super) fn cascade_model_properties(
    table: &sm::BuiltCssCascade,
    table_id: usize,
) -> Rc<BTreeSet<sm::StyleProperty>> {
    COMPLETION_PROPERTIES_CACHE.with(|cache| {
        cache
            .borrow_mut()
            .entry(table_id)
            .or_insert_with(|| Rc::new(cascade_model_properties_uncached(table)))
            .clone()
    })
}

fn cascade_model_properties_uncached(table: &sm::BuiltCssCascade) -> BTreeSet<sm::StyleProperty> {
    let rules = table
        .rules
        .iter()
        .filter(|rule| !dui_css::rule_targets_pseudo_element(rule));
    let mut declared = BTreeSet::new();
    let mut longhands = BTreeSet::new();
    for declaration in rules.flat_map(|rule| &rule.declarations) {
        declared.insert(declaration.css_property.as_str());
        let written = declaration.longhands.iter();
        for longhand in written.chain(&declaration.omitted_longhand_resets) {
            longhands.insert(longhand.css_property.as_str());
        }
    }
    let mut out = BTreeSet::new();
    for css_property in declared {
        out.extend(model_properties_for_css_property(css_property));
    }
    for css_property in longhands {
        extend_with_reachable_properties(&mut out, css_property);
    }
    out
}

/// The properties that `style` attributes in `root` set, for a page with a rule that has `all`:
/// that rule resets them too, although no sheet names them.
pub(super) fn properties_all_resets(
    root: &sm::Node,
    table: &sm::BuiltCssCascade,
) -> BTreeSet<sm::StyleProperty> {
    let mut out = BTreeSet::new();
    let mut declarations = table.rules.iter().flat_map(|rule| &rule.declarations);
    if declarations.any(|declaration| declaration.css_property == "all") {
        add_set_properties(root, &mut out);
    }
    out
}

fn add_set_properties(node: &sm::Node, out: &mut BTreeSet<sm::StyleProperty>) {
    if let sm::Node::Element(element) = node {
        out.extend(element.style.iter().map(|set| set.property));
        let shadow = element.shadow_root.as_ref();
        let shadow = shadow.and_then(|root| root.children.as_ref());
        for child in shadow.into_iter().flatten() {
            add_set_properties(child, out);
        }
    }
    for child in node.children() {
        add_set_properties(child, out);
    }
}

/// Every model property that a longhand can decide.
fn extend_with_reachable_properties(out: &mut BTreeSet<sm::StyleProperty>, css_property: &str) {
    out.extend(model_properties_for_css_property(css_property));
    // A logical longhand can set a different physical side in each writing mode, so every model
    // property it can reach takes part in completion.
    for competitor in writing_mode::competitors_in_any_mode(css_property)
        .into_iter()
        .flatten()
    {
        out.extend(model_properties_for_css_property(&competitor));
    }
    // A prefixed axis alone still decides the property its family shares, so that property
    // takes part in completion and the axis is reported there.
    if let Some(competitors) = writing_independent_competitors(css_property) {
        for competitor in competitors.iter() {
            out.extend(model_properties_for_css_property(competitor));
        }
    }
    match css_property {
        "grid-column-end" => {
            out.insert(sm::StyleProperty::GridColumnSpan);
        }
        "grid-row-end" => {
            out.insert(sm::StyleProperty::GridRowSpan);
        }
        _ => {}
    }
}

pub(super) fn cascade_css_property_id(css_property: &str) -> usize {
    if let Some(existing) = CSS_PROPERTY_IDS.with(|cache| cache.borrow().get(css_property).copied())
    {
        return existing;
    }
    let id = CSS_PROPERTY_NEXT_ID.with(|next| {
        let id = next.get();
        next.set(id + 1);
        id
    });
    CSS_PROPERTY_IDS.with(|cache| {
        cache.borrow_mut().insert(css_property.to_owned(), id);
    });
    id
}

pub(super) fn inherited_property_css(property: sm::StyleProperty) -> Option<&'static str> {
    use sm::StyleProperty as P;
    Some(match property {
        P::Color => "color",
        P::ScrollbarColor => "scrollbar-color",
        P::FontFamily => "font-family",
        P::FontSize => "font-size",
        P::FontStyle => "font-style",
        P::FontWeight => "font-weight",
        P::LetterSpacing => "letter-spacing",
        P::WordSpacing => "word-spacing",
        P::TextShadow => "text-shadow",
        P::LineHeight => "line-height",
        P::TextAlign => "text-align",
        P::TextTransform => "text-transform",
        P::WhiteSpace => "white-space",
        P::WordBreak => "word-break",
        P::OverflowWrap => "overflow-wrap",
        P::Visibility => "visibility",
        P::TabSize => "tab-size",
        P::TextIndent => "text-indent",
        P::LineBreakStrategy => "text-wrap-style",
        P::CaptionSide => "caption-side",
        P::BorderSpacing => "border-spacing",
        P::ListStyleType => "list-style-type",
        P::ListStyleImage => "list-style-image",
        P::ListStylePosition => "list-style-position",
        P::TextUnderlineOffset => "text-underline-offset",
        P::TextUnderlinePosition => "text-underline-position",
        P::TextDecorationSkipInk => "text-decoration-skip-ink",
        P::FillPaint => "fill",
        P::FillOpacity => "fill-opacity",
        P::StrokePaint => "stroke",
        P::StrokeWidth => "stroke-width",
        P::StrokeLineCap => "stroke-linecap",
        P::StrokeLineJoin => "stroke-linejoin",
        P::StrokeMiterlimit => "stroke-miterlimit",
        P::StrokeDashArray => "stroke-dasharray",
        P::StrokeDashOffset => "stroke-dashoffset",
        P::StrokeOpacity => "stroke-opacity",
        _ => {
            return property
                .simple()
                .filter(|style| style.inherited)
                .and_then(|style| dui_css::simple::css_property(style.property));
        }
    })
}

/// The longhands written into the source winner, in shorthand order.
pub(super) const BORDER_IMAGE_PARTS: [&str; 4] = [
    "border-image-slice",
    "border-image-width",
    "border-image-outset",
    "border-image-repeat",
];

/// Whether a longhand is one of the parts written into the source winner.
pub(super) fn is_border_image_part(css_property: &str) -> bool {
    BORDER_IMAGE_PARTS.contains(&css_property)
}

pub(super) fn canonical_animation_property(css_property: &str) -> &str {
    css_property
        .strip_prefix("-webkit-")
        .unwrap_or(css_property)
}
