//! Spec-extracted CSS property initial values and inheritance facts.
//!
//! Reads the embedded clean-room fact table in `rules/css-property-values.v1.json`.
//! The facts come from W3C webref's machine-readable property definitions; this module
//! contains no per-property value table and performs no I/O.

use std::collections::BTreeMap;
use std::sync::OnceLock;

pub const CSS_PROPERTY_VALUES_PATH: &str = "dui-css/rules/css-property-values.v1.json";
pub const CSS_PROPERTY_VALUES_JSON: &str = include_str!("../rules/css-property-values.v1.json");

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CssPropertyValueFacts {
    pub initial: String,
    pub inherited: String,
    pub href: String,
    pub longhands: Vec<String>,
    /// The spec value definition grammar for the property, exactly as extracted.
    pub syntax: String,
}

struct CssPropertyValues {
    properties: BTreeMap<String, CssPropertyValueFacts>,
    types: BTreeMap<String, String>,
    functions: BTreeMap<String, String>,
    legacy_aliases: BTreeMap<String, String>,
}

/// Parse the embedded table with the same line-oriented reader as the property-effects
/// table: the checked-in file is generated in one stable pretty-printed shape, the unit
/// tests re-verify every entry against a real JSON parser, and this crate's production
/// code stays free of serialization dependencies. Table string values never contain
/// quotes, backslashes or newlines.
fn parse_table() -> CssPropertyValues {
    let mut table = CssPropertyValues {
        properties: BTreeMap::new(),
        types: BTreeMap::new(),
        functions: BTreeMap::new(),
        legacy_aliases: BTreeMap::new(),
    };
    let mut lines = CSS_PROPERTY_VALUES_JSON.lines().map(str::trim);
    while let Some(line) = lines.next() {
        if line.starts_with("\"properties\":") {
            table.properties = read_properties(&mut lines);
        } else if line.starts_with("\"types\":") {
            table.types = read_grammars(&mut lines);
        } else if line.starts_with("\"functions\":") {
            table.functions = read_grammars(&mut lines);
        } else if line.starts_with("\"legacyAliases\":") {
            table.legacy_aliases = lines
                .by_ref()
                .take_while(|line| !line.starts_with('}'))
                .filter_map(|line| {
                    let (alias, target) = member(line)?;
                    Some((alias.to_owned(), quoted(target)?.to_owned()))
                })
                .collect();
        }
    }
    assert!(
        !table.properties.is_empty() && !table.types.is_empty() && !table.functions.is_empty(),
        "embedded css-property-values.v1.json must parse"
    );
    table
}

/// The name and the value of a line like `"name": value,`.
fn member(line: &str) -> Option<(&str, &str)> {
    let (name, value) = line.trim_end_matches(',').split_once(": ")?;
    Some((quoted(name.trim())?, value))
}

fn quoted(text: &str) -> Option<&str> {
    text.strip_prefix('"')?.strip_suffix('"')
}

/// The name of the entry a line like `"name": {` opens.
fn opened_entry(line: &str) -> Option<&str> {
    let (name, value) = member(line)?;
    (value == "{").then_some(name)
}

/// The `types` and `functions` sections share one flat shape: every entry is an object
/// with a `syntax` string and an optional `href`. Only the syntax is kept.
fn read_grammars<'a>(lines: &mut impl Iterator<Item = &'a str>) -> BTreeMap<String, String> {
    let mut grammars = BTreeMap::new();
    while let Some(line) = lines.next().filter(|line| !line.starts_with('}')) {
        let Some(name) = opened_entry(line) else {
            continue;
        };
        let syntax = lines
            .by_ref()
            .take_while(|line| !line.starts_with('}'))
            .filter_map(member)
            .filter(|(key, _)| *key == "syntax")
            .filter_map(|(_, value)| quoted(value))
            .last();
        if let Some(syntax) = syntax {
            grammars.insert(name.to_owned(), syntax.to_owned());
        }
    }
    grammars
}

