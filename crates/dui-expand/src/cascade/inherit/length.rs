//! Lengths computed where they are declared, before a child inherits them.

use super::font_state::{FontInheritanceEnv, FontSizeState};
use crate::cascade::border_image;
use crate::cascade::property_names::inherited_property_css;
use crate::options::Viewport;
use dui_core::source_model as sm;

/// Units whose computed value depends on the element's own font metrics. A declared value in
/// one of these units must be computed to an absolute length before it is inherited, or each
/// descendant would apply the factor again (CSS Cascade 5 §7.2: inheritance passes the
/// computed value). `rem` and `rlh` refer to the root and resolve identically on every
/// element, so inheriting them as declared does not compound.
pub(super) fn length_unit_compounds_on_inheritance(unit: sm::LengthUnit) -> bool {
    matches!(
        unit,
        sm::LengthUnit::Em
            | sm::LengthUnit::Percent
            | sm::LengthUnit::Ch
            | sm::LengthUnit::Ex
            | sm::LengthUnit::Cap
            | sm::LengthUnit::Ic
            | sm::LengthUnit::Lh
    )
}

pub(in crate::cascade) fn container_unit(unit: sm::LengthUnit) -> bool {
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

/// What the lengths of one property resolve against on the element that declares them.
#[derive(Clone, Copy)]
pub(super) struct LengthReference {
    pub(super) property: sm::StyleProperty,
    pub(super) font_size: Option<FontSizeState>,
    pub(super) root_font_size: Option<FontSizeState>,
    pub(super) viewport: Option<Viewport>,
}

impl LengthReference {
    pub(super) fn new(
        property: sm::StyleProperty,
        font_size: Option<FontSizeState>,
        env: FontInheritanceEnv,
    ) -> Self {
        Self {
            property,
            font_size,
            root_font_size: env.root_font_size,
            viewport: env.viewport,
        }
    }

    pub(super) fn css_name(&self) -> &'static str {
        inherited_property_css(self.property).unwrap_or("property")
    }

    fn font(&self) -> Result<FontSizeState, String> {
        self.font_size.ok_or_else(|| {
            let subject = if self.property == sm::StyleProperty::FontSize {
                "parent font size"
            } else {
                "element font size"
            };
            format!(
                "Cannot resolve inherited {} because the {subject} is unresolved",
                self.css_name()
            )
        })
    }

    /// The font size a percentage counts from. CSS Inline 3 resolves a percentage
    /// line-height against the computed size; every other property here takes the
    /// unclamped one.
    pub(super) fn percentage_base(&self, font: FontSizeState) -> f64 {
        if self.property == sm::StyleProperty::LineHeight {
            font.computed
        } else {
            font.specified
        }
    }

    /// `length` in pixels. `None` when it depends on something unknown here that is the same
    /// for every descendant.
    pub(super) fn px(&self, length: &sm::Length) -> Result<Option<f64>, String> {
        use sm::LengthUnit as U;
        let amount = length.value;
        let height = self.viewport.and_then(|viewport| viewport.height);
        let edges = self.viewport.map(|viewport| viewport.width).zip(height);
        let px = match length.unit {
            U::Px | U::Dp => Some(amount),
            U::Pt => Some(amount * 96.0 / 72.0),
            U::Em => Some(amount * self.font()?.specified),
            U::Percent => Some(amount * self.percentage_base(self.font()?) / 100.0),
            U::Rem => self.root_font_size.map(|root| amount * root.specified),
            U::Ch | U::Ex | U::Cap | U::Ic | U::Lh => {
                return Err(format!(
                    "Cannot resolve inherited {} because the font-relative unit requires layout font metrics",
                    self.css_name()
                ));
            }
            U::Vw | U::Svw | U::Lvw | U::Dvw => {
                (self.viewport).map(|viewport| amount * viewport.width / 100.0)
            }
            U::Vh | U::Svh | U::Lvh | U::Dvh => height.map(|height| amount * height / 100.0),
            U::Vmin => edges.map(|(width, height)| amount * width.min(height) / 100.0),
            U::Vmax => edges.map(|(width, height)| amount * width.max(height) / 100.0),
            U::Rlh
            | U::Rex
            | U::Rch
            | U::Rcap
            | U::Ric
            | U::Sp
            | U::Cqw
            | U::Cqh
            | U::Cqi
            | U::Cqb
            | U::Cqmin
            | U::Cqmax => None,
        };
        Ok(px.map(|px| if px == 0.0 { 0.0 } else { px }))
    }

    /// `length` as a descendant inherits it: in pixels when it counts from this element's
    /// font, else as declared. `None` when its pixels are unknown.
    pub(super) fn inherited(&self, length: &sm::Length) -> Result<Option<sm::Length>, String> {
        let px = self.px(length)?.filter(|px| px.is_finite());
        Ok(px.map(|px| {
            if length_unit_compounds_on_inheritance(length.unit) {
                sm::Length {
                    value: px,
                    unit: sm::LengthUnit::Px,
                }
            } else {
                length.clone()
            }
        }))
    }
}

