//! Page family names as names of their own. A family a page declares with `@font-face` wins
//! over an installed font of the same name inside that page (CSS Fonts 4 §4.1), and means
//! nothing outside it. So inside the page's model every `font-family` value names the page's
//! families by an alias that carries the page and the family; no other page and no part of the
//! viewer can name it.

use super::registry::Page;
use serde_json::{Map, Value};

/// The start of every alias. It is no family name a font may have, since no installed font
/// is named after a hash.
const PREFIX: &str = "dui-page-";

/// The alias of family `index` of the page `key`.
pub(crate) fn alias(key: &str, index: usize) -> String {
    format!("{PREFIX}{key}-{index}")
}

/// The page key and family index an alias carries.
pub(crate) fn parse(name: &str) -> Option<(&str, usize)> {
    let (key, index) = name.strip_prefix(PREFIX)?.rsplit_once('-')?;
    Some((key, index.parse().ok()?))
}

/// The generic family keywords (CSS Fonts 4 §4.2), which a page family named the same only
/// replaces when the name is quoted.
const GENERIC: [&str; 14] = [
    "serif",
    "sans-serif",
    "cursive",
    "fantasy",
    "monospace",
    "system-ui",
    "emoji",
    "math",
    "fangsong",
    "ui-serif",
    "ui-sans-serif",
    "ui-monospace",
    "ui-rounded",
    "generic",
];

/// The properties that name families.
const FAMILY_PROPERTIES: [&str; 2] = ["fontFamily", "lineStrutFontFamily"];

pub(super) fn names_families(object: &Map<String, Value>) -> bool {
    object
        .get("property")
        .and_then(Value::as_str)
        .is_some_and(|property| FAMILY_PROPERTIES.contains(&property))
}

/// Whether [`rewrite`] does not look at each part of `object` on its own.
pub(crate) fn is_whole(object: &Map<String, Value>) -> bool {
    object.contains_key("symbol") || names_families(object)
}

/// Name the page's families by their aliases in every declaration of `model` that names some.
/// An icon glyph (`symbol`) keeps its names: it is drawn from its own font file.
pub(crate) fn rewrite(model: &mut Value, page: &Page) {
    match model {
        Value::Object(object) => {
            if object.contains_key("symbol") {
                return;
            }
            if names_families(object)
                && let Some(value) = object.get_mut("value")
            {
                rename_stack(value, page);
                return;
            }
            // The font of a list marker names its families without a declaration around them.
            if let Some(family) = object.get_mut("family").filter(|family| family.is_object()) {
                rename_stack(family, page);
            }
            for child in object.values_mut() {
                rewrite(child, page);
            }
        }
        Value::Array(items) => {
            for item in items {
                rewrite(item, page);
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
    }
}

/// A family list is a keyword, on its own or as the resolved value of a token.
fn rename_stack(value: &mut Value, page: &Page) {
    if value["kind"] == "keyword"
        && let Some(list) = value["value"].as_str()
    {
        let renamed = list_with_aliases(list, page);
        value["value"] = Value::String(renamed);
    }
    if let Some(resolved) = value
        .get_mut("resolved")
        .filter(|resolved| resolved.is_object())
    {
        rename_stack(resolved, page);
    }
}

/// A `font-family` list with the page's families named by their aliases.
pub(super) fn list_with_aliases(list: &str, page: &Page) -> String {
    families(list)
        .into_iter()
        .map(|(name, quoted)| {
            let generic = !quoted && GENERIC.iter().any(|word| word.eq_ignore_ascii_case(&name));
            let index = page
                .families
                .iter()
                .position(|family| family.name.eq_ignore_ascii_case(&name))
                .filter(|_| !generic);
            match index {
                Some(index) => alias(&page.key, index),
                None if quoted => format!("\"{name}\""),
                None => name,
            }
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// The names of a `font-family` list and whether each was quoted. Unquoted names join their
/// words with single spaces (CSS Fonts 4 §3.1.1).
fn families(list: &str) -> Vec<(String, bool)> {
    let mut names = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;
    let mut quoted = false;
    for character in list.chars() {
        match (quote, character) {
            (Some(open), _) if character == open => quote = None,
            (Some(_), _) => current.push(character),
            (None, '"' | '\'') => {
                quote = Some(character);
                quoted = true;
            }
            (None, ',') => {
                names.push((normalized(&current, quoted), quoted));
                current.clear();
                quoted = false;
            }
            (None, _) => current.push(character),
        }
    }
    names.push((normalized(&current, quoted), quoted));
    names.retain(|(name, _)| !name.is_empty());
    names
}

fn normalized(name: &str, quoted: bool) -> String {
    if quoted {
        name.trim().to_owned()
    } else {
        name.split_whitespace().collect::<Vec<_>>().join(" ")
    }
}

#[cfg(test)]
mod tests {
    use super::super::registry::Family;
    use super::*;
    use serde_json::json;

    fn page(names: &[&str]) -> Page {
        Page {
            key: "abc".to_owned(),
            families: names
                .iter()
                .map(|name| Family {
                    name: (*name).to_owned(),
                    faces: Vec::new(),
                })
                .collect(),
            refused: Vec::new(),
            unprepared: Default::default(),
            limited: Default::default(),
            palettes: Vec::new(),
            provided: 0,
        }
    }

    #[test]
    fn page_families_get_aliases_and_other_names_stay() {
        let page = page(&["Brand Sans", "serif"]);
        let renamed =
            list_with_aliases("'brand sans', Brand   Sans, Arial, serif, \"serif\"", &page);
        assert_eq!(
            renamed,
            "dui-page-abc-0, dui-page-abc-0, Arial, serif, dui-page-abc-1"
        );
        assert_eq!(parse("dui-page-abc-1"), Some(("abc", 1)));
        assert_eq!(parse("Arial"), None);
    }

    #[test]
    fn every_font_family_declaration_is_renamed_and_nothing_else() {
        let mut model = json!({"components": [{"root": {"style": [
            {"property": "fontFamily", "value": {"kind": "keyword", "value": "Brand Sans, serif"}},
            {"property": "content", "value": {"kind": "keyword", "value": "Brand Sans"}},
            {"property": "fontFamily", "value": {"kind": "token", "token": "t",
                "resolved": {"kind": "keyword", "value": "'Brand Sans'"}}},
            {"property": "lineStrutFontFamily", "value": {"kind": "keyword", "value": "\"Brand Sans\""}},
        ], "marker": {"font": {"family": {"kind": "keyword", "value": "Brand Sans"}}}}}]});
        rewrite(&mut model, &page(&["Brand Sans"]));
        let style = &model["components"][0]["root"]["style"];
        assert_eq!(style[0]["value"]["value"], "dui-page-abc-0, serif");
        assert_eq!(style[1]["value"]["value"], "Brand Sans");
        assert_eq!(style[2]["value"]["resolved"]["value"], "dui-page-abc-0");
        assert_eq!(style[3]["value"]["value"], "dui-page-abc-0");
        let marker = &model["components"][0]["root"]["marker"];
        assert_eq!(marker["font"]["family"]["value"], "dui-page-abc-0");
    }
}
