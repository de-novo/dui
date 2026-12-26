use dui_core::source_model as sm;
use serde::Serialize;
use serde_json::Value;
use std::collections::BTreeSet;
use std::env;
use std::error::Error;
use std::fs;
use std::io::{self, Write};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SupportFacts {
    model_properties: Vec<ModelCssFact>,
    chrome_properties: Vec<ChromeCssFact>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ModelCssFact {
    property: String,
    css_property: Option<&'static str>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ChromeCssFact {
    css_property: String,
    handled: bool,
    model_properties: Vec<sm::StyleProperty>,
    affected_model_properties: Vec<sm::StyleProperty>,
    decomposed_css_properties: Vec<String>,
    logical_competitors: Vec<String>,
    effective_model_properties: Vec<sm::StyleProperty>,
}

fn invalid_data(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}

fn schema_style_properties(
    schema_text: &str,
) -> Result<Vec<(String, sm::StyleProperty)>, Box<dyn Error>> {
    let schema: Value = serde_json::from_str(schema_text)?;
    let values = schema
        .get("$defs")
        .and_then(|defs| defs.get("styleProperty"))
        .and_then(|property| property.get("enum"))
        .and_then(Value::as_array)
        .ok_or_else(|| invalid_data("schema has no $defs.styleProperty.enum array"))?;
    let mut properties = Vec::with_capacity(values.len());
    for value in values {
        let name = value
            .as_str()
            .ok_or_else(|| invalid_data("$defs.styleProperty.enum contains a non-string"))?;
        let property: sm::StyleProperty = serde_json::from_value(Value::String(name.to_owned()))?;
        if serde_json::to_value(property)? != Value::String(name.to_owned()) {
            return Err(
                invalid_data(format!("serde round-trip changed style property {name}")).into(),
            );
        }
        properties.push((name.to_owned(), property));
    }
    Ok(properties)
}

fn decomposed_css_properties(css_property: &str) -> Vec<String> {
    let from = sm::StyleSource {
        syntax: sm::StyleSyntax::Stylesheet,
        text: format!("{css_property}: initial;"),
        location: sm::Location {
            file: "<support-facts>".into(),
            line: 1,
            column: 1,
            start: 0,
            end: 0,
        },
    };
    let declaration = dui_css::expand_declaration(css_property, "initial", false, from);
    declaration
        .longhands
        .iter()
        .chain(declaration.omitted_longhand_resets.iter())
        .map(|longhand| longhand.css_property.clone())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

fn collect_effective_model_properties(
    css_property: &str,
    seen: &mut BTreeSet<String>,
    out: &mut BTreeSet<sm::StyleProperty>,
) {
    if !seen.insert(css_property.to_owned()) {
        return;
    }
    out.extend(dui_expand::model_properties_for_css_property(css_property));
    out.extend(dui_expand::font_shaping_model_properties_for_css_property(
        css_property,
    ));
    out.extend(dui_css::properties::affected(css_property));
    for competitor in dui_expand::logical_competitors_for_css_property(css_property) {
        out.extend(dui_expand::model_properties_for_css_property(&competitor));
        out.extend(dui_expand::font_shaping_model_properties_for_css_property(
            &competitor,
        ));
    }
    for decomposed in decomposed_css_properties(css_property) {
        collect_effective_model_properties(&decomposed, seen, out);
    }
}

// The cascade keeps some winning longhands whole until the final composition
// pass. They are effective inputs, never direct projected declarations.
// Work from the actual input name here, before any shorthand reset expansion.
fn composed_properties(css_property: &str, out: &mut BTreeSet<sm::StyleProperty>) {
    let name = dui_css::legacy::canonical_property_name(css_property);
    let targets = dui_css::simple_shorthand::targets(name).unwrap_or_default();
    for &(longhand, property) in dui_css::simple::SPLIT_CSS {
        if longhand == name {
            out.insert(property);
        }
    }

    // The motion converter emits a fixed set of fields per longhand. Ask
    // the converter for that shape using the grammar's own default value.
    // Only an explicit longhand or its writing shorthand can own the fields.
    for &longhand in dui_css::motion::CSS_PROPERTIES {
        if (longhand == name || targets.contains(&longhand))
            && let Some(facts) = dui_css::property_values::facts(longhand)
            && let Some(parts) = dui_css::motion::split(longhand, &facts.initial)
        {
            out.extend(parts.into_iter().map(|(property, _)| property));
        }
    }

    // A proven non-none name isolates the element even outside a transition.
    if name == "view-transition-name" {
        out.insert(sm::StyleProperty::Isolation);
    }

    // WrapCascade combines inherited and local winners after both parts
    // compete. A text-wrap declaration also writes the mode when omitted.
    if matches!(
        name,
        "white-space-collapse" | "text-wrap-mode" | "text-wrap"
    ) {
        out.insert(sm::StyleProperty::WhiteSpace);
    }
    // A vertical legacy box with proven clipping consumes this shorthand.
    // Its box orientation is a prerequisite, not a count or ellipsis value.
    if name == "-webkit-line-clamp" {
        out.extend([
            sm::StyleProperty::MaxLines,
            sm::StyleProperty::BlockEllipsis,
        ]);
    }

    // Only caps requests reach compose_font_variant_caps. A feature
    // setting such as "smcp" never requests synthetic small capitals.
    if matches!(name, "font-variant-caps" | "font-variant" | "font") {
        out.insert(sm::StyleProperty::FontVariantCaps);
    }
}

fn effective_model_properties(css_property: &str) -> Vec<sm::StyleProperty> {
    let mut seen = BTreeSet::new();
    let mut out = BTreeSet::new();
    collect_effective_model_properties(css_property, &mut seen, &mut out);
    composed_properties(css_property, &mut out);
    out.into_iter().collect()
}

fn chrome_property_names(chrome_text: &str) -> Result<Vec<String>, Box<dyn Error>> {
    let chrome: Value = serde_json::from_str(chrome_text)?;
    let properties = chrome
        .get("properties")
        .and_then(Value::as_object)
        .ok_or_else(|| invalid_data("Chrome support data has no properties object"))?;
    let mut names = Vec::with_capacity(properties.len());
    for (name, measured) in properties {
        if !measured.is_boolean() {
            return Err(
                invalid_data(format!("Chrome support entry {name} is not a boolean")).into(),
            );
        }
        names.push(name.clone());
    }
    names.sort();
    Ok(names)
}

fn run() -> Result<(), Box<dyn Error>> {
    let mut args = env::args().skip(1);
    let (schema_path, chrome_path) = match (args.next(), args.next()) {
        (Some(schema_path), Some(chrome_path)) => (schema_path, chrome_path),
        _ => {
            return Err(invalid_data(
                "usage: support-facts <source-model-schema.json> <browser-chromium-support.json>",
            )
            .into());
        }
    };
    let schema_text = fs::read_to_string(schema_path)?;
    let chrome_text = fs::read_to_string(chrome_path)?;
    let model_properties = schema_style_properties(&schema_text)?
        .into_iter()
        .map(|(property_name, property)| ModelCssFact {
            property: property_name,
            css_property: dui_expand::style_css_property(property),
        })
        .collect();
    let chrome_properties = chrome_property_names(&chrome_text)?
        .into_iter()
        .map(|css_property| ChromeCssFact {
            handled: dui_expand::is_handled_css_property(&css_property),
            model_properties: dui_expand::model_properties_for_css_property(&css_property),
            affected_model_properties: dui_css::properties::affected(&css_property),
            decomposed_css_properties: decomposed_css_properties(&css_property),
            logical_competitors: dui_expand::logical_competitors_for_css_property(&css_property),
            effective_model_properties: effective_model_properties(&css_property),
            css_property,
        })
        .collect();
    let output = SupportFacts {
        model_properties,
        chrome_properties,
    };
    let stdout = io::stdout();
    let mut out = stdout.lock();
    serde_json::to_writer_pretty(&mut out, &output)?;
    writeln!(out)?;
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    run()
}

#[cfg(test)]
mod tests {
    use super::*;
    use sm::StyleProperty as P;

    #[test]
    fn logical_and_composed_inputs_have_only_their_proven_destinations() {
        for (prefix, sides) in [
            (
                "scroll-margin",
                [
                    P::ScrollMarginTop,
                    P::ScrollMarginRight,
                    P::ScrollMarginBottom,
                    P::ScrollMarginLeft,
                ],
            ),
            (
                "scroll-padding",
                [
                    P::ScrollPaddingTop,
                    P::ScrollPaddingRight,
                    P::ScrollPaddingBottom,
                    P::ScrollPaddingLeft,
                ],
            ),
        ] {
            for axis in ["inline", "block"] {
                let name = format!("{prefix}-{axis}");
                assert_eq!(
                    effective_model_properties(&name)
                        .into_iter()
                        .collect::<BTreeSet<_>>(),
                    BTreeSet::from(sides)
                );
            }
        }
        for name in ["text-wrap-mode", "white-space-collapse"] {
            assert_eq!(effective_model_properties(name), [P::WhiteSpace]);
            assert!(dui_expand::model_properties_for_css_property(name).is_empty());
        }
        assert!(effective_model_properties("text-wrap").contains(&P::WhiteSpace));
        assert_eq!(
            effective_model_properties("-webkit-line-clamp")
                .into_iter()
                .collect::<BTreeSet<_>>(),
            BTreeSet::from([P::MaxLines, P::BlockEllipsis])
        );
        assert!(effective_model_properties("-webkit-box-orient").is_empty());
    }

    #[test]
    fn composed_winners_are_effective_only() {
        for &(name, property) in dui_css::simple::SPLIT_CSS {
            assert_eq!(dui_css::simple::source_css_property(property), Some(name));
            assert!(
                effective_model_properties(name).contains(&property),
                "{property:?}"
            );
            assert!(!dui_expand::model_properties_for_css_property(name).contains(&property));
        }
        for alias in ["perspective-origin", "-webkit-perspective-origin"] {
            let properties = effective_model_properties(alias);
            assert!(properties.contains(&P::PerspectiveOriginX));
            assert!(properties.contains(&P::PerspectiveOriginY));
        }
        for name in ["font", "font-variant", "font-variant-caps"] {
            assert!(effective_model_properties(name).contains(&P::FontVariantCaps));
        }
        for name in [
            "font-feature-settings",
            "-webkit-font-feature-settings",
            "font-kerning",
            "font-variant-ligatures",
            "font-optical-sizing",
        ] {
            assert!(!effective_model_properties(name).contains(&P::FontVariantCaps));
        }
        assert!(!effective_model_properties("font-optical-sizing").contains(&P::FontOpticalSize));
        assert!(!effective_model_properties("font").contains(&P::FontSizeAdjust));
    }

    #[test]
    fn overlapping_axes_and_transition_names_own_only_their_effects() {
        for (name, expected) in [
            ("-webkit-perspective-origin-x", P::PerspectiveOriginX),
            ("-webkit-perspective-origin-y", P::PerspectiveOriginY),
            ("-webkit-mask-position-x", P::MaskLayers),
            ("-webkit-mask-position-y", P::MaskLayers),
            ("view-transition-name", P::Isolation),
        ] {
            assert_eq!(effective_model_properties(name), [expected], "{name}");
        }
        assert!(effective_model_properties("view-transition-class").is_empty());
    }

    #[test]
    fn no_new_owners_for_resets_or_unknown_names() {
        for name in [
            "all",
            "",
            "unknown",
            "-webkit-perspective-origin-x",
            "font-variant-other",
        ] {
            let mut owners = BTreeSet::new();
            composed_properties(name, &mut owners);
            assert!(owners.is_empty(), "{name}: {owners:?}");
            let mut earlier = BTreeSet::new();
            collect_effective_model_properties(name, &mut BTreeSet::new(), &mut earlier);
            assert_eq!(
                effective_model_properties(name),
                earlier.into_iter().collect::<Vec<_>>()
            );
        }
    }

    #[test]
    fn motion_fields_match_non_default_values() {
        for (name, value) in [
            ("offset-path", "path('M0 0 L20 20')"),
            ("offset-rotate", "reverse 20deg"),
            ("offset-anchor", "10% 35%"),
            ("offset-position", "5px 6px"),
        ] {
            let mut own = BTreeSet::new();
            composed_properties(name, &mut own);
            let parts = dui_css::motion::split(name, value).expect("valid motion value");
            assert_eq!(own, parts.into_iter().map(|(p, _)| p).collect(), "{name}");
            for property in own {
                assert!(effective_model_properties("offset").contains(&property));
            }
        }
    }
}
