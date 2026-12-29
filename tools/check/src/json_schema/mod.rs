//! A validator for the JSON Schema 2020-12 keywords that the schemas of dui use. A keyword that
//! it does not know, or a keyword that could never apply, is an error in the schema.
use pattern::Pattern;
use serde_json::{Map, Value};
use std::collections::BTreeMap;

mod pattern;

const DRAFT: &str = "https://json-schema.org/draft/2020-12/schema";
/// Keywords that hold one schema, a list of schemas and named schemas. The first two groups
/// tell whether the schema applies to the same value or to a part of it.
const SAME: [&str; 4] = ["not", "if", "then", "else"];
const PART: [&str; 3] = ["items", "additionalProperties", "propertyNames"];
const LISTS: [&str; 4] = ["allOf", "anyOf", "oneOf", "prefixItems"];
const NAMED: [&str; 2] = ["properties", "$defs"];
const TYPES: [&str; 7] = [
    "null", "boolean", "integer", "number", "string", "array", "object",
];

/// The type of the values that a keyword restricts. `None` stands for any type.
fn restricts(keyword: &str) -> Option<&'static str> {
    Some(match keyword {
        "minimum" | "maximum" | "exclusiveMinimum" => "number",
        "minLength" | "maxLength" | "pattern" => "string",
        "items" | "prefixItems" | "minItems" | "maxItems" | "uniqueItems" => "array",
        "properties" | "required" | "additionalProperties" | "propertyNames" | "minProperties" => {
            "object"
        }
        _ => return None,
    })
}
fn number(value: &Value) -> f64 {
    value.as_f64().unwrap_or(f64::NAN)
}
/// Equality of JSON values. Numbers compare by value, so 1 equals 1.0.
fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(_), Value::Number(_)) => number(a) == number(b),
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same(a, b))
        }
        (Value::Object(a), Value::Object(b)) => {
            a.len() == b.len()
                && a.iter()
                    .all(|(key, a)| b.get(key).is_some_and(|b| same(a, b)))
        }
        _ => a == b,
    }
}
fn is(value: &Value, kind: &str) -> bool {
    match kind {
        "null" => value.is_null(),
        "boolean" => value.is_boolean(),
        "integer" => value.is_number() && number(value).fract() == 0.0,
        "number" => value.is_number(),
        "string" => value.is_string(),
        "array" => value.is_array(),
        "object" => value.is_object(),
        _ => false,
    }
}
/// The type names of a `type` keyword.
fn names(value: &Value) -> Vec<&str> {
    match value {
        Value::Array(names) => names.iter().filter_map(Value::as_str).collect(),
        name => name.as_str().into_iter().collect(),
    }
}
fn items(value: &Value) -> &[Value] {
    value.as_array().map_or(&[], Vec::as_slice)
}

/// A checked schema.
#[derive(Debug)]
pub struct Schema {
    root: Value,
    patterns: BTreeMap<String, Pattern>,
    strict: bool,
}
impl Schema {
    /// `strict` also refuses a keyword for a type that the schema does not declare.
    pub fn new(root: Value, strict: bool) -> Result<Self, String> {
        let mut schema = Self {
            root: Value::Null,
            patterns: BTreeMap::new(),
            strict,
        };
        if root["$schema"] != DRAFT {
            return Err(format!("expected a schema of {DRAFT}"));
        }
        schema.check(&root, &root, "#", &[])?;
        schema.root = root;
        Ok(schema)
    }

    fn check(
        &mut self,
        root: &Value,
        schema: &Value,
        at: &str,
        known: &[&str],
    ) -> Result<(), String> {
        let Some(keywords) = schema.as_object() else {
            return match schema {
                Value::Bool(_) => Ok(()),
                _ => Err(format!("{at}: expected a schema")),
            };
        };
        for (keyword, value) in keywords {
            let shape = || self::shape(root, at, keyword, value);
            shape().map_err(|reason| format!("{at}: {keyword} {reason}"))?;
            if keyword == "pattern" {
                let source = value.as_str().unwrap_or_default();
                let pattern = Pattern::new(source).map_err(|error| format!("{at}: {error}"))?;
                self.patterns.insert(source.to_owned(), pattern);
            }
        }
        let has = |keyword: &str| keywords.contains_key(keyword);
        if has("if") != (has("then") || has("else")) {
            return Err(format!(
                "{at}: \"if\" needs \"then\" or \"else\", and they need it"
            ));
        }
        if let Some(tuple) = keywords.get("prefixItems") {
            let length = |keyword: &str| {
                let limit = keywords.get(keyword).and_then(Value::as_u64);
                limit == Some(items(tuple).len() as u64)
            };
            let closed = keywords.get("items") == Some(&Value::Bool(false));
            if !length("minItems") || !(length("maxItems") || closed) {
                return Err(format!("{at}: prefixItems needs a fixed length"));
            }
        }
        let known = if self.strict {
            types(keywords, known).map_err(|reason| format!("{at}: {reason}"))?
        } else {
            Vec::new()
        };
        for (keyword, value) in keywords {
            let at = format!("{at}/{keyword}");
            let one = keyword.as_str();
            if SAME.contains(&one) {
                self.check(root, value, &at, &known)?;
            } else if PART.contains(&one) {
                self.check(root, value, &at, &[])?;
            } else if LISTS.contains(&one) {
                let known = if one == "prefixItems" {
                    &[]
                } else {
                    known.as_slice()
                };
                for (index, value) in items(value).iter().enumerate() {
                    self.check(root, value, &format!("{at}/{index}"), known)?;
                }
            } else if NAMED.contains(&one) {
                for (name, value) in value.as_object().into_iter().flatten() {
                    self.check(root, value, &format!("{at}/{name}"), &[])?;
                }
            }
        }
        Ok(())
    }

