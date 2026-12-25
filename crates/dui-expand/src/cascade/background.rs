//! Inline background longhands composed with the stylesheet's.
//!
//! An inline block that declares layer longhands such as `background-size` but no image
//! still sizes the stylesheet's image layers (CSS Backgrounds 3 §3), and no inline
//! declaration, the `background` shorthand included, resets `background-blend-mode`
//! (Compositing and Blending 1 §3.2): an inline background that does not declare a blend
//! mode keeps the stylesheet's.
//!
//! The other way around, an inline `background-image` alone leaves the size, the position,
//! the repetition and the areas to the stylesheet.
use super::element_ctx::ElementCascadeCtx;
use super::evidence::Decision;
use super::fill::{apply_sheet_geometry, raw_fill_geometry_decision};
use super::fill_geometry::FillGeometry;
use super::value_text::style_value_css_text;
use dui_core::source_model as sm;

/// Applies one cascaded longhand value to the layers. `None` means the value is outside
/// the modeled grammar.
fn apply(
    geometry: FillGeometry,
    layers: &mut [sm::FillLayer],
    value: &sm::StyleValue,
) -> Option<()> {
    match value {
        sm::StyleValue::FillLayers { layers: from } if from.is_empty() => {
            geometry.apply(layers, geometry.initial())
        }
        sm::StyleValue::FillLayers { layers: from } => {
            geometry.copy(layers, from);
            Some(())
        }
        sm::StyleValue::Unresolved { text, .. } => geometry.apply(layers, text),
        other => style_value_css_text(other).and_then(|text| geometry.apply(layers, &text)),
    }
}

fn unresolved(text: String, reason: String) -> sm::StyleValue {
    sm::StyleValue::Unresolved {
        text,
        reason,
        refinement: None,
    }
}

/// The inline longhands `text` (`name: value; …`) over the stylesheet's layers `sheet`.
pub(super) fn compose_inline(text: &str, sheet: Decision) -> sm::StyleValue {
    let mut layers = match sheet {
        // Without an image the longhands size nothing.
        Decision::Absent => return sm::StyleValue::FillLayers { layers: Vec::new() },
        Decision::Winner {
            value: sm::StyleValue::FillLayers { layers },
            ..
        } => layers,
        Decision::Winner { .. } | Decision::Unresolved { .. } => {
            return unresolved(
                text.to_owned(),
                "the stylesheet background layers the inline longhands apply to are not known"
                    .into(),
            );
        }
    };
    for part in text.split(';') {
        let Some((name, value)) = part.split_once(':') else {
            continue;
        };
        let (name, value) = (name.trim(), value.trim());
        let Some(geometry) = FillGeometry::ALL
            .into_iter()
            .find(|geometry| geometry.css_property() == name)
        else {
            continue;
        };
        if geometry.apply(&mut layers, value).is_none() {
            return unresolved(
                format!("{name}: {value}"),
                format!("{name} requires unsupported layered-fill evaluation"),
            );
        }
    }
    sm::StyleValue::FillLayers { layers }
}

/// The geometry that the inline block of `declaration` does not write. Its layers get the
/// initial values, which stand unless the stylesheet has others.
pub(super) fn take_undeclared(declaration: &mut sm::StyleDeclaration) -> Vec<FillGeometry> {
    let sm::StyleValue::FillLayers { layers } = &mut declaration.value else {
        return Vec::new();
    };
    let undeclared: Vec<_> = FillGeometry::ALL
        .into_iter()
        .filter(|geometry| layers.iter().any(|layer| !geometry.is_declared(layer)))
        .collect();
    for geometry in &undeclared {
        // Every initial value is in the grammar.
        let _ = geometry.apply(layers, geometry.initial());
    }
    undeclared
}

/// Without a stylesheet the initial values are what an inline background leaves open.
pub(super) fn settle_without_sheets(element: &mut sm::Element) {
    for declaration in &mut element.style {
        if declaration.property == sm::StyleProperty::FillLayers
            && declaration.from.syntax == sm::StyleSyntax::Inline
        {
            take_undeclared(declaration);
        }
    }
}

/// Gives inline layers the stylesheet's values of the geometry and the blend mode they do not
/// declare. The error is the text, where it is a declaration's own, and the reason of a value
/// that is not known.
pub(super) fn keep_sheet_values(
    layers: &mut [sm::FillLayer],
    undeclared: Vec<FillGeometry>,
    ctx: ElementCascadeCtx<'_>,
) -> Result<(), (Option<String>, String)> {
    apply_sheet_geometry(layers, undeclared, ctx).map_err(|(text, reason)| (Some(text), reason))?;
    keep_sheet_blend_mode(layers, ctx).ok_or_else(|| {
        let reason = "the stylesheet background-blend-mode cannot be applied to the inline background layers";
        (None, reason.to_owned())
    })
}

/// Gives inline layers that declare no blend mode the stylesheet's
/// `background-blend-mode`. `None` when that value cannot be applied.
fn keep_sheet_blend_mode(layers: &mut [sm::FillLayer], ctx: ElementCascadeCtx<'_>) -> Option<()> {
    if layers.iter().any(|layer| layer.blend_mode.is_some()) {
        return Some(());
    }
    let geometry = FillGeometry::BlendMode;
    match raw_fill_geometry_decision(geometry, ctx) {
        Decision::Absent => Some(()),
        Decision::Unresolved { .. } => None,
        Decision::Winner { value, .. } => apply(geometry, layers, &value),
    }
}
