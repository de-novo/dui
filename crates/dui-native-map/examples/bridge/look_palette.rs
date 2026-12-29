//! Follow the ordered token, text and control references of each measured
//! look. Tables are immutable within a generator run. The host reads each
//! file once and follows the returned parent name.
use dui_native_map::FactValue as F;
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet},
};

type Tables = BTreeMap<String, F>;
thread_local! {static TABLES: RefCell<Tables> = const {RefCell::new(BTreeMap::new())};}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "camelCase")]
pub(super) enum Query {
    Register {
        look: String,
    },
    Color {
        look: String,
        name: String,
        dark: bool,
    },
    Schemes {
        look: String,
        names: Vec<String>,
        constants: Option<F>,
    },
    Tokens {
        look: String,
        kind: String,
        filtered: bool,
        variant: Option<String>,
    },
}
impl Query {
    pub(super) fn reply(self, value: Option<F>) -> Value {
        TABLES.with_borrow_mut(|tables| match self {
            Self::Register { look } => {
                let table = value.unwrap_or(F::Null);
                let parent = json!(table.string("extends"));
                tables.insert(look, table);
                parent
            }
            Self::Color { look, name, dark } => {
                json!(Layers::new(tables, &look).color(&name, dark))
            }
            Self::Schemes {
                look,
                names,
                constants,
            } => {
                let layers = Layers::new(tables, &look);
                let mut light = serde_json::Map::new();
                let mut dark = serde_json::Map::new();
                for name in &names {
                    let key = if let Some(rules) = &constants {
                        let Some(suffix) = rules
                            .string("of")
                            .and_then(|prefix| name.strip_prefix(prefix))
                            .and_then(|s| s.strip_prefix('.'))
                        else {
                            continue;
                        };
                        let last = suffix.rsplit('.').next().unwrap_or_default();
                        rules.at("same").string(last).unwrap_or(last)
                    } else {
                        name.as_str()
                    };
                    if let Some(v) = layers.color(key, false) {
                        light.insert(key.to_owned(), json!(v));
                    }
                    if let Some(v) = layers.color(key, true) {
                        dark.insert(key.to_owned(), json!(v));
                    }
                }
                json!({"light":light,"dark":dark})
            }
            Self::Tokens {
                look,
                kind,
                filtered,
                variant,
            } => json!(
                Layers::new(tables, &look).tokens(&kind, filtered.then_some(variant.as_deref()))
            ),
        })
    }
}
struct Layers<'a>(Vec<&'a F>);
impl<'a> Layers<'a> {
    fn new(tables: &'a Tables, look: &str) -> Self {
        let mut layers = vec![];
        let mut next = tables.get(look);
        while let Some(table) = next {
            if layers.len() >= tables.len() {
                break;
            }
            layers.push(table);
            next = table.string("extends").and_then(|name| tables.get(name));
        }
        Self(layers)
    }
    fn entry(&self, field: &str, name: &str) -> Option<&'a F> {
        self.0.iter().find_map(|t| {
            t.at(field)
                .field(name)
                .filter(|v| !matches!(v, F::Null | F::Bool(false)))
        })
    }
    fn color(&self, name: &str, dark: bool) -> Option<&'a str> {
        let mut current = name;
        let mut seen = BTreeSet::new();
        while seen.insert(current) {
            let entry = self.entry("colors", current)?;
            let value = if dark {
                entry.string("dark").or_else(|| entry.string("light"))?
            } else {
                entry.string("light")?
            };
            match value.strip_prefix('$') {
                Some(key) => current = key,
                None => return Some(value),
            }
        }
        None
    }
    fn tokens(&self, kind: &str, filter: Option<Option<&str>>) -> Vec<String> {
        let mut found = Found::default();
        self.visit("controls", kind, filter, &mut found);
        if !found.seen.is_empty() {
            for table in &self.0 {
                if let Some(base) = table.field("base") {
                    self.follow(base, None, &mut found)
                }
            }
        }
        found.colors
    }
    fn visit(&self, field: &str, name: &str, filter: Option<Option<&str>>, found: &mut Found) {
        let Some(entry) = self.entry(field, name) else {
            return;
        };
        if !found.seen.insert((field.to_owned(), name.to_owned())) {
            return;
        }
        if field == "colors" {
            found.colors.push(name.to_owned())
        }
        self.follow(entry, filter, found);
    }
    fn follow(&self, entry: &F, filter: Option<Option<&str>>, found: &mut Found) {
        let mut refs = References::default();
        refs.collect(entry, filter);
        // Serialized tokens precede the named dependencies, regardless of the
        // location of the text style or nested control in the record.
        for name in refs.tokens {
            self.visit("colors", name, None, found)
        }
        for (field, name) in refs.named {
            self.visit(field, name, None, found)
        }
    }
}
#[derive(Default)]
struct Found {
    seen: BTreeSet<(String, String)>,
    colors: Vec<String>,
}
#[derive(Default)]
struct References<'a> {
    tokens: Vec<&'a str>,
    named: Vec<(&'static str, &'a str)>,
}
impl<'a> References<'a> {
    fn scan(&mut self, s: &'a str) {
        for tail in s.split('$').skip(1) {
            if !tail.as_bytes().first().is_some_and(u8::is_ascii_lowercase) {
                continue;
            }
            let len = tail.bytes().take_while(u8::is_ascii_alphanumeric).count();
            self.tokens.push(&tail[..len]);
        }
    }
    fn collect(&mut self, v: &'a F, filter: Option<Option<&str>>) {
        match v {
            F::Text(s) => self.scan(s),
            F::List(rows) => {
                for row in rows {
                    if filter.is_none_or(|variant| suits(row, variant)) {
                        self.collect(row, filter)
                    }
                }
            }
            F::Record(fields) => {
                if let Some(name) = v.string("type") {
                    self.named.push(("text", name))
                }
                if let Some(name) = v.at("use").string("kind") {
                    self.named.push(("controls", name))
                }
                for (key, value) in fields {
                    self.scan(key);
                    self.collect(value, filter)
                }
            }
            F::Number(_) | F::Bool(_) | F::Null => {}
        }
    }
}
fn suits(row: &F, variant: Option<&str>) -> bool {
    ["if", "only"]
        .into_iter()
        .flat_map(|k| row.at(k).items())
        .filter_map(F::text)
        .all(|condition| {
            let (condition, negated) = condition
                .strip_prefix('!')
                .map_or((condition, false), |tail| (tail, true));
            condition
                .strip_prefix("variant:")
                .is_none_or(|names| names.split('|').any(|name| Some(name) == variant) != negated)
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn table(text: &str) -> F {
        serde_json::from_str(text).expect("look table")
    }
    #[test]
    fn scheme_aliases_follow_overrides_and_missing_tokens_stop() {
        let tables = Tables::from([
            (
                "child".into(),
                table(r#"{"extends":"base","colors":{"accent":{"light":"red","dark":"green"}}}"#),
            ),
            (
                "base".into(),
                table(
                    r#"{"colors":{"alias":{"light":"$accent"},"accent":{"light":"blue"},"loop":{"light":"$loop"}}}"#,
                ),
            ),
        ]);
        let layers = Layers::new(&tables, "child");
        assert_eq!(layers.color("alias", false), Some("red"));
        assert_eq!(layers.color("alias", true), Some("green"));
        assert_eq!(layers.color("missing", false), None);
        assert_eq!(layers.color("loop", true), None);
    }
    #[test]
    fn variant_filters_only_the_root_and_keeps_declaration_order() {
        let look = table(
            r#"{
         "controls":{"panel":[{"type":"heading","use":{"kind":"icon"}},
           {"only":["variant:full|wide"],"color":"$primary"},
           {"if":["!variant:wide"],"color":"$small"}],
           "icon":[{"if":["variant:other"],"color":"$ink","use":{"kind":"panel"}}]},
         "text":{"heading":{"ink":"$heading"}},
         "colors":{"heading":{},"ink":{},"primary":{"light":"$ink"},"small":{},"background":{}},
         "base":{"color":"$background"}
        }"#,
        );
        let layers = Layers(vec![&look]);
        assert_eq!(
            layers.tokens("panel", None),
            ["primary", "ink", "small", "heading", "background"]
        );
        assert_eq!(
            layers.tokens("panel", Some(None)),
            ["small", "heading", "ink", "background"]
        );
        assert_eq!(
            layers.tokens("panel", Some(Some("wide"))),
            ["primary", "ink", "heading", "background"]
        );
        assert!(layers.tokens("missing", None).is_empty());
    }
}
