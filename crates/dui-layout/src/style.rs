use crate::measure::FontMetrics;
use dui_core::source_model as sm;
use dui_core::source_model::calculation;
use std::{borrow::Cow, collections::BTreeMap};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LayoutEnvironment {
    pub width: f64,
    /// The part of the width that a gutter of the viewport always takes. Viewport units leave
    /// it out, media conditions do not (CSS Values 4 §6.1.2.1).
    pub viewport_gutter: f64,
    pub height: f64,
    pub root_font_size: f64,
    pub font_scale: f64,
    /// Effective zoom of the element whose length is being resolved. Computed values
    /// stay unscaled; only conversion into a used length multiplies non-percentage units.
    pub zoom: f64,
    pub dark: bool,
    /// Font-relative unit metrics for the element whose length is being resolved.
    pub font: FontUnitMetrics,
}

impl LayoutEnvironment {
    /// The width that `100vw` stands for.
    pub fn unit_width(self) -> f64 {
        (self.width - self.viewport_gutter).max(0.0)
    }

    /// The same environment at the computed-value stage. Zoom is a used-value
    /// multiplier, so font computation, inheritance and media/container conditions
    /// evaluate lengths without it.
    pub fn without_zoom(mut self) -> Self {
        self.zoom = 1.0;
        self
    }
}

/// The CSS-pixel length of one relative unit for an element: its font metrics after
/// line-height resolution and its query containers. Absent values are unknown.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FontUnitMetrics {
    pub ch: Option<f64>,
    pub ex: Option<f64>,
    pub cap: Option<f64>,
    pub ic: Option<f64>,
    pub lh: Option<f64>,
    pub rlh: Option<f64>,
    /// The root element's `ex`, `ch`, `cap` and `ic` (CSS Values 4 §6.1.2).
    pub root: RootFontUnits,
    /// `1cqi` and `1cqb`: a hundredth of the nearest query container above the element, or
    /// of the small viewport without one (CSS Conditional 5 §container-lengths).
    pub cqi: Option<f64>,
    pub cqb: Option<f64>,
    /// What `100vw` stands for is not proven. It is resolved to the whole width.
    pub viewport_width_unproven: bool,
}

/// The font units of the root element, for the root-relative units.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RootFontUnits {
    pub ex: Option<f64>,
    pub ch: Option<f64>,
    pub cap: Option<f64>,
    pub ic: Option<f64>,
}

impl RootFontUnits {
    pub fn of(font: &FontUnitMetrics) -> Self {
        Self {
            ex: font.ex,
            ch: font.ch,
            cap: font.cap,
            ic: font.ic,
        }
    }
}

impl FontUnitMetrics {
    pub fn from_font_metrics(
        metrics: FontMetrics,
        line_height: Option<f64>,
        root_line_height: Option<f64>,
    ) -> Self {
        Self {
            ch: metrics.zero_advance,
            ex: metrics.x_height,
            cap: metrics.cap_height,
            ic: metrics.water_advance,
            lh: line_height,
            rlh: root_line_height,
            ..Self::default()
        }
    }
}

pub(crate) fn container_query_unit(unit: sm::LengthUnit) -> bool {
    matches!(
        unit,
        sm::LengthUnit::Cqw
            | sm::LengthUnit::Cqh
            | sm::LengthUnit::Cqi
            | sm::LengthUnit::Cqb
            | sm::LengthUnit::Cqmin
            | sm::LengthUnit::Cqmax
    )
}

/// Pixel length of one container-query unit on the element's inline and block axes.
/// `None` means the nearest-container evidence is uncertain.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ContainerUnitBases {
    pub inline: Option<f64>,
    pub block: Option<f64>,
}