fn read_properties<'a>(
    lines: &mut impl Iterator<Item = &'a str>,
) -> BTreeMap<String, CssPropertyValueFacts> {
    let mut properties = BTreeMap::new();
    while let Some(line) = lines.next().filter(|line| !line.starts_with('}')) {
        if let Some(name) = opened_entry(line)
            && let Some(facts) = read_property_facts(lines)
        {
            properties.insert(name.to_owned(), facts);
        }
    }
    properties
}

/// `None` when the entry lacks one of the facts.
fn read_property_facts<'a>(
    lines: &mut impl Iterator<Item = &'a str>,
) -> Option<CssPropertyValueFacts> {
    let (mut initial, mut inherited, mut href, mut syntax) = (None, None, None, None);
    let mut longhands = Vec::new();
    while let Some(line) = lines.next().filter(|line| !line.starts_with('}')) {
        let Some((key, value)) = member(line) else {
            continue;
        };
        let fact = match key {
            "initial" => &mut initial,
            "inherited" => &mut inherited,
            "href" => &mut href,
            "syntax" => &mut syntax,
            "longhands" if value == "[" => {
                longhands.extend(
                    lines
                        .by_ref()
                        .take_while(|line| !line.starts_with(']'))
                        .filter_map(|line| quoted(line.trim_end_matches(',')))
                        .map(str::to_owned),
                );
                continue;
            }
            _ => continue,
        };
        if let Some(text) = quoted(value) {
            *fact = Some(text.to_owned());
        }
    }
    Some(CssPropertyValueFacts {
        initial: initial?,
        inherited: inherited?,
        href: href?,
        longhands,
        syntax: syntax?,
    })
}

fn table() -> &'static CssPropertyValues {
    static TABLE: OnceLock<CssPropertyValues> = OnceLock::new();
    TABLE.get_or_init(parse_table)
}

fn direct_facts(name: &str) -> Option<&'static CssPropertyValueFacts> {
    table().properties.get(name)
}

/// The spec property-definition facts for a CSS property. Legacy aliases use the
/// aliased property's definition, matching the `legacyAliasOf` fact recorded in webref.
pub fn facts(name: &str) -> Option<&'static CssPropertyValueFacts> {
    let mut current = name;
    for _ in 0..8 {
        if let Some(facts) = direct_facts(current) {
            return Some(facts);
        }
        current = table().legacy_aliases.get(current)?.as_str();
    }
    None
}

/// The spec initial-value text for a property, exactly as recorded in its property
/// definition. Shorthands can legitimately say `see individual properties`; callers
/// must resolve the exact longhand they are evaluating rather than guessing.
pub fn initial_value_text(name: &str) -> Option<&'static str> {
    facts(name).map(|facts| facts.initial.as_str())
}

/// The spec value definition grammar for a property, exactly as extracted. Legacy
/// aliases resolve to the aliased property's grammar, as `facts` does.
pub fn property_grammar(name: &str) -> Option<&'static str> {
    facts(name).map(|facts| facts.syntax.as_str())
}

/// The spec grammar only when the property has its own entry in the extracted data,
/// without legacy-alias resolution. Browser legacy-prefixed forms predate the
/// standardized grammars their names alias to, and engines accept legacy value spaces
/// the alias chain cannot express (`-webkit-mask-composite: source-in` is the documented
/// case), so an alias-only resolution proves nothing about parse-time validity.
pub fn direct_property_grammar(name: &str) -> Option<&'static str> {
    direct_facts(name).map(|facts| facts.syntax.as_str())
}

/// The spec grammar of a named value type such as `length-percentage`, without angle
/// brackets. Token-level primitives (`length`, `number`, `string`, ...) have no spec
/// grammar text and are implemented by the grammar matcher itself.
pub fn type_grammar(name: &str) -> Option<&'static str> {
    table().types.get(name).map(String::as_str)
}

