//! Replaces a declaration's `var()` references and reads the result with the property's grammar.

use super::calc::parse_calc_length_viewport;
use super::candidates::Candidates;
use super::custom_properties::{Substitution, find_var_call, substitute_vars};
use super::element_ctx::ElementCascadeCtx;
use super::evidence::Decision;
use super::fill_geometry::FillGeometry;
use super::line_widths::{border_width_keyword_value, outline_width_keyword_value};
use super::property_names::is_border_image_part;
use super::rule_lookup::{exact_rule_ids, singleton_cached};
use super::shadow::{
    declaration_value_without_importance, parse_backdrop_blur_text, parse_box_shadow_text,
    typed_math_substitution,
};
use super::substituted_value::{
    css_token_stream_empty, decomposed_shorthand_value, invalid_substitution_value,
    normalize_font_family_list, parse_substituted_value,
};
use super::value_text::{css_wide_keyword_name, raw_text};
use crate::options::Viewport;
use dui_core::source_model as sm;
use dui_core::source_model::accepts_style_value;
use std::collections::BTreeSet;

impl ElementCascadeCtx<'_> {
    pub(super) fn resolve_custom_properties(
        self,
        decision: Decision,
        property: sm::StyleProperty,
        css_properties: &BTreeSet<String>,
    ) -> Decision {
        let Decision::Winner {
            value: sm::StyleValue::Unresolved { text, reason, .. },
            from,
            declaration_css_property,
            ..
        } = &decision
        else {
            return decision;
        };
        if !text.to_ascii_lowercase().contains("var(") {
            return decision;
        }
        let declaration = SubstitutedDeclaration {
            property,
            css_properties,
            css_property: declaration_css_property,
            from,
            viewport: self.viewport,
            pending_shorthand: reason
                == "CSS custom property substitution is required before shorthand decomposition",
        };
        let value = match substitute_vars(text, self, &mut BTreeSet::new(), 0) {
            Substitution::Unknown => return decision,
            Substitution::Invalid if declaration.perspective_origin() => Some(origin_reset()),
            Substitution::Invalid if declaration.scroll_inset() => Some(scroll_reset()),
            Substitution::Invalid => (property == sm::StyleProperty::MaskLayers)
                .then(|| invalid_mask_geometry(css_properties))
                .flatten(),
            // `!important` is declaration metadata, not part of the declaration value
            // (CSS Cascading 5 §4.3). Extraction can retain it in opaque shorthand text;
            // remove a trailing flag before substitution-time parsing.
            Substitution::Value {
                text, exact_typed, ..
            } => declaration.value(declaration_value_without_importance(&text), exact_typed),
        };
        match value {
            Some(value) => decision.with_value(value),
            None => Decision::Absent,
        }
    }
}

/// The colour of one or more border sides, named by the page's or the text's directions.
fn is_border_color(css_property: &str) -> bool {
    css_property.starts_with("border-") && css_property.ends_with("-color")
}

/// A winning declaration whose text has its `var()` references replaced.
struct SubstitutedDeclaration<'a> {
    /// The model property the decision is for.
    property: sm::StyleProperty,
    /// The CSS properties that write it.
    css_properties: &'a BTreeSet<String>,
    /// The property the winning declaration names.
    css_property: &'a str,
    from: &'a sm::StyleSource,
    viewport: Option<Viewport>,
    /// The declaration is a shorthand that substitution kept from being split.
    pending_shorthand: bool,
}

/// A scroll inset is not inherited. A computed-invalid shorthand resets
/// both sides even if one of its tokens was a perfectly good length.
fn scroll_reset() -> sm::StyleValue {
    sm::StyleValue::Keyword {
        value: "unset".into(),
    }
}

