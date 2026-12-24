//! Platform surface effects whose look the platforms do not publish as formulas. Each is
//! drawn as nothing at its initial value and reported by name otherwise, so a card never
//! shows a guessed material, light or shader.
//!
//! - `surfaceMaterial` with `surfaceMaterialSystem` and `materialActivity`, and the outlines that `materialUnion` and
//!   `materialUnionDistance` join: measured and drawn (`group::material`, `group::glass`).
//! - `surfaceMaterialTint`: measured and drawn for glass. The other materials of the platforms
//!   take no tint.
//! - `materialEmphasis`: only the material of a selected row looks different when it is
//!   emphasized (measured on macOS 26.5), and `surfaceMaterial` has no such value, so nothing
//!   is left to draw.
//! - `contentVibrancy`: how content takes color from a material is not published.
//! - `shaderEffect`: the shader is a program of the app, which the model does not carry. It is
//!   drawn where a host ran it and wrote the picture (`replaced_element`).

use super::{group, style_values::Values};
use crate::RValue;

pub(super) const MATERIAL: &str =
    "only glass takes a tint, and no other tinted material was measured";
pub(super) const VIBRANCY: &str =
    "how content takes color from a system material is not published as a formula";
pub(super) const SHADER: &str =
    "a custom shader is a program of the app, and nobody ran it to give its picture";

/// Whether one of these properties is drawn, and why not. `None` for other properties.
pub(crate) fn support(values: &Values, property: &str) -> Option<Result<(), &'static str>> {
    let reason = match property {
        "surfaceMaterial" if group::draws_material(values) => return Some(Ok(())),
        "surfaceMaterialTint" if group::draws_glass(values) => return Some(Ok(())),
        "materialActivity"
        | "materialEmphasis"
        | "materialUnion"
        | "materialUnionDistance"
        | "surfaceMaterialSystem" => {
            return Some(Ok(()));
        }
        "surfaceMaterial" | "surfaceMaterialTint" => MATERIAL,
        "contentVibrancy" => VIBRANCY,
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
            ("surfaceMaterialTint", RValue::Color(0xff0000ff), MATERIAL),
            ("contentVibrancy", keyword("label"), VIBRANCY),
            ("shaderEffect", keyword("color"), SHADER),
        ] {
            assert_eq!(support(&with(property, set), property), Some(Err(reason)));
        }
        assert_eq!(
            support(&with("shaderEffect", keyword("none")), "shaderEffect"),
            Some(Ok(()))
        );
        assert_eq!(support(&BTreeMap::new(), "opacity"), None);
        for material in ["thin", "glass"] {
            let values = with("surfaceMaterial", keyword(material));
            assert_eq!(support(&values, "surfaceMaterial"), Some(Ok(())));
        }
        let mut glass = with("surfaceMaterial", keyword("glass"));
        glass.insert("surfaceMaterialTint".into(), RValue::Color(0xff0000ff));
        assert_eq!(support(&glass, "surfaceMaterialTint"), Some(Ok(())));
    }
}