/// The spec grammar of a CSS function such as `calc()`, including the trailing `()`.
pub fn function_grammar(name: &str) -> Option<&'static str> {
    table().functions.get(name).map(String::as_str)
}

fn direct_inherited(text: &str) -> Option<bool> {
    let lower = text.trim().to_ascii_lowercase();
    if lower == "yes" {
        return Some(true);
    }
    if lower.starts_with("no") {
        return Some(false);
    }
    None
}

/// Whether the property is inherited according to its spec definition. For a shorthand
/// whose definition defers to its longhands, derive the shorthand fact only when every
/// recorded longhand agrees; mixed or unknown longhands stay unknown.
pub fn inherited(name: &str) -> Option<bool> {
    let facts = facts(name)?;
    if let Some(inherited) = direct_inherited(&facts.inherited) {
        return Some(inherited);
    }
    if facts.longhands.is_empty() {
        return None;
    }
    let mut inherited = None;
    for longhand in &facts.longhands {
        let longhand_inherited =
            direct_facts(longhand).and_then(|facts| direct_inherited(&facts.inherited))?;
        match (inherited, longhand_inherited) {
            (None, value) => inherited = Some(value),
            (Some(value), next) if value == next => {}
            _ => return None,
        }
    }
    inherited
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    #[test]
    fn embedded_table_covers_model_inputs_with_spec_citations() {
        let parsed: Value =
            serde_json::from_str(CSS_PROPERTY_VALUES_JSON).expect("valid css property values JSON");
        assert_eq!(parsed["version"].as_u64(), Some(1));
        let properties = parsed["properties"].as_object().expect("properties object");
        assert_eq!(properties.len(), table().properties.len());
        assert!(properties.len() > 700);
        for (name, entry) in properties {
            assert!(
                entry["href"]
                    .as_str()
                    .is_some_and(|href| href.starts_with("https://")),
                "{name} needs a spec citation"
            );
            assert!(
                entry["initial"]
                    .as_str()
                    .is_some_and(|initial| !initial.trim().is_empty()),
                "{name} needs initial-value text"
            );
            assert!(
                entry["inherited"]
                    .as_str()
                    .is_some_and(|inherited| !inherited.trim().is_empty()),
                "{name} needs inheritance text"
            );
            assert!(
                entry["syntax"]
                    .as_str()
                    .is_some_and(|syntax| !syntax.trim().is_empty()),
                "{name} needs a value grammar"
            );
        }
        for section in ["types", "functions"] {
            let entries = parsed[section].as_object().expect("grammar section object");
            let parsed_len = if section == "types" {
                table().types.len()
            } else {
                table().functions.len()
            };
            assert_eq!(
                entries.len(),
                parsed_len,
                "{section} line parser must see every entry"
            );
            assert!(
                !entries.is_empty(),
                "{section} grammar section must not be empty"
            );
            for (name, entry) in entries {
                assert!(
                    entry["syntax"]
                        .as_str()
                        .is_some_and(|syntax| !syntax.trim().is_empty()),
                    "{section} entry {name} needs a grammar"
                );
            }
        }
    }

    #[test]
    fn initial_and_inherited_facts_come_from_the_table() {
        assert_eq!(initial_value_text("background-color"), Some("transparent"));
        assert_eq!(initial_value_text("background-image"), Some("none"));
        assert_eq!(initial_value_text("transform-origin"), Some("50% 50%"));
        assert_eq!(inherited("color"), Some(true));
        assert_eq!(inherited("background-color"), Some(false));
        assert_eq!(inherited("text-decoration-line"), Some(false));
    }

    #[test]
    fn legacy_aliases_and_shorthand_longhands_use_spec_facts() {
        assert_eq!(
            initial_value_text("word-wrap"),
            initial_value_text("overflow-wrap")
        );
        assert_eq!(inherited("word-wrap"), inherited("overflow-wrap"));
        assert_eq!(inherited("white-space"), Some(true));
        assert_eq!(
            initial_value_text("background"),
            Some("see individual properties")
        );
    }
}