impl ContainerUnitBases {
    pub(crate) fn unit(self, unit: sm::LengthUnit) -> Option<f64> {
        match unit {
            // The source model's writing-mode vocabulary is horizontal in both directions.
            // Width is therefore the inline axis and height the block axis for every mode it
            // can represent; vertical writing modes stay outside the proven subset.
            sm::LengthUnit::Cqw | sm::LengthUnit::Cqi => self.inline,
            sm::LengthUnit::Cqh | sm::LengthUnit::Cqb => self.block,
            sm::LengthUnit::Cqmin => Some(self.inline?.min(self.block?)),
            sm::LengthUnit::Cqmax => Some(self.inline?.max(self.block?)),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ComputedStyle {
    pub values: BTreeMap<sm::StyleProperty, sm::StyleValue>,
    /// Expansion-recorded dual font-size state for the winning font-size declaration.
    /// Layout keeps this beside `values` because `em` resolution uses `specifiedPx`
    /// while text metrics and unitless line-height use `computedPx`.
    pub font_size_evidence: Option<sm::FontSizeEvidence>,
    pub unresolved: Vec<String>,
    /// Winning declarations that stayed unresolved. They are evidence for later layout-time
    /// resolution only; they are not part of `values`, so the cascade fallback is unchanged.
    pub unresolved_values: BTreeMap<sm::StyleProperty, sm::StyleValue>,
    /// Computed display keyword when proven for this element (explicit declaration or
    /// element default display). Used only to resolve `display: inherit` on children
    /// when this element has no explicit `StyleProperty::Display` declaration.
    pub inherited_display: Option<String>,
    /// Font-size and query-container facts that the cascade carries to descendants.
    pub font_state: FontState,
    /// What the box is in a ruby. Its display is then `inline`.
    pub(crate) ruby: Option<crate::engine::RubyRole>,
}

/// Whether an ancestor establishes a query container on one axis.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum QueryContainerAxis {
    /// No ancestor does: container-query units use the small viewport (CSS Contain 3 §6).
    #[default]
    None,
    /// The nearest one is not laid out yet.
    Present,
    /// A hundredth of the content box of the nearest one, before zoom.
    Sized(f64),
    /// An ancestor's container type is unresolved.
    Unknown,
}

impl QueryContainerAxis {
    /// The state below an element that is in the state `self` and is itself in `own`.
    fn with(self, own: Self) -> Self {
        match (self, own) {
            (_, Self::Present | Self::Sized(_) | Self::Unknown) => own,
            (Self::None | Self::Present | Self::Sized(_) | Self::Unknown, Self::None) => self,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct QueryContainers {
    pub inline: QueryContainerAxis,
    pub block: QueryContainerAxis,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FontState {
    /// Row of the absolute-size keyword table when the computed font size came from an
    /// absolute-size keyword, also when it was inherited (CSS Fonts 4 §2.5).
    pub keyword: Option<usize>,
    /// The element has its own winning `fontSize` declaration.
    pub declared: bool,
    /// The size the element's glyphs are drawn at under `fontSizeAdjust`. Only the glyphs
    /// and the metrics of the font use it: `em`, percentages, number line heights and
    /// children count from the computed size (measured in Chrome 159).
    pub adjusted_size: Option<f64>,
    /// Query containers among this element's ancestors.
    pub containers: QueryContainers,
    /// Query containers among the ancestors of this element's children.
    pub containers_below: QueryContainers,
    /// The nearest block container around this element is right-to-left: the direction
    /// `float` and `clear` take their inline-start and inline-end from (CSS Logical 1 §3.1).
    pub block_rtl: bool,
    /// The same for this element's children: its own direction when it is a block
    /// container, otherwise `block_rtl`.
    pub block_rtl_below: bool,
    /// Computed border widths of this element in CSS pixels, in the order of
    /// [`BORDER_SIDES`]. A side without a line style uses no width but still has one that a
    /// child can inherit (CSS Backgrounds 3 §3.3).
    pub border_widths: [Option<f64>; 4],
    /// The used line height that `lineHeightMultiple` gives this element's own font, in CSS
    /// pixels before zoom. Each element works it out from its own font, so it is not
    /// inherited.
    pub multiplied_line_height: Option<f64>,
    /// The normal line height without the font's gap or without other fonts, when
    /// `fontLeading` or `fallbackFontSpacing` asks for it.
    pub natural_line_height: Option<f64>,
    /// The font's own line height, which `lineHeightMode: per-line` keeps at least, in CSS pixels
    /// before zoom.
    pub least_line_height: Option<f64>,
    /// What `lineHeightMode: between` puts under each line but the last, in CSS pixels before
    /// zoom.
    pub between_lines: f64,
    /// The part of the first line's own padding that comes on top there.
    pub between_share: f64,
}

/// The width and line style of each border side: top, right, bottom, left.
pub(crate) const BORDER_SIDES: [(sm::StyleProperty, sm::StyleProperty); 4] = [
    (
        sm::StyleProperty::BorderTopWidth,
        sm::StyleProperty::BorderTopStyle,
    ),
    (
        sm::StyleProperty::BorderRightWidth,
        sm::StyleProperty::BorderRightStyle,
    ),
    (
        sm::StyleProperty::BorderBottomWidth,
        sm::StyleProperty::BorderBottomStyle,
    ),
    (
        sm::StyleProperty::BorderLeftWidth,
        sm::StyleProperty::BorderLeftStyle,
    ),
];

/// The initial border width, `medium`.
pub(crate) const MEDIUM_BORDER: f64 = 3.0;

/// The computed width of a border side.
pub(crate) fn border_side(style: &ComputedStyle, side: usize) -> sm::StyleValue {
    sm::StyleValue::Length {
        value: style.font_state.border_widths[side].unwrap_or(MEDIUM_BORDER),
        unit: sm::LengthUnit::Px,
    }
}

/// What `inherit` gives a border side: the parent's own side, whether the parent declared it
/// for that side or for all of them. `None` for other properties.
fn inherited_border(parent: &ComputedStyle, property: sm::StyleProperty) -> Option<sm::StyleValue> {
    BORDER_SIDES
        .iter()
        .enumerate()
        .find_map(|(side, (width, line))| {
            if property == *width {
                Some(border_side(parent, side))
            } else if property == *line {
                parent
                    .values
                    .get(line)
                    .or_else(|| parent.values.get(&sm::StyleProperty::BorderStyle))
                    .cloned()
                    .or_else(|| {
                        Some(sm::StyleValue::Keyword {
                            value: "none".to_owned(),
                        })
                    })
            } else {
                None
            }
        })
}

/// Whether `value` is the CSS-wide keyword `inherit`, also behind a token.
fn is_inherit(value: &sm::StyleValue) -> bool {
    match value {
        sm::StyleValue::Keyword { value } => value == "inherit",
        sm::StyleValue::Token {
            resolved: Some(resolved),
            ..
        } => is_inherit(resolved),
        _ => false,
    }
}

impl FontState {
    fn child_of(parent: &ComputedStyle) -> Self {
        let containers = parent.font_state.containers_below;
        Self {
            keyword: parent.font_state.keyword,
            declared: false,
            adjusted_size: None,
            containers,
            containers_below: containers,
            block_rtl: parent.font_state.block_rtl_below,
            block_rtl_below: parent.font_state.block_rtl_below,
            border_widths: [None; 4],
            multiplied_line_height: None,
            natural_line_height: None,
            between_lines: 0.0,
            least_line_height: None,
            between_share: 0.0,
        }
    }

    fn with_own_container(
        mut self,
        values: &BTreeMap<sm::StyleProperty, sm::StyleValue>,
        unknown: bool,
    ) -> Self {
        let own = if unknown {
            QueryContainers {
                inline: QueryContainerAxis::Unknown,
                block: QueryContainerAxis::Unknown,
            }
        } else {
            match values.get(&sm::StyleProperty::ContainerType) {
                Some(sm::StyleValue::Keyword { value }) if value == "size" => QueryContainers {
                    inline: QueryContainerAxis::Present,
                    block: QueryContainerAxis::Present,
                },
                Some(sm::StyleValue::Keyword { value }) if value == "inline-size" => {
                    QueryContainers {
                        inline: QueryContainerAxis::Present,
                        block: QueryContainerAxis::None,
                    }
                }
                _ => QueryContainers::default(),
            }
        };
        self.containers_below = QueryContainers {
            inline: self.containers.inline.with(own.inline),
            block: self.containers.block.with(own.block),
        };
        self
    }
}

pub(crate) fn record_element_display(style: &mut ComputedStyle, default_display: &str) {
    let display_unresolved = style
        .unresolved_values
        .contains_key(&sm::StyleProperty::Display)
        || style.unresolved.iter().any(|entry| {
            crate::unresolved_entry_property(entry) == Some(sm::StyleProperty::Display)
        });
    style.inherited_display = if display_unresolved {
        None
    } else {
        Some(match style.values.get(&sm::StyleProperty::Display) {
            Some(sm::StyleValue::Keyword { value }) => value.clone(),
            _ => default_display.to_owned(),
        })
    };
}

pub fn inherited(property: sm::StyleProperty) -> bool {
    if let Some(style) = property.simple() {
        return style.inherited;
    }
    matches!(
        property,
        sm::StyleProperty::BorderCollapse
            | sm::StyleProperty::BorderSpacing
            | sm::StyleProperty::CaptionSide
            | sm::StyleProperty::Color
            // CSS Scrollbars 1 §2: Inherited: yes.
            | sm::StyleProperty::ScrollbarColor
            // CSS Fonts 4: every input composing these union maps is inherited.
            | sm::StyleProperty::FontFeatures
            | sm::StyleProperty::FontVariationAxes
            | sm::StyleProperty::FontOpticalSize
            | sm::StyleProperty::FontFamily
            | sm::StyleProperty::FontSize
            | sm::StyleProperty::FontStyle
            | sm::StyleProperty::FontWeight
            | sm::StyleProperty::LetterSpacing
            | sm::StyleProperty::WordSpacing
            | sm::StyleProperty::TextShadow
            | sm::StyleProperty::LineHeight
            | sm::StyleProperty::WordBreak
            | sm::StyleProperty::OverflowWrap
            | sm::StyleProperty::TextAlign
            | sm::StyleProperty::TextTransform
            | sm::StyleProperty::WhiteSpace
            | sm::StyleProperty::WritingDirection
            | sm::StyleProperty::Visibility
            | sm::StyleProperty::TabSize
            // CSS Overflow 4 §block-ellipsis: Inherited: yes.
            | sm::StyleProperty::BlockEllipsis
            | sm::StyleProperty::TextIndent
            | sm::StyleProperty::LineBreakStrategy
            | sm::StyleProperty::TextUnderlineOffset
            | sm::StyleProperty::TextUnderlinePosition
            | sm::StyleProperty::TextDecorationSkipInk
            // SVG 2 §13 property tables: every vector paint property inherits.
            | sm::StyleProperty::FillPaint
            | sm::StyleProperty::FillOpacity
            | sm::StyleProperty::StrokePaint
            | sm::StyleProperty::StrokeWidth
            | sm::StyleProperty::StrokeLineCap
            | sm::StyleProperty::StrokeLineJoin
            | sm::StyleProperty::StrokeMiterlimit
            | sm::StyleProperty::StrokeDashArray
            | sm::StyleProperty::StrokeDashOffset
            | sm::StyleProperty::StrokeOpacity
    )
}

pub(crate) fn length_px(
    length: &sm::Length,
    env: LayoutEnvironment,
    font_size: f64,
    percent_base: f64,
) -> Option<f64> {
    let unscaled = match length.unit {
        sm::LengthUnit::Px | sm::LengthUnit::Dp => length.value,
        sm::LengthUnit::Sp => length.value * env.font_scale,
        sm::LengthUnit::Rem => length.value * env.root_font_size,
        sm::LengthUnit::Em => length.value * font_size,
        sm::LengthUnit::Pt => length.value * 96.0 / 72.0,
        sm::LengthUnit::Percent => length.value * percent_base / 100.0,
        sm::LengthUnit::Vw | sm::LengthUnit::Svw | sm::LengthUnit::Lvw | sm::LengthUnit::Dvw => {
            length.value * env.unit_width() / 100.0
        }
        sm::LengthUnit::Vh | sm::LengthUnit::Svh | sm::LengthUnit::Lvh | sm::LengthUnit::Dvh => {
            length.value * env.height / 100.0
        }
        sm::LengthUnit::Vmin => length.value * env.unit_width().min(env.height) / 100.0,
        sm::LengthUnit::Vmax => length.value * env.unit_width().max(env.height) / 100.0,
        sm::LengthUnit::Cqw
        | sm::LengthUnit::Cqh
        | sm::LengthUnit::Cqi
        | sm::LengthUnit::Cqb
        | sm::LengthUnit::Cqmin
        | sm::LengthUnit::Cqmax => {
            let bases = ContainerUnitBases {
                inline: env.font.cqi,
                block: env.font.cqb,
            };
            length.value * bases.unit(length.unit)?
        }
        sm::LengthUnit::Ch => length.value * env.font.ch?,
        sm::LengthUnit::Ex => length.value * env.font.ex?,
        sm::LengthUnit::Cap => length.value * env.font.cap?,
        sm::LengthUnit::Ic => length.value * env.font.ic?,
        sm::LengthUnit::Lh => length.value * env.font.lh?,
        sm::LengthUnit::Rlh => length.value * env.font.rlh?,
        sm::LengthUnit::Rex => length.value * env.font.root.ex?,
        sm::LengthUnit::Rch => length.value * env.font.root.ch?,
        sm::LengthUnit::Rcap => length.value * env.font.root.cap?,
        sm::LengthUnit::Ric => length.value * env.font.root.ic?,
    };
    Some(
        unscaled
            * if length.unit == sm::LengthUnit::Percent {
                1.0
            } else {
                env.zoom
            },
    )
}

/// Resolve a paint length before projection, without a percentage base, font
/// metrics or query container. An em needs the declaring element's font size.
pub fn paint_length_px(
    length: &sm::Length,
    viewport: crate::Size2,
    root_font_size: f64,
    font_scale: f64,
    font_size: Option<f64>,
) -> Option<f64> {
    if length.unit == sm::LengthUnit::Percent {
        return None;
    }
    let env = LayoutEnvironment {
        width: viewport.width,
        height: viewport.height,
        viewport_gutter: 0.0,
        root_font_size,
        font_scale,
        zoom: 1.0,
        dark: false,
        font: FontUnitMetrics::default(),
    };
    let em = if length.unit == sm::LengthUnit::Em {
        font_size?
    } else {
        0.
    };
    length_px(length, env, em, 0.).filter(|px| px.is_finite())
}

#[derive(Clone, Copy, Debug)]
struct EvaluatedMathValue {
    value: f64,
    length_power: i32,
}

impl EvaluatedMathValue {
    fn same_type(self, other: Self) -> bool {
        self.length_power == other.length_power
    }
}

fn evaluate_length_expression_node(
    expression: &sm::LengthExpressionNode,
    env: LayoutEnvironment,
    font_size: f64,
    percent_base: Option<f64>,
    container_bases: Option<ContainerUnitBases>,
) -> Option<EvaluatedMathValue> {
    use sm::LengthExpressionNode as Node;
    match expression {
        Node::Number { value } => Some(EvaluatedMathValue {
            value: *value,
            length_power: 0,
        }),
        Node::Dimension { value, unit } => {
            let px = if *unit == sm::LengthUnit::Percent {
                Some(*value * percent_base? / 100.0)
            } else if let Some(bases) = container_bases.filter(|_| container_query_unit(*unit)) {
                Some(*value * bases.unit(*unit)?)
            } else {
                length_px(
                    &sm::Length {
                        value: *value,
                        unit: *unit,
                    },
                    env,
                    font_size,
                    percent_base.unwrap_or(0.0),
                )
            };
            Some(EvaluatedMathValue {
                value: px?,
                length_power: 1,
            })
        }
        Node::Sum { terms } => {
            let mut iter = terms.iter();
            let mut total = evaluate_length_expression_node(
                iter.next()?,
                env,
                font_size,
                percent_base,
                container_bases,
            )?;
            for term in iter {
                let next = evaluate_length_expression_node(
                    term,
                    env,
                    font_size,
                    percent_base,
                    container_bases,
                )?;
                if !total.same_type(next) {
                    return None;
                }
                total.value += next.value;
            }
            Some(total)
        }
        Node::Negate { value } => {
            let mut value = evaluate_length_expression_node(
                value,
                env,
                font_size,
                percent_base,
                container_bases,
            )?;
            value.value = -value.value;
            Some(value)
        }
        Node::Product { factors } => {
            let mut iter = factors.iter();
            let mut total = evaluate_length_expression_node(
                iter.next()?,
                env,
                font_size,
                percent_base,
                container_bases,
            )?;
            for factor in iter {
                let next = evaluate_length_expression_node(
                    factor,
                    env,
                    font_size,
                    percent_base,
                    container_bases,
                )?;
                total.value *= next.value;
                total.length_power += next.length_power;
            }
            Some(total)
        }
        Node::Invert { value } => {
            let mut value = evaluate_length_expression_node(
                value,
                env,
                font_size,
                percent_base,
                container_bases,
            )?;
            value.value = 1.0 / value.value;
            value.length_power = -value.length_power;
            Some(value)
        }
        Node::Min { values } | Node::Max { values } => {
            let maximum = matches!(expression, Node::Max { .. });
            let mut iter = values.iter();
            let mut result = evaluate_length_expression_node(
                iter.next()?,
                env,
                font_size,
                percent_base,
                container_bases,
            )?;
            for value in iter {
                let next = evaluate_length_expression_node(
                    value,
                    env,
                    font_size,
                    percent_base,
                    container_bases,
                )?;
                if !result.same_type(next) {
                    return None;
                }
                result.value = if maximum {
                    calculation::greatest(result.value, next.value)
                } else {
                    calculation::least(result.value, next.value)
                };
            }
            Some(result)
        }
        Node::Clamp {
            min,
            preferred,
            max,
        } => {
            let min = evaluate_length_expression_node(
                min,
                env,
                font_size,
                percent_base,
                container_bases,
            )?;
            let preferred = evaluate_length_expression_node(
                preferred,
                env,
                font_size,
                percent_base,
                container_bases,
            )?;
            let max = evaluate_length_expression_node(
                max,
                env,
                font_size,
                percent_base,
                container_bases,
            )?;
            if !min.same_type(preferred) || !min.same_type(max) {
                return None;
            }
            Some(EvaluatedMathValue {
                value: calculation::between(min.value, preferred.value, max.value),
                length_power: min.length_power,
            })
        }
        Node::Round {
            strategy,
            value,
            step,
        } => {
            let one = |node| {
                evaluate_length_expression_node(node, env, font_size, percent_base, container_bases)
            };
            let (mut value, step) = (one(value)?, one(step)?);
            if !value.same_type(step) {
                return None;
            }
            value.value = strategy.round(value.value, step.value);
            Some(value)
        }
        // Anchor geometry exists only after in-flow layout; the anchored pass replaces these
        // nodes with lengths before it evaluates the calculation.
        Node::Anchor { .. } => None,
    }
}

/// Evaluate a typed length calculation. `percent_base` is required only when a
/// percentage leaf occurs; container-query leaves require their own resolved bases.
/// The final value must have length type; infinity becomes the longest length and what is no
/// number becomes zero (CSS Values 4 §10.12).
pub(crate) fn length_expression_px(
    expression: &sm::LengthExpressionNode,
    env: LayoutEnvironment,
    font_size: f64,
    percent_base: Option<f64>,
    container_bases: Option<ContainerUnitBases>,
) -> Option<f64> {
    let value =
        evaluate_length_expression_node(expression, env, font_size, percent_base, container_bases)?;
    (value.length_power == 1)
        .then(|| calculation::result_within(value.value, calculation::LENGTH_LIMIT))
}

/// The pixels of a calculation whose lengths are pixels already; a percentage is a part of
/// `percent_base`. `None` when one has no base, or when the result is no length.
pub fn px_expression(
    expression: &sm::LengthExpressionNode,
    percent_base: Option<f64>,
) -> Option<f64> {
    let env = LayoutEnvironment {
        width: 0.0,
        height: 0.0,
        viewport_gutter: 0.0,
        root_font_size: 0.0,
        font_scale: 1.0,
        zoom: 1.0,
        dark: false,
        font: FontUnitMetrics::default(),
    };
    length_expression_px(expression, env, 0.0, percent_base, None)
}

pub fn value_length_px(
    value: &sm::StyleValue,
    env: LayoutEnvironment,
    font_size: f64,
    percent_base: f64,
) -> Option<f64> {
    match value {
        sm::StyleValue::Length { value, unit } => length_px(
            &sm::Length {
                value: *value,
                unit: *unit,
            },
            env,
            font_size,
            percent_base,
        ),
        sm::StyleValue::Clamp {
            min,
            preferred,
            max,
        } => Some(calculation::between(
            length_px(min, env, font_size, percent_base)?,
            length_px(preferred, env, font_size, percent_base)?,
            length_px(max, env, font_size, percent_base)?,
        )),
        sm::StyleValue::LengthExpression { expression } => {
            length_expression_px(expression, env, font_size, Some(percent_base), None)
        }
        sm::StyleValue::Number { value } => Some(*value),
        sm::StyleValue::Token { resolved, .. } => resolved
            .as_deref()
            .and_then(|v| value_length_px(v, env, font_size, percent_base)),
        sm::StyleValue::Unresolved { refinement, .. } => refinement
            .as_deref()
            .and_then(|v| value_length_px(v, env, font_size, percent_base)),
        sm::StyleValue::Color { .. }
        | sm::StyleValue::Keyword { .. }
        | sm::StyleValue::Tracks { .. }
        | sm::StyleValue::GridAreas { .. }
        | sm::StyleValue::GridLine { .. }
        | sm::StyleValue::Transforms { .. }
        | sm::StyleValue::FillLayers { .. }
        | sm::StyleValue::Filters { .. }
        | sm::StyleValue::Image { .. }
        | sm::StyleValue::ClipShape { .. }
        | sm::StyleValue::ScrollbarColor { .. }
        | sm::StyleValue::FontFeatures { .. }
        | sm::StyleValue::FontVariationAxes { .. }
        | sm::StyleValue::DashPattern { .. }
        | sm::StyleValue::NineSlice { .. }
        | sm::StyleValue::ImageSlice { .. }
        | sm::StyleValue::Reflection { .. }
        | sm::StyleValue::TextShadows { .. }
        | sm::StyleValue::BorderSpacing { .. }
        | sm::StyleValue::Position { .. } => None,
    }
}

pub fn condition_holds(condition: Option<&sm::Condition>, env: LayoutEnvironment) -> bool {
    let Some(condition) = condition else {
        return true;
    };
    if condition.interaction.is_some() || condition.expr.is_some() || condition.highlight.is_some()
    {
        return false;
    }
    if let Some(scheme) = &condition.color_scheme {
        let dark = matches!(scheme, sm::ColorScheme::Dark);
        if dark != env.dark {
            return false;
        }
    }
    if let Some(min) = &condition.min_width
        && env.width + f64::EPSILON < value_length_pixels_condition(min, env)
    {
        return false;
    }
    if let Some(max) = &condition.max_width
        && env.width - f64::EPSILON > value_length_pixels_condition(max, env)
    {
        return false;
    }
    true
}

fn value_length_pixels_condition(length: &sm::Length, env: LayoutEnvironment) -> f64 {
    // Media conditions only gate whether a rule applies. An unknown font metric cannot
    // prove a minimum or maximum, so the condition does not hold.
    let whole = LayoutEnvironment {
        viewport_gutter: 0.0,
        ..env.without_zoom()
    };
    length_px(length, whole, env.root_font_size, env.width).unwrap_or(f64::INFINITY)
}

fn resolve_value<'a>(
    value: &'a sm::StyleValue,
    parent: &ComputedStyle,
    property: sm::StyleProperty,
    depth: usize,
) -> Result<Option<sm::StyleValue>, Cow<'a, str>> {
    if depth > 8 {
        return Err("token recursion".into());
    }
    match value {
        sm::StyleValue::Unresolved { reason, .. } => Err(Cow::Borrowed(reason)),
        sm::StyleValue::Token { token, resolved } => {
            if let Some(resolved) = resolved {
                resolve_value(resolved, parent, property, depth + 1)
            } else {
                Err(Cow::Owned(format!("missing token {token}")))
            }
        }
        sm::StyleValue::Keyword { value } if value == "inherit" => {
            if matches!(
                property,
                sm::StyleProperty::Display | sm::StyleProperty::Zoom
            ) && (parent.unresolved_values.contains_key(&property)
                || parent
                    .unresolved
                    .iter()
                    .any(|entry| crate::unresolved_entry_property(entry) == Some(property)))
            {
                return Ok(None);
            }
            let unresolved = parent.unresolved_values.contains_key(&property)
                || parent
                    .unresolved
                    .iter()
                    .any(|entry| crate::unresolved_entry_property(entry) == Some(property));
            if !unresolved && let Some(border) = inherited_border(parent, property) {
                return Ok(Some(border));
            }
            if let Some(inherited) = parent.values.get(&property) {
                return Ok(Some(inherited.clone()));
            }
            match property {
                sm::StyleProperty::Display => {
                    Ok(parent
                        .inherited_display
                        .as_ref()
                        .map(|value| sm::StyleValue::Keyword {
                            value: value.clone(),
                        }))
                }
                sm::StyleProperty::Zoom => Ok(Some(sm::StyleValue::Number { value: 1.0 })),
                _ => Ok(None),
            }
        }
        sm::StyleValue::GridAreas { rows } => {
            sm::grid_template_area_rects(rows)?;
            Ok(Some(value.clone()))
        }
        sm::StyleValue::GridLine { name, index, span } => {
            if !sm::is_valid_grid_line_name(name) {
                return Err("must be a valid CSS grid <custom-ident>".into());
            }
            if let Some(index) = *index {
                if *span {
                    if index < 1 {
                        return Err("named grid span count must be a positive integer".into());
                    }
                } else if index == 0 {
                    return Err("named grid line index must be a non-zero integer".into());
                }
            }
            Ok(Some(value.clone()))
        }
        sm::StyleValue::Tracks { tracks } if !crate::length_sum::tracks_are_sizable(tracks) => {
            Err("a track that adds a percentage and a length is not sized".into())
        }
        sm::StyleValue::Length { .. }
        | sm::StyleValue::Clamp { .. }
        | sm::StyleValue::LengthExpression { .. }
        | sm::StyleValue::Color { .. }
        | sm::StyleValue::Number { .. }
        | sm::StyleValue::Keyword { .. }
        | sm::StyleValue::Tracks { .. }
        | sm::StyleValue::Transforms { .. }
        | sm::StyleValue::FillLayers { .. }
        | sm::StyleValue::Filters { .. }
        | sm::StyleValue::Image { .. }
        | sm::StyleValue::ClipShape { .. }
        | sm::StyleValue::ScrollbarColor { .. }
        | sm::StyleValue::FontFeatures { .. }
        | sm::StyleValue::FontVariationAxes { .. }
        | sm::StyleValue::DashPattern { .. }
        | sm::StyleValue::NineSlice { .. }
        | sm::StyleValue::ImageSlice { .. }
        | sm::StyleValue::Reflection { .. }
        | sm::StyleValue::TextShadows { .. }
        | sm::StyleValue::BorderSpacing { .. }
        | sm::StyleValue::Position { .. } => Ok(Some(value.clone())),
    }
}

// The model and web viewer can express fit-content. The solver only
// accepts length, percentage or auto minima. Keep the limitation on all
// paths, including inline fragments that never get their own layout node.
pub(crate) const FIT_MINIMUM: &str = "minWidth: fit-content requires intrinsic sizing";

pub fn compute_style(
    declarations: &[sm::StyleDeclaration],
    parent: &ComputedStyle,
    env: LayoutEnvironment,
) -> ComputedStyle {
    let mut values = BTreeMap::new();
    for (property, value) in &parent.values {
        if inherited(*property) {
            values.insert(*property, value.clone());
        }
    }
    let mut font_size_evidence = parent.font_size_evidence;
    let mut font_state = FontState::child_of(parent);
    let mut unresolved = Vec::new();
    let mut unresolved_values = BTreeMap::new();
    // An element, unlike the unknown surroundings of a component root, has a value for every
    // property: the initial one when nothing declared another.
    let parent_known = parent.inherited_display.is_some();
    let mut inherits_border = [false; 2];
    for declaration in declarations {
        if !condition_holds(declaration.when.as_ref(), env) {
            continue;
        }
        // The value for all sides inherits side by side.
        let shorthand = match declaration.property {
            sm::StyleProperty::BorderWidth => Some(0),
            sm::StyleProperty::BorderStyle => Some(1),
            _ => None,
        };
        if let Some(index) = shorthand {
            inherits_border[index] = is_inherit(&declaration.value);
            if inherits_border[index] {
                values.remove(&declaration.property);
                continue;
            }
        }
        match resolve_value(&declaration.value, parent, declaration.property, 0) {
            Ok(Some(value)) => {
                unresolved_values.remove(&declaration.property);
                if declaration.property == sm::StyleProperty::FontSize {
                    font_size_evidence = declaration.font_size_evidence;
                    font_state.declared = !is_inherit(&declaration.value);
                }
                values.insert(declaration.property, value);
            }
            Ok(None)
                if parent_known
                    && !inherited(declaration.property)
                    && !parent.unresolved_values.contains_key(&declaration.property)
                    && !parent.unresolved.iter().any(|entry| {
                        crate::unresolved_entry_property(entry) == Some(declaration.property)
                    }) =>
            {
                values.remove(&declaration.property);
                unresolved_values.remove(&declaration.property);
            }
            // A font size that is not known leaves the inherited one with its evidence.
            Ok(None) => {
                if declaration.property.requires_list() {
                    values.remove(&declaration.property);
                    unresolved_values.insert(declaration.property, declaration.value.clone());
                }
                unresolved.push(format!(
                    "{}: no proven inherited value",
                    declaration.property_name()
                ));
            }
            Err(reason) => {
                if declaration.property.requires_list()
                    || matches!(
                        declaration.property,
                        sm::StyleProperty::WordBreak
                            | sm::StyleProperty::GridTemplateAreas
                            | sm::StyleProperty::GridAutoFlow
                            | sm::StyleProperty::GridColumnStart
                            | sm::StyleProperty::GridColumnEnd
                            | sm::StyleProperty::GridRowStart
                            | sm::StyleProperty::GridRowEnd
                    )
                {
                    values.remove(&declaration.property);
                }
                unresolved_values.insert(declaration.property, declaration.value.clone());
                unresolved.push([declaration.property_name(), ": ", reason.as_ref()].concat());
            }
        }
    }
    for (width, line) in BORDER_SIDES {
        for (index, property) in [width, line].into_iter().enumerate() {
            if inherits_border[index]
                && !values.contains_key(&property)
                && let Some(value) = inherited_border(parent, property)
            {
                values.insert(property, value);
            }
        }
    }
    if matches!(values.get(&sm::StyleProperty::MinWidth), Some(sm::StyleValue::Keyword { value }) if value == "fit")
    {
        unresolved.push(FIT_MINIMUM.to_owned());
    }
    let mut font_state = font_state.with_own_container(
        &values,
        unresolved_values.contains_key(&sm::StyleProperty::ContainerType),
    );
    // A block container until the element's display says otherwise.
    font_state.block_rtl_below = matches!(
        values.get(&sm::StyleProperty::WritingDirection),
        Some(sm::StyleValue::Keyword { value }) if value == "rtl"
    );
    ComputedStyle {
        values,
        font_size_evidence,
        unresolved,
        unresolved_values,
        inherited_display: None,
        font_state,
        ruby: None,
    }
}

pub trait PropertyName {
    fn property_name(&self) -> &'static str;
}

impl PropertyName for sm::StyleDeclaration {
    fn property_name(&self) -> &'static str {
        match self.property {
            sm::StyleProperty::Display => "display",
            sm::StyleProperty::Float => "float",
            sm::StyleProperty::Clear => "clear",
            sm::StyleProperty::GridColumnMinimum => "gridColumnMinimum",
            sm::StyleProperty::Order => "order",
            sm::StyleProperty::OverflowX => "overflowX",
            sm::StyleProperty::Direction => "direction",
            sm::StyleProperty::AlignItems => "alignItems",
            sm::StyleProperty::JustifyContent => "justifyContent",
            sm::StyleProperty::Wrap => "wrap",
            sm::StyleProperty::Grow => "grow",
            sm::StyleProperty::Shrink => "shrink",
            sm::StyleProperty::FlexBasis => "flexBasis",
            sm::StyleProperty::RowGap => "rowGap",
            sm::StyleProperty::ColumnGap => "columnGap",
            sm::StyleProperty::ColumnCount => "columnCount",
            sm::StyleProperty::ColumnWidth => "columnWidth",
            sm::StyleProperty::ColumnFill => "columnFill",
            sm::StyleProperty::ColumnSpan => "columnSpan",
            sm::StyleProperty::BreakInside => "breakInside",
            sm::StyleProperty::Gap => "gap",
            sm::StyleProperty::PaddingTop => "paddingTop",
            sm::StyleProperty::PaddingBottom => "paddingBottom",
            sm::StyleProperty::PaddingStart => "paddingStart",
            sm::StyleProperty::PaddingEnd => "paddingEnd",
            sm::StyleProperty::MarginTop => "marginTop",
            sm::StyleProperty::MarginBottom => "marginBottom",
            sm::StyleProperty::MarginStart => "marginStart",
            sm::StyleProperty::MarginEnd => "marginEnd",
            sm::StyleProperty::Width => "width",
            sm::StyleProperty::Height => "height",
            sm::StyleProperty::MinWidth => "minWidth",
            sm::StyleProperty::MaxWidth => "maxWidth",
            sm::StyleProperty::MinHeight => "minHeight",
            sm::StyleProperty::MaxHeight => "maxHeight",
            sm::StyleProperty::AspectRatio => "aspectRatio",
            sm::StyleProperty::Color => "color",
            sm::StyleProperty::Background => "background",
            sm::StyleProperty::BorderColor => "borderColor",
            sm::StyleProperty::Opacity => "opacity",
            sm::StyleProperty::FontFamily => "fontFamily",
            sm::StyleProperty::FontSize => "fontSize",
            sm::StyleProperty::FontWeight => "fontWeight",
            sm::StyleProperty::FontStyle => "fontStyle",
            sm::StyleProperty::LineHeight => "lineHeight",
            sm::StyleProperty::LetterSpacing => "letterSpacing",
            sm::StyleProperty::WordSpacing => "wordSpacing",
            sm::StyleProperty::TextShadow => "textShadow",
            sm::StyleProperty::TextAlign => "textAlign",
            sm::StyleProperty::TextDecorationLine => "textDecorationLine",
            sm::StyleProperty::TextDecorationColor => "textDecorationColor",
            sm::StyleProperty::TextDecorationStyle => "textDecorationStyle",
            sm::StyleProperty::TextDecorationThickness => "textDecorationThickness",
            sm::StyleProperty::TextUnderlineOffset => "textUnderlineOffset",
            sm::StyleProperty::TextUnderlinePosition => "textUnderlinePosition",
            sm::StyleProperty::TextDecorationSkipInk => "textDecorationSkipInk",
            sm::StyleProperty::BorderCollapse => "borderCollapse",
            sm::StyleProperty::CaptionSide => "captionSide",
            sm::StyleProperty::VerticalAlign => "verticalAlign",
            sm::StyleProperty::TextTransform => "textTransform",
            sm::StyleProperty::WhiteSpace => "whiteSpace",
            sm::StyleProperty::WordBreak => "wordBreak",
            sm::StyleProperty::OverflowWrap => "overflowWrap",
            sm::StyleProperty::ListStyleType => "listStyleType",
            sm::StyleProperty::ListStyleImage => "listStyleImage",
            sm::StyleProperty::ListStylePosition => "listStylePosition",
            sm::StyleProperty::BackdropBlur => "backdropBlur",
            sm::StyleProperty::Position => "position",
            sm::StyleProperty::Top => "top",
            sm::StyleProperty::Right => "right",
            sm::StyleProperty::Bottom => "bottom",
            sm::StyleProperty::Left => "left",
            sm::StyleProperty::ZIndex => "zIndex",
            sm::StyleProperty::DotRadius => "dotRadius",
            sm::StyleProperty::DotColor => "dotColor",
            sm::StyleProperty::TileWidth => "tileWidth",
            sm::StyleProperty::TileHeight => "tileHeight",
            sm::StyleProperty::ShadowX => "shadowX",
            sm::StyleProperty::ShadowY => "shadowY",
            sm::StyleProperty::ShadowBlur => "shadowBlur",
            sm::StyleProperty::ShadowSpread => "shadowSpread",
            sm::StyleProperty::ShadowColor => "shadowColor",
            sm::StyleProperty::BoxShadow => "boxShadow",
            sm::StyleProperty::BorderTopLeftRadius => "borderTopLeftRadius",
            sm::StyleProperty::BorderTopRightRadius => "borderTopRightRadius",
            sm::StyleProperty::BorderBottomRightRadius => "borderBottomRightRadius",
            sm::StyleProperty::BorderBottomLeftRadius => "borderBottomLeftRadius",
            sm::StyleProperty::BorderStyle => "borderStyle",
            sm::StyleProperty::BorderTopWidth => "borderTopWidth",
            sm::StyleProperty::BorderTopColor => "borderTopColor",
            sm::StyleProperty::BorderTopStyle => "borderTopStyle",
            sm::StyleProperty::BorderRightWidth => "borderRightWidth",
            sm::StyleProperty::BorderRightColor => "borderRightColor",
            sm::StyleProperty::BorderRightStyle => "borderRightStyle",
            sm::StyleProperty::BorderBottomWidth => "borderBottomWidth",
            sm::StyleProperty::BorderBottomColor => "borderBottomColor",
            sm::StyleProperty::BorderBottomStyle => "borderBottomStyle",
            sm::StyleProperty::BorderLeftWidth => "borderLeftWidth",
            sm::StyleProperty::BorderLeftColor => "borderLeftColor",
            sm::StyleProperty::BorderLeftStyle => "borderLeftStyle",
            sm::StyleProperty::BorderRadius => "borderRadius",
            sm::StyleProperty::BorderWidth => "borderWidth",
            sm::StyleProperty::OverflowY => "overflowY",
            sm::StyleProperty::WritingDirection => "writingDirection",
            sm::StyleProperty::BoxSizing => "boxSizing",
            sm::StyleProperty::GridTemplateColumns => "gridTemplateColumns",
            sm::StyleProperty::GridTemplateRows => "gridTemplateRows",
            sm::StyleProperty::GridTemplateAreas => "gridTemplateAreas",
            sm::StyleProperty::GridAutoFlow => "gridAutoFlow",
            sm::StyleProperty::GridAutoColumns => "gridAutoColumns",
            sm::StyleProperty::GridAutoRows => "gridAutoRows",
            sm::StyleProperty::GridColumnStart => "gridColumnStart",
            sm::StyleProperty::GridColumnEnd => "gridColumnEnd",
            sm::StyleProperty::GridColumnSpan => "gridColumnSpan",
            sm::StyleProperty::GridRowStart => "gridRowStart",
            sm::StyleProperty::GridRowEnd => "gridRowEnd",
            sm::StyleProperty::GridRowSpan => "gridRowSpan",
            sm::StyleProperty::Transform => "transform",
            sm::StyleProperty::TransformOriginX => "transformOriginX",
            sm::StyleProperty::TransformOriginY => "transformOriginY",
            sm::StyleProperty::Isolation => "isolation",
            sm::StyleProperty::FontOpticalSize => "fontOpticalSize",
            sm::StyleProperty::LineSpacing => "lineSpacing",
            sm::StyleProperty::ColorScheme => "colorScheme",
            sm::StyleProperty::JustifyItems => "justifyItems",
            sm::StyleProperty::JustifySelf => "justifySelf",
            sm::StyleProperty::AlignSelf => "alignSelf",
            sm::StyleProperty::AlignContent => "alignContent",
            sm::StyleProperty::FillLayers => "fillLayers",
            sm::StyleProperty::MaskLayers => "maskLayers",
            sm::StyleProperty::Filter => "filter",
            sm::StyleProperty::OffsetPath => "offsetPath",
            sm::StyleProperty::WrapShape => "wrapShape",
            sm::StyleProperty::ImageCrop => "imageCrop",
            sm::StyleProperty::DecorationArea => "decorationArea",
            sm::StyleProperty::ImageSlice => "imageSlice",
            sm::StyleProperty::ForegroundLayers => "foregroundLayers",
            sm::StyleProperty::BoxShape => "boxShape",
            sm::StyleProperty::BackgroundClip => "backgroundClip",
            sm::StyleProperty::Appearance => "appearance",
            sm::StyleProperty::Visibility => "visibility",
            sm::StyleProperty::TabSize => "tabSize",
            sm::StyleProperty::ContainerType => "containerType",
            sm::StyleProperty::MaxLines => "maxLines",
            sm::StyleProperty::BlockEllipsis => "blockEllipsis",
            sm::StyleProperty::TextIndent => "textIndent",
            sm::StyleProperty::LineBreakStrategy => "lineBreakStrategy",
            sm::StyleProperty::FieldSizing => "fieldSizing",
            sm::StyleProperty::Zoom => "zoom",
            sm::StyleProperty::ClipShape => "clipShape",
            sm::StyleProperty::ScrollbarWidth => "scrollbarWidth",
            sm::StyleProperty::ScrollbarColor => "scrollbarColor",
            sm::StyleProperty::ScrollbarGutter => "scrollbarGutter",
            sm::StyleProperty::FontFeatures => "fontFeatures",
            sm::StyleProperty::FontVariationAxes => "fontVariationAxes",
            sm::StyleProperty::FillPaint => "fillPaint",
            sm::StyleProperty::FillOpacity => "fillOpacity",
            sm::StyleProperty::StrokePaint => "strokePaint",
            sm::StyleProperty::StrokeWidth => "strokeWidth",
            sm::StyleProperty::StrokeLineCap => "strokeLineCap",
            sm::StyleProperty::StrokeLineJoin => "strokeLineJoin",
            sm::StyleProperty::StrokeMiterlimit => "strokeMiterlimit",
            sm::StyleProperty::StrokeDashArray => "strokeDashArray",
            sm::StyleProperty::StrokeDashOffset => "strokeDashOffset",
            sm::StyleProperty::StrokeOpacity => "strokeOpacity",
            sm::StyleProperty::TableLayout => "tableLayout",
            sm::StyleProperty::BorderSpacing => "borderSpacing",
            sm::StyleProperty::ReplacedContentFit => "replacedContentFit",
            sm::StyleProperty::ReplacedContentPosition => "replacedContentPosition",
            sm::StyleProperty::InlineTruncation => "inlineTruncation",
            sm::StyleProperty::OutlineColor => "outlineColor",
            sm::StyleProperty::OutlineStyle => "outlineStyle",
            sm::StyleProperty::OutlineWidth => "outlineWidth",
            sm::StyleProperty::OutlineOffset => "outlineOffset",
            sm::StyleProperty::BorderImage => "borderImage",
            sm::StyleProperty::MaskBorder => "maskBorder",
            sm::StyleProperty::Reflection => "reflection",
            dui_core::simple_style_properties!() => {
                self.property.simple().map_or("unknown", |style| style.name)
            }
        }
    }
}

/// The style property an entry of `BoxNode::unresolved` names. Every entry the layout
/// writes starts with the property's model name followed by `:`; an entry that does not
/// name a known property returns `None`, and callers treat it as geometry-affecting.
pub fn unresolved_entry_property(entry: &str) -> Option<sm::StyleProperty> {
    let (name, _) = entry.split_once(':')?;
    serde_json::from_value(serde_json::Value::String(name.trim().to_owned())).ok()
}

/// Whether a value of `property` can change the size or position of any laid-out box,
/// or the visual rectangle a measurement reports. Paint-only properties (colors, fills,
/// shadows, radii, opacity, stacking) return `false`: CSS defines them as painting the
/// box without moving or sizing it. The match is exhaustive so that every new property
/// is classified explicitly.
pub fn property_affects_geometry(property: sm::StyleProperty) -> bool {
    match property {
        sm::StyleProperty::Color
        | sm::StyleProperty::Background
        | sm::StyleProperty::BorderColor
        | sm::StyleProperty::BorderTopColor
        | sm::StyleProperty::BorderRightColor
        | sm::StyleProperty::BorderBottomColor
        | sm::StyleProperty::BorderLeftColor
        | sm::StyleProperty::Opacity
        | sm::StyleProperty::TextDecorationLine
        | sm::StyleProperty::TextDecorationColor
        | sm::StyleProperty::TextDecorationStyle
        | sm::StyleProperty::TextDecorationThickness
        | sm::StyleProperty::TextUnderlineOffset
        | sm::StyleProperty::TextUnderlinePosition
        | sm::StyleProperty::TextDecorationSkipInk
        | sm::StyleProperty::BackdropBlur
        | sm::StyleProperty::ZIndex
        | sm::StyleProperty::DotRadius
        | sm::StyleProperty::DotColor
        | sm::StyleProperty::TileWidth
        | sm::StyleProperty::TileHeight
        | sm::StyleProperty::ShadowX
        | sm::StyleProperty::ShadowY
        | sm::StyleProperty::ShadowBlur
        | sm::StyleProperty::ShadowSpread
        | sm::StyleProperty::ShadowColor
        | sm::StyleProperty::BoxShadow
        | sm::StyleProperty::TextShadow
        | sm::StyleProperty::BorderTopLeftRadius
        | sm::StyleProperty::BorderTopRightRadius
        | sm::StyleProperty::BorderBottomRightRadius
        | sm::StyleProperty::BorderBottomLeftRadius
        | sm::StyleProperty::BorderRadius
        | sm::StyleProperty::Isolation
        | sm::StyleProperty::ColorScheme
        | sm::StyleProperty::ClipShape
        // CSS Scrollbars 1 §2: scrollbar-color only affects scrollbar paint.
        | sm::StyleProperty::ScrollbarColor
        // CSS Basic User Interface 4 §5: outlines are drawn outside the border box and
        // do not affect the size or position of any box.
        | sm::StyleProperty::OutlineColor
        | sm::StyleProperty::OutlineStyle
        | sm::StyleProperty::OutlineWidth
        | sm::StyleProperty::OutlineOffset
        // CSS Backgrounds 3 §6.5: a border image outset extends only the ink overflow.
        | sm::StyleProperty::BorderImage
        // The cut image fills the content box it already has.
        | sm::StyleProperty::ImageSlice
        | sm::StyleProperty::ForegroundLayers
        // CSS Borders 4: the shape changes what is painted, not the box.
        | sm::StyleProperty::BoxShape
        | sm::StyleProperty::FillPaint
        | sm::StyleProperty::FillOpacity
        | sm::StyleProperty::StrokePaint
        | sm::StyleProperty::StrokeWidth
        | sm::StyleProperty::StrokeLineCap
        | sm::StyleProperty::StrokeLineJoin
        | sm::StyleProperty::StrokeMiterlimit
        | sm::StyleProperty::StrokeDashArray
        | sm::StyleProperty::StrokeDashOffset
        | sm::StyleProperty::StrokeOpacity
        | sm::StyleProperty::FillLayers
        // CSS Masking 1 §7: masks hide painted output and never move a box.
        | sm::StyleProperty::MaskLayers
        | sm::StyleProperty::MaskBorder
        // A reflection is drawn beside the box and takes no layout space.
        | sm::StyleProperty::Reflection
        | sm::StyleProperty::BackgroundClip
        | sm::StyleProperty::Visibility
        | sm::StyleProperty::ReplacedContentFit
        | sm::StyleProperty::ReplacedContentPosition
        // CSS Overflow 4 §block-ellipsis: the ellipsis displaces content inside the last
        // line box before the clamp point; it never changes a line count or a box size.
        | sm::StyleProperty::BlockEllipsis
        // CSS Overflow 3 §text-overflow: ellipsing affects only rendering inside a line
        // box; it never changes inline layout, line counts or box sizes.
        | sm::StyleProperty::InlineTruncation => false,
        sm::StyleProperty::Display
        | sm::StyleProperty::MaxLines
        | sm::StyleProperty::ListStyleType
        | sm::StyleProperty::ListStyleImage
        | sm::StyleProperty::ListStylePosition
        | sm::StyleProperty::Float
        | sm::StyleProperty::Clear
        | sm::StyleProperty::GridColumnMinimum
        | sm::StyleProperty::Order
        | sm::StyleProperty::OverflowX
        | sm::StyleProperty::OverflowY
        | sm::StyleProperty::Direction
        | sm::StyleProperty::AlignItems
        | sm::StyleProperty::JustifyContent
        | sm::StyleProperty::Wrap
        | sm::StyleProperty::Grow
        | sm::StyleProperty::Shrink
        | sm::StyleProperty::FlexBasis
        | sm::StyleProperty::RowGap
        | sm::StyleProperty::ColumnGap
        | sm::StyleProperty::ColumnCount
        | sm::StyleProperty::ColumnWidth
        | sm::StyleProperty::ColumnFill
        | sm::StyleProperty::ColumnSpan
        | sm::StyleProperty::BreakInside
        | sm::StyleProperty::Gap
        | sm::StyleProperty::PaddingTop
        | sm::StyleProperty::PaddingBottom
        | sm::StyleProperty::PaddingStart
        | sm::StyleProperty::PaddingEnd
        | sm::StyleProperty::MarginTop
        | sm::StyleProperty::MarginBottom
        | sm::StyleProperty::MarginStart
        | sm::StyleProperty::MarginEnd
        | sm::StyleProperty::Width
        | sm::StyleProperty::Height
        | sm::StyleProperty::MinWidth
        | sm::StyleProperty::MaxWidth
        | sm::StyleProperty::MinHeight
        | sm::StyleProperty::MaxHeight
        | sm::StyleProperty::AspectRatio
        | sm::StyleProperty::FontFamily
        | sm::StyleProperty::FontSize
        | sm::StyleProperty::FontWeight
        | sm::StyleProperty::FontStyle
        | sm::StyleProperty::LineHeight
        | sm::StyleProperty::LetterSpacing
        | sm::StyleProperty::WordSpacing
        | sm::StyleProperty::TextAlign
        | sm::StyleProperty::BorderCollapse
        | sm::StyleProperty::TableLayout
        | sm::StyleProperty::BorderSpacing
        | sm::StyleProperty::CaptionSide
        | sm::StyleProperty::VerticalAlign
        | sm::StyleProperty::TextTransform
        | sm::StyleProperty::WhiteSpace
        | sm::StyleProperty::WordBreak
        | sm::StyleProperty::OverflowWrap
        | sm::StyleProperty::Position
        | sm::StyleProperty::Top
        | sm::StyleProperty::Right
        | sm::StyleProperty::Bottom
        | sm::StyleProperty::Left
        | sm::StyleProperty::BorderStyle
        | sm::StyleProperty::BorderTopWidth
        | sm::StyleProperty::BorderTopStyle
        | sm::StyleProperty::BorderRightWidth
        | sm::StyleProperty::BorderRightStyle
        | sm::StyleProperty::BorderBottomWidth
        | sm::StyleProperty::BorderBottomStyle
        | sm::StyleProperty::BorderLeftWidth
        | sm::StyleProperty::BorderLeftStyle
        | sm::StyleProperty::BorderWidth
        | sm::StyleProperty::WritingDirection
        | sm::StyleProperty::BoxSizing
        | sm::StyleProperty::ContainerType
        | sm::StyleProperty::GridTemplateColumns
        | sm::StyleProperty::GridTemplateRows
        | sm::StyleProperty::GridTemplateAreas
        | sm::StyleProperty::GridAutoFlow
        | sm::StyleProperty::GridAutoColumns
        | sm::StyleProperty::GridAutoRows
        | sm::StyleProperty::GridColumnStart
        | sm::StyleProperty::GridColumnEnd
        | sm::StyleProperty::GridColumnSpan
        | sm::StyleProperty::GridRowStart
        | sm::StyleProperty::GridRowEnd
        | sm::StyleProperty::GridRowSpan
        | sm::StyleProperty::Transform
        // Filter Effects 1 §5: a filter makes the box contain positioned descendants.
        | sm::StyleProperty::Filter
        // CSS Motion Path 1 §2.1: an offset path is a transform.
        | sm::StyleProperty::OffsetPath
        // Retired, but a browser still moves the lines beside such a float.
        | sm::StyleProperty::WrapShape
        // CSS Images 5 §object-view-box: the view box is the image's natural size.
        | sm::StyleProperty::ImageCrop
        // It says where the box paints, which the box tree carries.
        | sm::StyleProperty::DecorationArea
        | sm::StyleProperty::TransformOriginX
        | sm::StyleProperty::TransformOriginY
        | sm::StyleProperty::FontOpticalSize
        | sm::StyleProperty::FontFeatures
        | sm::StyleProperty::FontVariationAxes
        | sm::StyleProperty::LineSpacing
        | sm::StyleProperty::JustifyItems
        | sm::StyleProperty::JustifySelf
        | sm::StyleProperty::AlignSelf
        | sm::StyleProperty::AlignContent
        | sm::StyleProperty::Appearance
        | sm::StyleProperty::TabSize
        | sm::StyleProperty::TextIndent
        | sm::StyleProperty::LineBreakStrategy
        | sm::StyleProperty::FieldSizing
        // CSS Scrollbars 1 §3 and CSS Overflow 3 §5.2: these values can reserve
        // classic-scrollbar gutter space inside a scroll container.
        | sm::StyleProperty::ScrollbarWidth
        | sm::StyleProperty::ScrollbarGutter
        | sm::StyleProperty::Zoom => true,
        dui_core::simple_style_properties!() => {
            property.simple().is_none_or(|style| style.affects_geometry)
        }
    }
}

#[cfg(test)]
mod geometry_tests {
    use super::*;

    #[test]
    fn unresolved_entries_name_their_property() {
        let declaration = sm::StyleDeclaration {
            important: None,
            property: sm::StyleProperty::BorderTopColor,
            value: sm::StyleValue::Unresolved {
                text: "red".into(),
                reason: "stylesheet missing: 색상".into(),
                refinement: None,
            },
            when: None,
            provenance: None,
            cascade: None,
            font_size_evidence: None,
            from: sm::StyleSource {
                syntax: sm::StyleSyntax::Inline,
                text: "border-top-color: red".to_owned(),
                location: sm::Location {
                    file: "a.css".to_owned(),
                    line: 1,
                    column: 1,
                    start: 0,
                    end: 0,
                },
            },
        };
        let env = LayoutEnvironment {
            width: 390.0,
            height: 844.0,
            viewport_gutter: 0.0,
            root_font_size: 16.0,
            font_scale: 1.0,
            zoom: 1.0,
            dark: false,
            font: FontUnitMetrics::default(),
        };
        let token = sm::StyleDeclaration {
            property: sm::StyleProperty::PaddingStart,
            value: sm::StyleValue::Token {
                token: "inset".into(),
                resolved: None,
            },
            ..declaration.clone()
        };
        let style = compute_style(&[declaration, token], &ComputedStyle::default(), env);
        assert_eq!(
            style.unresolved,
            [
                "borderTopColor: stylesheet missing: 색상",
                "paddingStart: missing token inset"
            ]
        );
        assert_eq!(
            unresolved_entry_property(&style.unresolved[0]),
            Some(sm::StyleProperty::BorderTopColor)
        );
        let serde_name = serde_json::to_string(&sm::StyleProperty::PaddingStart)
            .unwrap_or_default()
            .trim_matches('"')
            .to_owned();
        assert_eq!(
            unresolved_entry_property(&format!("{serde_name}: font metric ch is unknown")),
            Some(sm::StyleProperty::PaddingStart)
        );
        assert_eq!(unresolved_entry_property("not a property: x"), None);
        assert_eq!(unresolved_entry_property("no separator"), None);
    }

    #[test]
    fn paint_only_properties_do_not_affect_geometry() {
        assert!(!property_affects_geometry(sm::StyleProperty::BorderColor));
        assert!(!property_affects_geometry(sm::StyleProperty::Background));
        for property in [
            sm::StyleProperty::TextDecorationColor,
            sm::StyleProperty::TextDecorationStyle,
            sm::StyleProperty::TextDecorationThickness,
            sm::StyleProperty::TextUnderlineOffset,
            sm::StyleProperty::TextUnderlinePosition,
            sm::StyleProperty::TextDecorationSkipInk,
        ] {
            assert!(!property_affects_geometry(property), "{property:?}");
        }
        assert!(inherited(sm::StyleProperty::TextUnderlineOffset));
        assert!(inherited(sm::StyleProperty::TextUnderlinePosition));
        assert!(inherited(sm::StyleProperty::TextDecorationSkipInk));
        assert!(!inherited(sm::StyleProperty::TextDecorationColor));
        assert!(!inherited(sm::StyleProperty::TextDecorationStyle));
        assert!(!inherited(sm::StyleProperty::TextDecorationThickness));
        assert!(property_affects_geometry(sm::StyleProperty::Display));
        assert!(property_affects_geometry(sm::StyleProperty::BorderTopWidth));
        assert!(property_affects_geometry(sm::StyleProperty::Transform));
    }
}
