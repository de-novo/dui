//! Inline background longhands composed with the stylesheet's.
//!
//! An inline block that declares layer longhands such as `background-size` but no image
//! still sizes the stylesheet's image layers (CSS Backgrounds 3 §3), and no inline
//! declaration, the `background` shorthand included, resets `background-blend-mode`
//! (Compositing and Blending 1 §3.2): an inline background that does not declare a blend
//! mode keeps the stylesheet's.
use super::element_tree::ElementTree;
use super::evidence::Decision;
use super::fill::raw_fill_geometry_decision;
use super::fill_geometry::FillGeometry;
use super::value_text::style_value_css_text;
use crate::options::Viewport;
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

/// Gives inline layers that declare no blend mode the stylesheet's
/// `background-blend-mode`. `None` when that value cannot be applied.
pub(super) fn keep_sheet_blend_mode(
    layers: &mut [sm::FillLayer],
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    element: usize,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> Option<()> {
    if layers.iter().any(|layer| layer.blend_mode.is_some()) {
        return Some(());
    }
    let geometry = FillGeometry::BlendMode;
    match raw_fill_geometry_decision(geometry, table, tree, element, viewport, color_scheme) {
        Decision::Absent => Some(()),
        Decision::Unresolved { .. } => None,
        Decision::Winner { value, .. } => apply(geometry, layers, &value),
    }
}
