//! Which colour palette a page face draws with (CSS Fonts 4 §9): `font-palette` names
//! `normal`, `light`, `dark` or an `@font-palette-values` rule, and a rule applies to the
//! family its `font-family` descriptor names.

use crate::font_files::{BasePalette, Palette};
use serde_json::Value;

/// One `@font-palette-values` rule of the page.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PaletteRule {
    name: String,
    family: Option<String>,
    palette: Palette,
}

/// The palette rules of `model`, in document order.
pub(crate) fn rules(model: &Value) -> Vec<PaletteRule> {
    let rules = model["documentStyle"]["fontPaletteValues"].as_array();
    rules
        .into_iter()
        .flatten()
        .filter_map(|rule| {
            let overrides = rule["overrides"].as_array().into_iter().flatten();
            Some(PaletteRule {
                name: rule["name"].as_str()?.to_owned(),
                family: rule["family"].as_str().map(str::to_owned),
                palette: Palette {
                    base: rule["basePalette"]
                        .as_str()
                        .map_or(BasePalette::Normal, base),
                    overrides: overrides.filter_map(entry).collect(),
                },
            })
        })
        .collect()
}

/// The palette `font-palette: wanted` gives a face of `family`. A name without a rule for the
/// family is `normal`; the last rule of a name wins.
pub(crate) fn palette(rules: &[PaletteRule], wanted: Option<&str>, family: &str) -> Palette {
    match wanted {
        None | Some("normal") => Palette::default(),
        Some("light") => Palette {
            base: BasePalette::Light,
            overrides: Vec::new(),
        },
        Some("dark") => Palette {
            base: BasePalette::Dark,
            overrides: Vec::new(),
        },
        Some(name) => rules
            .iter()
            .rev()
            .find(|rule| {
                rule.name == name
                    && rule
                        .family
                        .as_deref()
                        .is_some_and(|named| named.eq_ignore_ascii_case(family))
            })
            .map(|rule| rule.palette.clone())
            .unwrap_or_default(),
    }
}

/// `base-palette`: `light`, `dark` or a palette index.
fn base(text: &str) -> BasePalette {
    match text.trim().to_ascii_lowercase().as_str() {
        "light" => BasePalette::Light,
        "dark" => BasePalette::Dark,
        index => index
            .parse::<u16>()
            .map_or(BasePalette::Normal, BasePalette::Index),
    }
}

fn entry(value: &Value) -> Option<(u16, [u8; 4])> {
    let index = u16::try_from(value["index"].as_u64()?).ok()?;
    let colour = crate::colour::parse_color(value["color"].as_str()?)?;
    Some((index, colour.to_be_bytes()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_named_palette_applies_to_its_family_only() {
        let model = json!({"documentStyle": {"fontPaletteValues": [
            {"name": "--green", "family": "Brand", "basePalette": "1", "location": {}},
            {"name": "--mix", "family": "brand", "overrides": [{"index": 0, "color": "#00aa00"}],
                "location": {}},
        ]}});
        let rules = rules(&model);
        assert_eq!(
            palette(&rules, Some("--green"), "BRAND").base,
            BasePalette::Index(1)
        );
        assert_eq!(
            palette(&rules, Some("--green"), "Other"),
            Palette::default()
        );
        assert_eq!(
            palette(&rules, Some("--mix"), "Brand").overrides,
            vec![(0, [0x00, 0xaa, 0x00, 0xff])]
        );
        assert_eq!(
            palette(&rules, Some("dark"), "Brand").base,
            BasePalette::Dark
        );
    }
}
