//! Platform surface effects whose look the platforms do not publish as formulas. Each is
//! drawn as nothing at its initial value and reported by name otherwise, so a card never
//! shows a guessed material, light or shader.
//!
//! - `surfaceMaterial` and `surfaceMaterialTint`: the system materials' blur, saturation
//!   and tint are not published.
//! - `contentVibrancy`: how content takes color from a material is not published.
//! - `grainTexture`: the noise laid over a blurred surface is procedural and not published.
//! - `materialUnion`: the joined outline of glass elements is not published.
//! - `surfaceLighting`, `surfaceReflection` and `surfaceRelief`: WinUI does not publish how
//!   a surface reflects composition lights. Compose does; its shading is not drawn yet.
//! - `shaderEffect`: the shader is a program of the app, which the model does not carry.

use super::style_values::Values;
use crate::RValue;

pub(super) const MATERIAL: &str =
    "the system material's blur, saturation and tint are not published as formulas";
pub(super) const VIBRANCY: &str =
    "how content takes color from a system material is not published as a formula";
pub(super) const GRAIN: &str =
    "the noise laid over a blurred surface is procedural and not published as a formula";
pub(super) const UNION: &str = "the joined outline of glass elements is not published as a formula";
pub(super) const LIGHTING: &str =
    "light that a surface reflects or bends at its bevel is not drawn yet";
pub(super) const SHADER: &str =
    "a custom shader is a program of the app, which the model does not carry";

/// Whether one of these properties is drawn, and why not. `None` for other properties.
pub(crate) fn support(values: &Values, property: &str) -> Option<Result<(), &'static str>> {
    let (initial, reason) = match property {
        "surfaceMaterial" | "surfaceMaterialTint" => (Initial::Keyword("none"), MATERIAL),
        "contentVibrancy" => (Initial::Keyword("none"), VIBRANCY),
        "grainTexture" => (Initial::Zero, GRAIN),
        "materialUnion" => (Initial::Keyword("none"), UNION),
        "surfaceLighting" | "surfaceReflection" | "surfaceRelief" => {
            (Initial::Keyword("none"), LIGHTING)
        }
        "shaderEffect" => (Initial::Keyword("none"), SHADER),
        _ => return None,
    };
    Some(match values.get(property) {
        None => Ok(()),
        Some(value) if initial.is(value) => Ok(()),
        Some(_) => Err(reason),
    })
}

/// The value at which an effect draws nothing.
#[derive(Clone, Copy)]
enum Initial {
    Keyword(&'static str),
    Zero,
}

impl Initial {
    fn is(self, value: &RValue) -> bool {
        match (self, value) {
            (Self::Keyword(initial), RValue::Keyword(keyword)) => keyword == initial,
            (Self::Zero, RValue::Number(number)) => *number == 0.0,
            (
                Self::Keyword(_) | Self::Zero,
                RValue::Length(_)
                | RValue::Number(_)
                | RValue::Color(_)
                | RValue::Keyword(_)
                | RValue::Tracks(_)
                | RValue::Transforms(_)
                | RValue::FillLayers(_)
                | RValue::NineSlice(_)
                | RValue::TextShadows(_)
                | RValue::Position(_)
                | RValue::Image(_),
            ) => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn with(property: &str, value: RValue) -> Values {
        BTreeMap::from([(property.to_owned(), value)])
    }

    #[test]
    fn effects_without_a_formula_are_reported_unless_initial() {
        let keyword = |value: &str| RValue::Keyword(value.to_owned());
        for (property, set, reason) in [
            ("surfaceMaterial", keyword("thin"), MATERIAL),
            ("surfaceMaterialTint", RValue::Color(0xff0000ff), MATERIAL),
            ("contentVibrancy", keyword("label"), VIBRANCY),
            ("grainTexture", RValue::Number(0.4), GRAIN),
            ("materialUnion", keyword("\"bar\""), UNION),
            ("surfaceLighting", keyword("spot"), LIGHTING),
            ("shaderEffect", keyword("color"), SHADER),
        ] {
            assert_eq!(support(&with(property, set), property), Some(Err(reason)));
        }
        assert_eq!(
            support(&with("shaderEffect", keyword("none")), "shaderEffect"),
            Some(Ok(()))
        );
        assert_eq!(
            support(&with("grainTexture", RValue::Number(0.0)), "grainTexture"),
            Some(Ok(()))
        );
        assert_eq!(support(&BTreeMap::new(), "opacity"), None);
    }
}