impl SubstitutedDeclaration<'_> {
    fn scroll_inset(&self) -> bool {
        self.css_property.starts_with("scroll-margin")
            || self.css_property.starts_with("scroll-padding")
    }

    fn perspective_origin(&self) -> bool {
        matches!(
            self.property,
            sm::StyleProperty::PerspectiveOriginX | sm::StyleProperty::PerspectiveOriginY
        )
    }

    /// The value `text` gives the property; `None` when it cannot hold such a value.
    fn value(&self, text: &str, exact_typed: Option<sm::StyleValue>) -> Option<sm::StyleValue> {
        let property = self.property;
        if property == sm::StyleProperty::MaskLayers
            && let Some(value) = substituted_mask(self.css_property, text, self.css_properties)
        {
            return Some(value);
        }
        if self.is_layer_aligned() {
            return Some(unresolved(
                text,
                "Cannot determine style value locally from built CSS",
            ));
        }
        if self.perspective_origin()
            && (css_token_stream_empty(text)
                || dui_css::grammar::invalid_at_parse_time(self.css_property, text))
        {
            return Some(origin_reset());
        }
        if self.scroll_inset()
            && (css_token_stream_empty(text)
                || dui_css::grammar::invalid_at_parse_time(self.css_property, text))
        {
            return Some(scroll_reset());
        }
        if css_token_stream_empty(text) {
            return Some(invalid_substitution_value(property).unwrap_or_else(|| {
                unresolved(
                    text,
                    "CSS custom property substitution makes the declaration invalid at computed-value time",
                )
            }));
        }
        // A substituted reflection without the declared shape is invalid at
        // computed-value time and computes to the initial `none`.
        if property == sm::StyleProperty::Reflection && dui_css::reflection::invalid(text) {
            return Some(sm::StyleValue::Keyword {
                value: "none".into(),
            });
        }
        let Some(typed) = self.typed(text, exact_typed) else {
            let reason = typed_math_substitution(self.css_property, text).and_then(Result::err);
            return Some(unresolved(
                text,
                reason.as_deref().unwrap_or(
                    "CSS value after custom-property substitution requires unsupported evaluation",
                ),
            ));
        };
        if self.holds(&typed) {
            return Some(typed);
        }
        matches!(
            property,
            sm::StyleProperty::Display | sm::StyleProperty::Zoom
        )
        .then(|| {
            let css_property = self.css_property;
            unresolved(
                text,
                &format!("Unsupported {css_property} value after custom-property substitution"),
            )
        })
    }

    /// A layer-aligned longhand keeps its text: the fill layers apply it per layer,
    /// and one substituted keyword such as `screen` is no fill layer value.
    fn is_layer_aligned(&self) -> bool {
        self.css_property == "background-size"
            || self.property == sm::StyleProperty::FillLayers
                && FillGeometry::ALL
                    .iter()
                    .any(|geometry| geometry.css_property() == self.css_property)
    }

    fn typed(&self, text: &str, exact_typed: Option<sm::StyleValue>) -> Option<sm::StyleValue> {
        if self.pending_shorthand {
            return Some(
                decomposed_shorthand_value(
                    self.css_property,
                    text,
                    self.css_properties,
                    self.from,
                    self.viewport,
                )
                .unwrap_or_else(|| unresolved(text, "Cannot decompose CSS shorthand locally")),
            );
        }
        // A custom property's scalar value must still match the consuming grammar.
        // A single length becomes a one-track implicit pattern, a bare identifier
        // can name a color without being one in other contexts, and display/zoom
        // preserve canonicalization and unsupported-value errors rather than
        // dropping the declaration.
        if matches!(
            self.css_property,
            "display"
                | "-webkit-perspective-origin-x"
                | "-webkit-perspective-origin-y"
                | "white-space"
                | "zoom"
                | "grid-auto-flow"
                | "grid-auto-columns"
                | "grid-auto-rows"
                | "color"
                | "background-color"
                | "border-image-slice"
                | "border-image-width"
                | "border-image-outset"
                | "border-image-repeat"
        ) || is_border_color(self.css_property)
        {
            return Some(dui_css::cascade::typed_value(self.css_property, text));
        }
        self.fitting_parse(text, exact_typed)
    }

    /// A parse must fit the consuming grammar before it can win. Scalar-shaped first parses
    /// of a compound value (such as a border-spacing pair) fall through to the property-aware
    /// parser instead of dropping the substituted declaration. When none fits, the first one
    /// stays, so that the caller can tell a wrong value from an unread one.
    fn fitting_parse(
        &self,
        text: &str,
        exact_typed: Option<sm::StyleValue>,
    ) -> Option<sm::StyleValue> {
        let property = self.property;
        let resolved = |value: &sm::StyleValue| !matches!(value, sm::StyleValue::Unresolved { .. });
        let mut parses = [
            exact_typed.filter(resolved),
            (property == sm::StyleProperty::FontFamily)
                .then(|| normalize_font_family_list(text))
                .flatten()
                .map(|value| sm::StyleValue::Keyword { value }),
            parse_calc_length_viewport(text, self.viewport),
            typed_math_substitution(self.css_property, text).and_then(Result::ok),
            dui_css::declaration(self.css_property, text)
                .map(|(_, value)| value)
                .filter(resolved),
            parse_substituted_value(text, self.viewport),
            (property == sm::StyleProperty::BoxShadow)
                .then(|| parse_box_shadow_text(text))
                .flatten(),
            (property == sm::StyleProperty::BackdropBlur)
                .then(|| parse_backdrop_blur_text(text, self.viewport))
                .flatten(),
        ]
        .into_iter()
        .flatten();
        let first = parses.next()?;
        if self.fits_grammar(&first) {
            return Some(first);
        }
        Some(
            parses
                .find(|value| self.fits_grammar(value))
                .unwrap_or(first),
        )
    }

    fn fits_grammar(&self, value: &sm::StyleValue) -> bool {
        accepts_style_value(self.property, value)
            || border_width_keyword_value(self.property, value)
            || self.reads_fill_layers(value)
    }

    /// The scalars of a single generated image are derived from its fill layers later.
    fn reads_fill_layers(&self, value: &sm::StyleValue) -> bool {
        matches!(
            self.property,
            sm::StyleProperty::DotRadius
                | sm::StyleProperty::DotColor
                | sm::StyleProperty::TileWidth
                | sm::StyleProperty::TileHeight
        ) && matches!(value, sm::StyleValue::FillLayers { .. })
    }

    /// Whether the property, or the later step that reads this declaration, takes the value.
    fn holds(&self, typed: &sm::StyleValue) -> bool {
        let property = self.property;
        let display_or_zoom_passthrough = matches!(
            property,
            sm::StyleProperty::Display | sm::StyleProperty::Zoom
        ) && (css_wide_keyword_name(typed).is_some()
            || matches!(typed, sm::StyleValue::Unresolved { .. }));
        // A border-image or mask-box-image part is checked when it is written
        // into the source winner.
        let border_image_part = property == sm::StyleProperty::BorderImage
            && self
                .css_properties
                .iter()
                .any(|name| is_border_image_part(name))
            || property == sm::StyleProperty::MaskBorder
                && self.css_properties.iter().any(|name| {
                    dui_css::mask_border::longhand(name) && name != "-webkit-mask-box-image-source"
                });
        self.fits_grammar(typed)
            || outline_width_keyword_value(property, typed)
            || display_or_zoom_passthrough
            || border_image_part
    }
}