    /// Why a value does not follow the schema at a JSON pointer. An empty pointer is the root.
    pub fn problems(&self, pointer: &str, value: &Value) -> Result<Vec<String>, String> {
        let schema = self.root.pointer(pointer);
        let schema = schema.ok_or_else(|| format!("missing schema {pointer}"))?;
        let mut problems = Vec::new();
        self.visit(schema, value, "data", &mut problems);
        Ok(problems)
    }
    fn accepts(&self, schema: &Value, value: &Value) -> bool {
        let mut problems = Vec::new();
        self.visit(schema, value, "", &mut problems);
        problems.is_empty()
    }

    fn visit(&self, schema: &Value, value: &Value, at: &str, problems: &mut Vec<String>) {
        let Some(keywords) = schema.as_object() else {
            if *schema != Value::Bool(true) {
                problems.push(format!("{at} must not exist"));
            }
            return;
        };
        for (keyword, rule) in keywords {
            if restricts(keyword).is_some_and(|kind| !is(value, kind)) {
                continue;
            }
            let limit = number(rule);
            let mut need = |holds: bool| {
                if !holds {
                    problems.push(format!("{at} fails {keyword} {}", brief(rule)));
                }
            };
            match keyword.as_str() {
                "type" => need(names(rule).iter().any(|kind| is(value, kind))),
                "const" => need(same(rule, value)),
                "enum" => need(items(rule).iter().any(|item| same(item, value))),
                "minimum" => need(number(value) >= limit),
                "maximum" => need(number(value) <= limit),
                "exclusiveMinimum" => need(number(value) > limit),
                "minLength" | "maxLength" | "pattern" => {
                    let text = value.as_str().unwrap_or_default();
                    need(match keyword.as_str() {
                        "minLength" => text.chars().count() as f64 >= limit,
                        "maxLength" => text.chars().count() as f64 <= limit,
                        _ => self
                            .patterns
                            .get(rule.as_str().unwrap_or_default())
                            .is_some_and(|pattern| pattern.is_match(text)),
                    });
                }
                "minItems" => need(items(value).len() as f64 >= limit),
                "maxItems" => need(items(value).len() as f64 <= limit),
                "uniqueItems" => {
                    let all = items(value);
                    let seen = |(index, item)| all[..index].iter().any(|other| same(item, other));
                    need(*rule == Value::Bool(false) || !all.iter().enumerate().any(seen));
                }
                "minProperties" => need(value.as_object().map_or(0, Map::len) as f64 >= limit),
                "required" => {
                    for name in items(rule).iter().filter_map(Value::as_str) {
                        if value.get(name).is_none() {
                            problems.push(format!("{at} must have {name:?}"));
                        }
                    }
                }
                "properties" => {
                    for (name, rule) in rule.as_object().into_iter().flatten() {
                        if let Some(value) = value.get(name) {
                            self.visit(rule, value, &format!("{at}/{name}"), problems);
                        }
                    }
                }
                "additionalProperties" => {
                    let named = keywords.get("properties").and_then(Value::as_object);
                    for (name, value) in value.as_object().into_iter().flatten() {
                        if named.is_none_or(|named| !named.contains_key(name)) {
                            self.visit(rule, value, &format!("{at}/{name}"), problems);
                        }
                    }
                }
                "propertyNames" => {
                    for name in value.as_object().into_iter().flat_map(Map::keys) {
                        let value = Value::String(name.clone());
                        self.visit(rule, &value, &format!("{at} name {name:?}"), problems);
                    }
                }
                "prefixItems" => {
                    for (index, (rule, value)) in items(rule).iter().zip(items(value)).enumerate() {
                        self.visit(rule, value, &format!("{at}/{index}"), problems);
                    }
                }
                "items" => {
                    let first = keywords
                        .get("prefixItems")
                        .map_or(0, |list| items(list).len());
                    for (index, value) in items(value).iter().enumerate().skip(first) {
                        self.visit(rule, value, &format!("{at}/{index}"), problems);
                    }
                }
                "$ref" => {
                    if let Some(schema) = target(&self.root, rule) {
                        self.visit(schema, value, at, problems);
                    }
                }
                "allOf" => {
                    for rule in items(rule) {
                        self.visit(rule, value, at, problems);
                    }
                }
                "anyOf" | "oneOf" => {
                    let count = items(rule).iter().filter(|rule| self.accepts(rule, value));
                    let count = count.count();
                    if count == 0 || (keyword == "oneOf" && count > 1) {
                        problems.push(format!("{at} follows {count} schemas of {keyword}"));
                    }
                }
                "not" => {
                    if self.accepts(rule, value) {
                        problems.push(format!("{at} follows the schema of not"));
                    }
                }
                "if" => {
                    let branch = if self.accepts(rule, value) {
                        "then"
                    } else {
                        "else"
                    };
                    if let Some(rule) = keywords.get(branch) {
                        self.visit(rule, value, at, problems);
                    }
                }
                _ => {}
            }
        }
    }
}