/// Inherited properties whose computed value is an absolute length even when declared in
/// font-relative units (CSS Fonts 4, CSS Inline 3 `line-height`, CSS Text 3 `letter-spacing`
/// and `tab-size`).
pub(super) fn inherits_font_relative_length(property: sm::StyleProperty) -> bool {
    if let Some(style) = property.simple() {
        return style.inherited && matches!(style.value, sm::SimpleValue::Length { .. });
    }
    matches!(
        property,
        sm::StyleProperty::FontSize
            | sm::StyleProperty::LineHeight
            | sm::StyleProperty::LetterSpacing
            | sm::StyleProperty::WordSpacing
            | sm::StyleProperty::TextShadow
            | sm::StyleProperty::TabSize
            | sm::StyleProperty::TextIndent
            | sm::StyleProperty::TextUnderlineOffset
            | sm::StyleProperty::StrokeWidth
            | sm::StyleProperty::StrokeDashOffset
            | sm::StyleProperty::StrokeDashArray
            // CSS 2.1 §17.6.1: the computed value is two absolute lengths.
            | sm::StyleProperty::BorderSpacing
    )
}

pub(super) fn is_box_length(property: sm::StyleProperty) -> bool {
    use sm::StyleProperty as P;
    matches!(
        property,
        P::Width
            | P::Height
            | P::MarginStart
            | P::MarginEnd
            | P::MarginTop
            | P::MarginBottom
            | P::PaddingStart
            | P::PaddingEnd
            | P::PaddingTop
            | P::PaddingBottom
    )
}

/// Whether passing `value` on as declared would make a descendant resolve it against its own
/// font metrics instead of the declaring element's.
pub(super) fn value_compounds_on_inheritance(
    property: sm::StyleProperty,
    value: &sm::StyleValue,
    depth: usize,
) -> bool {
    if depth > 8 {
        // An unbounded token chain proves nothing about its unit.
        return true;
    }
    if property != sm::StyleProperty::TextDecorationThickness
        && !inherits_font_relative_length(property)
        && !is_box_length(property)
    {
        return false;
    }
    // Percentages on box dimensions and spacing stay percentages at computed-value
    // time, unlike font-relative dimensions that depend on the parent.
    let percent_stays_symbolic = is_box_length(property)
        || matches!(
            property,
            sm::StyleProperty::TextIndent
                | sm::StyleProperty::LetterSpacing
                | sm::StyleProperty::WordSpacing
                | sm::StyleProperty::TextDecorationThickness
                | sm::StyleProperty::TextUnderlineOffset
                | sm::StyleProperty::StrokeWidth
                | sm::StyleProperty::StrokeDashOffset
                | sm::StyleProperty::StrokeDashArray
        );
    let compounds = |unit| {
        length_unit_compounds_on_inheritance(unit)
            && (unit != sm::LengthUnit::Percent || !percent_stays_symbolic)
    };
    match value {
        sm::StyleValue::Token { resolved, .. } => resolved
            .as_deref()
            .is_some_and(|inner| value_compounds_on_inheritance(property, inner, depth + 1)),
        sm::StyleValue::Length { unit, .. } => compounds(*unit),
        sm::StyleValue::Clamp {
            min,
            preferred,
            max,
        } => [min.unit, preferred.unit, max.unit]
            .into_iter()
            .any(compounds),
        sm::StyleValue::TextShadows { layers } => layers.iter().any(|layer| {
            [&layer.x, &layer.y, &layer.blur]
                .into_iter()
                .flat_map(sm::LengthSum::terms)
                .any(|length| compounds(length.unit))
        }),
        sm::StyleValue::DashPattern { dashes } => dashes
            .iter()
            .flat_map(sm::LengthSum::terms)
            .any(|dash| compounds(dash.unit)),
        sm::StyleValue::NineSlice { .. } => border_image::font_relative(value, compounds),
        sm::StyleValue::ImageSlice { .. } => false,
        sm::StyleValue::Reflection { .. } => {
            border_image::reflection_font_relative(value, compounds)
        }
        sm::StyleValue::LengthExpression { expression } => {
            let mut compounds_on_inheritance = false;
            expression.dimensions(&mut |_, unit| {
                compounds_on_inheritance |= compounds(unit);
            });
            compounds_on_inheritance
        }
        sm::StyleValue::BorderSpacing {
            horizontal,
            vertical,
        } => {
            let mut compounds_on_inheritance = false;
            for expression in [horizontal, vertical] {
                expression.dimensions(&mut |_, unit| {
                    compounds_on_inheritance |= compounds(unit);
                });
            }
            compounds_on_inheritance
        }
        sm::StyleValue::Number { .. }
        | sm::StyleValue::Keyword { .. }
        | sm::StyleValue::Color { .. }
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
        | sm::StyleValue::Position { .. }
        | sm::StyleValue::Unresolved { .. } => false,
    }
}