fn unresolved(text: &str, reason: &str) -> sm::StyleValue {
    sm::StyleValue::Unresolved {
        text: text.to_owned(),
        reason: reason.to_owned(),
        refinement: None,
    }
}

/// The winning value text of a property on this element, with `var()` substituted. `None`
/// when nothing declares it.
pub(super) fn property_text(
    ctx: ElementCascadeCtx<'_>,
    property: &str,
) -> Result<Option<String>, String> {
    let rule_ids = exact_rule_ids(ctx.table, ctx.tree.table_identity, property);
    if rule_ids.is_empty() {
        return Ok(None);
    }
    let decision = ctx.decide_simple(Candidates::interned(&rule_ids, &singleton_cached(property)));
    let unproven = || format!("the {property} value is not proven");
    let value = match decision {
        Decision::Absent => return Ok(None),
        Decision::Unresolved { reason, .. } => return Err(reason),
        Decision::Winner { value, .. } => value,
    };
    let raw = raw_text(&value).ok_or_else(unproven)?;
    if find_var_call(raw).is_none() {
        return Ok(Some(raw.to_owned()));
    }
    match substitute_vars(raw, ctx, &mut BTreeSet::new(), 0) {
        Substitution::Value { text, .. } => Ok(Some(text)),
        Substitution::Invalid => Ok(Some("unset".to_owned())),
        Substitution::Unknown => Err(unproven()),
    }
}

fn origin_reset() -> sm::StyleValue {
    sm::StyleValue::Length {
        value: 50.0,
        unit: sm::LengthUnit::Percent,
    }
}

/// The one mask longhand a decision is about.
fn decided_longhand(css_properties: &BTreeSet<String>) -> Option<&str> {
    if css_properties.contains("mask-image") {
        return Some("mask-image");
    }
    if let Some(axis) = dui_css::mask::POSITION_AXES
        .into_iter()
        .find(|axis| css_properties.contains(*axis))
    {
        return Some(axis);
    }
    let mut names = css_properties.iter();
    let only = names.next()?;
    names.next().is_none().then_some(only.as_str())
}

/// A mask longhand after `var()` substitution. Geometry longhands keep their text, which
/// `compose_decision` reads once the layer count is known; a substituted `mask` shorthand
/// is split into its longhands first. `None` leaves the value to the general path.
fn substituted_mask(
    declaration_css_property: &str,
    text: &str,
    css_properties: &BTreeSet<String>,
) -> Option<sm::StyleValue> {
    let target = decided_longhand(css_properties)?;
    if !dui_css::mask::inputs().any(|name| name == target) {
        return None;
    }
    if dui_css::mask::POSITION_AXES.contains(&target)
        && declaration_css_property == target
        && (css_token_stream_empty(text) || dui_css::grammar::invalid_at_parse_time(target, text))
    {
        return invalid_mask_geometry(css_properties);
    }
    let longhand = if declaration_css_property == "mask" {
        let Some(longhands) = dui_css::mask::shorthand_longhands(text) else {
            return Some(unresolved(
                text,
                "the mask shorthand after custom-property substitution is outside the modeled grammar",
            ));
        };
        longhands
            .into_iter()
            .find(|(name, _)| *name == target)
            .map(|(_, value)| value)?
    } else if declaration_css_property == target {
        text.to_owned()
    } else {
        return None;
    };
    if target == "mask-image" {
        return Some(match dui_css::mask::parse_images(&longhand) {
            Some(layers) => sm::StyleValue::FillLayers { layers },
            None => unresolved(&longhand, "mask-image value is outside the modeled grammar"),
        });
    }
    Some(unresolved(
        &longhand,
        "mask geometry is applied once the mask layers are known",
    ))
}

/// A mask geometry longhand whose substitution failed computes to its initial value
/// (CSS Variables 1 §3.1). The image list keeps the general handling.
fn invalid_mask_geometry(css_properties: &BTreeSet<String>) -> Option<sm::StyleValue> {
    let target = decided_longhand(css_properties)?;
    (target != "mask-image" && dui_css::mask::inputs().any(|name| name == target)).then(|| {
        sm::StyleValue::Keyword {
            value: "initial".to_owned(),
        }
    })
}