fn brief(rule: &Value) -> String {
    rule.to_string().chars().take(80).collect()
}
/// The schema that a reference inside this document names.
fn target<'a>(root: &'a Value, reference: &Value) -> Option<&'a Value> {
    let pointer = reference.as_str()?.strip_prefix('#')?;
    // An escaped or named reference would need decoding.
    let plain = !pointer.contains(['%', '~']) && (pointer.is_empty() || pointer.starts_with('/'));
    root.pointer(pointer).filter(|_| plain)
}

/// Whether a keyword is known and its value has the right form.
fn shape(root: &Value, at: &str, keyword: &str, value: &Value) -> Result<(), &'static str> {
    let texts = |value: &Value| {
        let list = items(value);
        let unique = (1..list.len()).all(|index| !list[..index].contains(&list[index]));
        value.is_array() && unique && list.iter().all(Value::is_string)
    };
    let (good, need) = match keyword {
        "$schema" => (
            at == "#" && *value == DRAFT,
            "must be the draft of the document",
        ),
        "$id" => (at == "#" && value.is_string(), "must name the document"),
        "title" | "description" | "pattern" => (value.is_string(), "must be a text"),
        "default" | "const" => (true, ""),
        "$ref" => (
            target(root, value).is_some(),
            "names no schema of this document",
        ),
        "type" => {
            let known = names(value).iter().all(|name| TYPES.contains(name));
            let listed = value.is_string() || (texts(value) && !items(value).is_empty());
            (known && listed, "must name known types")
        }
        "enum" => {
            let list = items(value);
            let unique = (1..list.len()).all(|at| !list[..at].iter().any(|v| same(v, &list[at])));
            (
                !list.is_empty() && unique,
                "must be a list of different values",
            )
        }
        "minimum" | "maximum" | "exclusiveMinimum" => (value.is_number(), "must be a number"),
        "minLength" | "maxLength" | "minItems" | "maxItems" | "minProperties" => {
            (value.is_u64(), "must be a count")
        }
        "uniqueItems" => (value.is_boolean(), "must be true or false"),
        "required" => (texts(value), "must be a list of different names"),
        _ if SAME.contains(&keyword) || PART.contains(&keyword) => (true, ""),
        _ if LISTS.contains(&keyword) => (!items(value).is_empty(), "must be a list of schemas"),
        _ if NAMED.contains(&keyword) => (value.is_object(), "must name schemas"),
        _ => (false, "is not a known keyword"),
    };
    good.then_some(()).ok_or(need)
}

/// The types that a value can have here. A keyword for another type could never apply.
fn types<'a>(keywords: &'a Map<String, Value>, known: &[&'a str]) -> Result<Vec<&'a str>, String> {
    let own = keywords.get("type").map(names).unwrap_or_default();
    let within = |all: &[&str], kind: &str| {
        all.contains(&kind) || (kind == "integer" && all.contains(&"number"))
    };
    if own.len() > 2 || (own.len() == 2 && !own.contains(&"null")) {
        return Err("more than one type".into());
    }
    let result = if own.is_empty() || known.is_empty() {
        if own.is_empty() { known.to_vec() } else { own }
    } else {
        if let Some(kind) = own.iter().find(|kind| !within(known, kind)) {
            return Err(format!("type {kind:?} is impossible here"));
        }
        own
    };
    for keyword in keywords.keys() {
        if let Some(kind) = restricts(keyword)
            && !result.contains(&kind)
            && !(kind == "number" && result.contains(&"integer"))
        {
            return Err(format!("{keyword} needs the type {kind:?}"));
        }
    }
    Ok(result)
}
