//! A validator for the JSON Schema 2020-12 keywords that the schemas of dui use. A keyword that
//! it does not know, or a keyword that could never apply, is an error in the schema.
use pattern::Pattern;
use serde_json::{Map, Value};
use std::collections::BTreeMap;
#[cfg(test)]
use std::collections::BTreeSet;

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
    let listed = items(value).iter().filter_map(Value::as_str);
    value.as_str().into_iter().chain(listed).collect()
}
/// Where a value is. Its text is only put together for a problem, since a model has millions of
/// values.
#[derive(Clone, Copy)]
enum At<'a> {
    Root(&'a str),
    Key(&'a At<'a>, &'a str),
    Index(&'a At<'a>, usize),
    Name(&'a At<'a>, &'a str),
}
impl std::fmt::Display for At<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Root(name) => f.write_str(name),
            Self::Key(parent, key) => write!(f, "{parent}/{key}"),
            Self::Index(parent, index) => write!(f, "{parent}/{index}"),
            Self::Name(parent, name) => write!(f, "{parent} name {name:?}"),
        }
    }
}
#[derive(Default)]
struct Problems {
    found: Vec<String>,
    /// Whether one problem is enough. Then nobody reads its text.
    first: bool,
}
impl Problems {
    fn push(&mut self, problem: impl FnOnce() -> String) {
        self.found
            .push(if self.first { String::new() } else { problem() });
    }
    fn enough(&self) -> bool {
        self.first && !self.found.is_empty()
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
    /// The schemas that references name. A model needs them millions of times.
    targets: BTreeMap<String, Value>,
    strict: bool,
}
impl Schema {
    /// `strict` also refuses a keyword for a type that the schema does not declare.
    pub fn new(root: Value, strict: bool) -> Result<Self, String> {
        let mut schema = Self {
            root: Value::Null,
            patterns: BTreeMap::new(),
            targets: BTreeMap::new(),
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
            let plain = schema.is_boolean().then_some(());
            return plain.ok_or_else(|| format!("{at}: expected a schema"));
        };
        for (keyword, value) in keywords {
            let shape = || self::shape(root, at, keyword, value);
            shape().map_err(|reason| format!("{at}: {keyword} {reason}"))?;
            if keyword == "pattern" {
                let source = value.as_str().unwrap_or_default();
                let pattern = Pattern::new(source).map_err(|error| format!("{at}: {error}"))?;
                self.patterns.insert(source.to_owned(), pattern);
            }
            if keyword == "$ref"
                && let (Some(name), Some(schema)) = (value.as_str(), target(root, value))
            {
                self.targets.insert(name.to_owned(), schema.clone());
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
                let names = one == "propertyNames";
                self.check(root, value, &at, if names { &["string"] } else { &[] })?;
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
        let mut problems = Problems::default();
        self.visit(schema, value, At::Root("data"), &mut problems);
        Ok(problems.found)
    }
    #[cfg(test)]
    /// The properties that the schema names for the object at `path` in a value that it accepts.
    pub fn properties_at(&self, value: &Value, path: &[String]) -> BTreeSet<String> {
        let mut found = BTreeSet::new();
        self.names_at(&self.root, value, path, &mut found);
        found
    }

    #[cfg(test)]
    fn names_at(
        &self,
        schema: &Value,
        value: &Value,
        path: &[String],
        found: &mut BTreeSet<String>,
    ) {
        if let Some(schema) = schema.get("$ref").and_then(|to| target(&self.root, to)) {
            self.names_at(schema, value, path, found);
        }
        for list in ["allOf", "anyOf", "oneOf"] {
            for rule in schema.get(list).map_or(&[][..], items) {
                if self.accepts(rule, value) {
                    self.names_at(rule, value, path, found);
                }
            }
        }
        let named = schema.get("properties").and_then(Value::as_object);
        let Some((step, rest)) = path.split_first() else {
            found.extend(named.into_iter().flat_map(Map::keys).cloned());
            return;
        };
        let (rule, part) = if let Some(all) = value.as_array() {
            let index = step.parse::<usize>().unwrap_or(usize::MAX);
            let own = schema.get("prefixItems").and_then(|all| all.get(index));
            (own.or_else(|| schema.get("items")), all.get(index))
        } else {
            let own = named.and_then(|named| named.get(step));
            let rule = own.or_else(|| schema.get("additionalProperties"));
            (rule, value.get(step))
        };
        if let (Some(rule), Some(part)) = (rule, part) {
            self.names_at(rule, part, rest, found);
        }
    }

    /// Whether a value follows a schema. A choice between recursive schemas would take
    /// exponential time without the early end and the look at the tags first.
    fn accepts(&self, schema: &Value, value: &Value) -> bool {
        let rules = schema.get("properties").and_then(Value::as_object);
        let tags = rules.into_iter().flatten();
        let mut tags = tags.filter_map(|(name, rule)| Some((rule.get("const")?, value.get(name)?)));
        let mut problems = Problems {
            first: true,
            ..Problems::default()
        };
        tags.all(|(rule, value)| same(rule, value)) && {
            self.visit(schema, value, At::Root(""), &mut problems);
            problems.found.is_empty()
        }
    }

    fn visit(&self, schema: &Value, value: &Value, at: At<'_>, problems: &mut Problems) {
        if problems.enough() {
            return;
        }
        let Some(keywords) = schema.as_object() else {
            if *schema != Value::Bool(true) {
                problems.push(|| format!("{at} must not exist"));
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
                    problems.push(|| format!("{at} fails {keyword} {}", brief(rule)));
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
                            problems.push(|| format!("{at} must have {name:?}"));
                        }
                    }
                }
                "properties" => {
                    for (name, rule) in rule.as_object().into_iter().flatten() {
                        if let Some(value) = value.get(name) {
                            self.visit(rule, value, At::Key(&at, name), problems);
                        }
                    }
                }
                "additionalProperties" => {
                    let named = keywords.get("properties").and_then(Value::as_object);
                    for (name, value) in value.as_object().into_iter().flatten() {
                        if named.is_none_or(|named| !named.contains_key(name)) {
                            self.visit(rule, value, At::Key(&at, name), problems);
                        }
                    }
                }
                "propertyNames" => {
                    for name in value.as_object().into_iter().flat_map(Map::keys) {
                        let value = Value::String(name.clone());
                        self.visit(rule, &value, At::Name(&at, name), problems);
                    }
                }
                "prefixItems" => {
                    for (index, (rule, value)) in items(rule).iter().zip(items(value)).enumerate() {
                        self.visit(rule, value, At::Index(&at, index), problems);
                    }
                }
                "items" => {
                    let first = keywords
                        .get("prefixItems")
                        .map_or(0, |list| items(list).len());
                    for (index, value) in items(value).iter().enumerate().skip(first) {
                        self.visit(rule, value, At::Index(&at, index), problems);
                    }
                }
                "$ref" => {
                    if let Some(schema) = rule.as_str().and_then(|name| self.targets.get(name)) {
                        self.visit(schema, value, at, problems);
                    }
                }
                "allOf" => {
                    for rule in items(rule) {
                        self.visit(rule, value, at, problems);
                    }
                }
                "anyOf" | "oneOf" => {
                    // One is enough for anyOf. The message of oneOf names them all.
                    let accepted = items(rule).iter().filter(|rule| self.accepts(rule, value));
                    let one = keyword == "oneOf";
                    let count = accepted.take(if one { usize::MAX } else { 1 }).count();
                    if count == 0 || (one && count > 1) {
                        problems.push(|| format!("{at} follows {count} schemas of {keyword}"));
                    }
                }
                "not" => {
                    if self.accepts(rule, value) {
                        problems.push(|| format!("{at} follows the schema of not"));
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

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn schema(mut keywords: Value, strict: bool) -> Result<Schema, String> {
        keywords["$schema"] = json!(DRAFT);
        Schema::new(keywords, strict)
    }

    #[test]
    fn every_keyword_accepts_and_refuses() {
        for (keywords, good, bad) in [
            (json!({"type":"integer"}), json!(2.0), json!(2.5)),
            (json!({"type":["string","null"]}), json!(null), json!(1)),
            (json!({"const":{"a":1}}), json!({"a":1.0}), json!({"a":2})),
            (json!({"enum":[1,"a"]}), json!("a"), json!("1")),
            (json!({"type":"number","minimum":1}), json!(1), json!(0.9)),
            (json!({"type":"number","maximum":1}), json!(1), json!(1.1)),
            (
                json!({"type":"number","exclusiveMinimum":1}),
                json!(1.1),
                json!(1),
            ),
            (
                json!({"type":"string","minLength":2}),
                json!("가나"),
                json!("😀"),
            ),
            (
                json!({"type":"string","maxLength":1}),
                json!("😀"),
                json!("ab"),
            ),
            (
                json!({"type":"string","pattern":"^a"}),
                json!("ab"),
                json!("ba"),
            ),
            (
                json!({"type":"array","items":{"type":"null"}}),
                json!([null]),
                json!([null, 1]),
            ),
            (
                json!({"type":"array","prefixItems":[{"const":1}],"minItems":1,"items":false}),
                json!([1]),
                json!([1, 1]),
            ),
            (json!({"type":"array","minItems":1}), json!([1]), json!([])),
            (
                json!({"type":"array","maxItems":1}),
                json!([1]),
                json!([1, 2]),
            ),
            (
                json!({"type":"array","uniqueItems":true}),
                json!([1, "1"]),
                json!([1, 2, 1.0]),
            ),
            (
                json!({"type":"object","properties":{"a":{"const":1}}}),
                json!({"b":2}),
                json!({"a":2}),
            ),
            (
                json!({"type":"object","required":["a"]}),
                json!({"a":null}),
                json!({"b":1}),
            ),
            (
                json!({"type":"object","properties":{"a":true},"additionalProperties":false}),
                json!({"a":1}),
                json!({"a":1,"b":1}),
            ),
            (
                json!({"type":"object","propertyNames":{"maxLength":1}}),
                json!({"a":1}),
                json!({"ab":1}),
            ),
            (
                json!({"type":"object","minProperties":1}),
                json!({"a":1}),
                json!({}),
            ),
            (
                json!({"$ref":"#/$defs/a","$defs":{"a":{"type":"null"}}}),
                json!(null),
                json!(0),
            ),
            (json!({"allOf":[true,{"const":1}]}), json!(1), json!(2)),
            (
                json!({"anyOf":[{"const":1},{"const":2}]}),
                json!(2),
                json!(3),
            ),
            (
                json!({"oneOf":[{"type":"integer"},{"type":"number"}]}),
                json!(1.5),
                json!(1),
            ),
            (json!({"not":{"const":1}}), json!(2), json!(1)),
            (json!({"if":{"const":1},"then":false}), json!(2), json!(1)),
            (json!({"if":{"const":1},"else":false}), json!(1), json!(2)),
        ] {
            let checked = schema(keywords.clone(), true).expect("schema");
            let problems = |value| checked.problems("", value).expect("root");
            assert_eq!(problems(&good), [""; 0], "{keywords}");
            assert_ne!(problems(&bad), [""; 0], "{keywords} accepts {bad}");
        }
    }

    #[test]
    fn a_schema_that_could_not_work_is_an_error() {
        for (keywords, reason) in [
            (json!({"typo":1}), "typo is not a known keyword"),
            (
                json!({"$defs":{"a":{"format":"date"}}}),
                "not a known keyword",
            ),
            (json!({"type":"text"}), "known types"),
            (json!({"enum":[1,1.0]}), "different values"),
            (json!({"$ref":"#/$defs/a"}), "names no schema"),
            (json!({"items":1,"type":"array"}), "expected a schema"),
            (json!({"type":"string","pattern":"("}), "pattern"),
            (json!({"type":"string","minLength":-1}), "must be a count"),
            (json!({"if":true}), "needs"),
            (json!({"then":true}), "needs"),
            (
                json!({"type":"array","prefixItems":[true],"minItems":1}),
                "a fixed length",
            ),
        ] {
            for strict in [true, false] {
                let error = schema(keywords.clone(), strict).expect_err("a wrong schema");
                assert!(error.contains(reason), "{keywords}: {error}");
            }
        }
        for keywords in [
            json!({"minLength":1}),
            json!({"type":"string","minimum":1}),
            json!({"type":["string","number"]}),
            json!({"type":"string","allOf":[{"type":"number"}]}),
        ] {
            assert!(schema(keywords.clone(), true).is_err(), "{keywords}");
            assert!(schema(keywords.clone(), false).is_ok(), "{keywords}");
        }
        assert!(Schema::new(json!({}), true).is_err());
        let checked = schema(json!({}), true).expect("schema");
        assert!(checked.problems("/$defs/a", &json!(1)).is_err());
    }

    /// Each level offers the same child in both choices. Without the look at the tags this
    /// takes 2^60 steps.
    #[test]
    fn a_choice_of_recursive_schemas_ends() {
        let node = |tag: &str| {
            let properties = json!({"child":{"$ref":"#/$defs/node"},"tag":{"const":tag}});
            json!({"type":"object","properties":properties,"required":["tag"]})
        };
        let keywords =
            json!({"$ref":"#/$defs/node","$defs":{"node":{"oneOf":[node("a"),node("b")]}}});
        let checked = schema(keywords, true).expect("schema");
        let deep = |last: &str| {
            (0..60).fold(
                json!({"tag":last}),
                |child, _| json!({"tag":"b","child":child}),
            )
        };
        assert_eq!(checked.problems("", &deep("a")).expect("root"), [""; 0]);
        assert_eq!(checked.problems("", &deep("c")).expect("root").len(), 1);
    }
}
