//! Platform surface effects whose look the platforms do not publish as formulas. Each is
//! drawn as nothing at its initial value and reported by name otherwise, so a card never
//! shows a guessed material, light or shader.
//!
//! - `surfaceMaterial` and `surfaceMaterialTint`: the system materials' blur, saturation
//!   and tint are not published.
//! - `contentVibrancy`: how content takes color from a material is not published.
//! - `materialUnion`: the joined outline of glass elements is not published.
//! - `shaderEffect`: the shader is a program of the app, which the model does not carry.

use super::style_values::Values;
use crate::RValue;

pub(super) const MATERIAL: &str =
    "the system material's blur, saturation and tint are not published as formulas";
pub(super) const VIBRANCY: &str =
    "how content takes color from a system material is not published as a formula";
pub(super) const UNION: &str = "the joined outline of glass elements is not published as a formula";
pub(super) const SHADER: &str =
    "a custom shader is a program of the app, which the model does not carry";

/// Whether one of these properties is drawn, and why not. `None` for other properties.
pub(crate) fn support(values: &Values, property: &str) -> Option<Result<(), &'static str>> {
    let reason = match property {
        "surfaceMaterial" | "surfaceMaterialTint" => MATERIAL,
        "contentVibrancy" => VIBRANCY,
        "materialUnion" => UNION,
        "shaderEffect" => SHADER,
        _ => return None,
    };
    Some(match values.get(property) {
        None => Ok(()),
        Some(RValue::Keyword(keyword)) if keyword == "none" => Ok(()),
        Some(_) => Err(reason),
    })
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
            ("materialUnion", keyword("\"bar\""), UNION),
            ("shaderEffect", keyword("color"), SHADER),
        ] {
            assert_eq!(support(&with(property, set), property), Some(Err(reason)));
        }
        assert_eq!(
            support(&with("shaderEffect", keyword("none")), "shaderEffect"),
            Some(Ok(()))
        );
        assert_eq!(support(&BTreeMap::new(), "opacity"), None);
    }
}
