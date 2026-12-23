//! Built-in functions an expression may call.

use super::state::Expander;
use crate::runtime::element::runtime_element;
use crate::runtime::js_number::{js_number, js_to_fixed, json_stringify_pure};
use crate::runtime::js_string::{
    js_string, regex_test_pure, replace_pure, string_char_at_utf16, string_index_of_utf16,
    string_slice_utf16, string_split_utf16,
};
use crate::runtime::js_url::{
    map_entries, spread_marker, url_create_pure, url_params_marker, url_search_param,
};
use crate::runtime::js_value::{array_items, runtime_number, same_json, truthy};
use crate::runtime::style_input::merged_excluded_keys;
use crate::runtime::value::{Eval, RuntimeObject, RuntimeValue};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

impl<'a> Expander<'a> {
    pub(crate) fn eval_builtin(
        &mut self,
        name: &str,
        values: Vec<RuntimeValue>,
        budget: &mut usize,
    ) -> Eval {
        let string_arg = |index: usize| match values.get(index) {
            Some(RuntimeValue::String(value)) => Some(value.clone()),
            _ => None,
        };
        match name {
            "encodeURIComponent" => string_arg(0)
                .map(|value| {
                    let mut out = String::new();
                    for byte in value.as_bytes() {
                        let c = *byte as char;
                        if c.is_ascii_alphanumeric()
                            || matches!(c, '-' | '_' | '.' | '!' | '~' | '*' | '\'' | '(' | ')')
                        {
                            out.push(c);
                        } else {
                            out.push_str(&format!("%{byte:02X}"));
                        }
                    }
                    Eval::known(RuntimeValue::String(out))
                })
                .unwrap_or_else(Eval::unknown),
            "trim" => string_arg(0)
                .map(|value| Eval::known(RuntimeValue::String(value.trim().to_owned())))
                .unwrap_or_else(Eval::unknown),
            "toLowerCase" | "toUpperCase" => string_arg(0)
                .and_then(|value| {
                    value.is_ascii().then(|| {
                        Eval::known(RuntimeValue::String(if name == "toLowerCase" {
                            value.to_ascii_lowercase()
                        } else {
                            value.to_ascii_uppercase()
                        }))
                    })
                })
                .unwrap_or_else(Eval::unknown),
            "startsWith" | "endsWith" => match (string_arg(0), string_arg(1)) {
                (Some(value), Some(needle)) if values.len() == 2 => {
                    Eval::known(RuntimeValue::Bool(if name == "startsWith" {
                        value.starts_with(&needle)
                    } else {
                        value.ends_with(&needle)
                    }))
                }
                _ => Eval::unknown(),
            },
            "charAt" => match (string_arg(0), values.get(1)) {
                (Some(value), Some(RuntimeValue::Number(index))) if values.len() == 2 => {
                    string_char_at_utf16(&value, *index)
                        .map(|value| Eval::known(RuntimeValue::String(value)))
                        .unwrap_or_else(Eval::unknown)
                }
                _ => Eval::unknown(),
            },
            "replace" => {
                let (Some(input), Some(pattern), Some(replacement)) =
                    (string_arg(0), values.get(1).cloned(), string_arg(2))
                else {
                    return Eval::unknown();
                };
                if replacement.contains('$') {
                    return Eval::unknown();
                }
                replace_pure(&input, &pattern, &replacement)
                    .map(|value| Eval::known(RuntimeValue::String(value)))
                    .unwrap_or_else(Eval::unknown)
            }
            "match" => {
                let (Some(input), Some(RuntimeValue::Object(regex))) =
                    (string_arg(0), values.get(1))
                else {
                    return Eval::unknown();
                };
                if !matches!(
                    regex.fields.get("$duiPureRegex"),
                    Some(RuntimeValue::Bool(true))
                ) || !matches!(regex.fields.get("global"), Some(RuntimeValue::Bool(true)))
                {
                    return Eval::unknown();
                }
                let Some(RuntimeValue::String(pattern)) = regex.fields.get("pattern") else {
                    return Eval::unknown();
                };
                // Global String.prototype.match returns the full matches only. Capture groups,
                // empty matches and non-ASCII input have JS/Rust regex differences outside this
                // subset, so they stay unknown rather than approximate.
                // https://tc39.es/ecma262/#sec-string.prototype.match
                if !input.is_ascii() {
                    return Eval::unknown();
                }
                let Some(regex) = regex::Regex::new(pattern).ok() else {
                    return Eval::unknown();
                };
                if regex.captures_len() != 1 || regex.is_match("") {
                    return Eval::unknown();
                }
                let matches: Vec<RuntimeValue> = regex
                    .find_iter(&input)
                    .map(|found| RuntimeValue::String(found.as_str().to_owned()))
                    .collect();
                if matches.is_empty() {
                    Eval::known(RuntimeValue::Null)
                } else {
                    Eval::known(RuntimeValue::LocalArray(Rc::new(RefCell::new(matches))))
                }
            }
            "regexTest" => {
                let (Some(regex), Some(input)) = (values.first().cloned(), string_arg(1)) else {
                    return Eval::unknown();
                };
                regex_test_pure(&regex, &input)
                    .map(|value| Eval::known(RuntimeValue::Bool(value)))
                    .unwrap_or_else(Eval::unknown)
            }
            "round" | "math.round" => match values.first() {
                Some(RuntimeValue::Number(value)) if value.is_finite() => {
                    let rounded = (*value + 0.5).floor();
                    let rounded = if rounded == 0.0 && value.is_sign_negative() {
                        -0.0
                    } else {
                        rounded
                    };
                    Eval::known(RuntimeValue::Number(rounded))
                }
                _ => Eval::unknown(),
            },
            "math.abs" | "math.ceil" | "math.floor" | "math.sqrt" => match values.first() {
                Some(RuntimeValue::Number(value)) if value.is_finite() => {
                    let value = match name {
                        "math.abs" => value.abs(),
                        "math.ceil" => value.ceil(),
                        "math.floor" => value.floor(),
                        _ => value.sqrt(),
                    };
                    Eval::known(RuntimeValue::Number(value))
                }
                _ => Eval::unknown(),
            },
            "math.min" | "math.max" => {
                if values.is_empty() {
                    return Eval::unknown();
                }
                let mut out = if name == "math.min" {
                    f64::INFINITY
                } else {
                    f64::NEG_INFINITY
                };
                for value in &values {
                    let Some(number) = runtime_number(value) else {
                        return Eval::unknown();
                    };
                    if number.is_nan() {
                        return Eval::known(RuntimeValue::Number(f64::NAN));
                    }
                    out = if name == "math.min" {
                        out.min(number)
                    } else {
                        out.max(number)
                    };
                }
                Eval::known(RuntimeValue::Number(out))
            }
            "math.hypot" => {
                let mut sum = 0.0;
                for value in &values {
                    let Some(number) = runtime_number(value) else {
                        return Eval::unknown();
                    };
                    if !number.is_finite() {
                        return Eval::unknown();
                    }
                    sum += number * number;
                }
                Eval::known(RuntimeValue::Number(sum.sqrt()))
            }
            "boolean" => values
                .first()
                .map(|value| Eval::known(RuntimeValue::Bool(truthy(value))))
                .unwrap_or_else(Eval::unknown),
            "string" => values
                .first()
                .and_then(js_string)
                .map(|value| Eval::known(RuntimeValue::String(value)))
                .unwrap_or_else(Eval::unknown),
            "nan" => Eval::known(RuntimeValue::Number(f64::NAN)),
            "infinity" => Eval::known(RuntimeValue::Number(f64::INFINITY)),
            "number" => values
                .first()
                .and_then(js_number)
                .map(|value| Eval::known(RuntimeValue::Number(value)))
                .unwrap_or_else(Eval::unknown),
            "number.toFixed" => {
                let Some(RuntimeValue::Number(value)) = values.first() else {
                    return Eval::unknown();
                };
                let Some(digits) = (if values.len() == 1 {
                    Some(0.0)
                } else {
                    values.get(1).and_then(js_number)
                }) else {
                    return Eval::unknown();
                };
                js_to_fixed(*value, digits)
                    .map(|value| Eval::known(RuntimeValue::String(value)))
                    .unwrap_or_else(Eval::unknown)
            }
            "number.isInteger" => values
                .first()
                .and_then(js_number)
                .map(|value| {
                    Eval::known(RuntimeValue::Bool(
                        value.is_finite() && value.fract() == 0.0,
                    ))
                })
                .unwrap_or_else(Eval::unknown),
            "number.isFinite" => values
                .first()
                .and_then(js_number)
                .map(|value| Eval::known(RuntimeValue::Bool(value.is_finite())))
                .unwrap_or_else(Eval::unknown),
            "array.isArray" => values
                .first()
                .map(|value| {
                    Eval::known(RuntimeValue::Bool(matches!(
                        value,
                        RuntimeValue::Array(_) | RuntimeValue::LocalArray(_)
                    )))
                })
                .unwrap_or_else(Eval::unknown),
            "spread" => values
                .first()
                .and_then(array_items)
                .map(|items| Eval::known(spread_marker(items)))
                .unwrap_or_else(Eval::unknown),
            "react.createElement" | "react.jsx" => {
                let (Some(tag), Some(props), Some(children)) =
                    (values.first(), values.get(1), values.get(2))
                else {
                    return Eval::unknown();
                };
                let mut fields = match props {
                    RuntimeValue::Null | RuntimeValue::Undefined => BTreeMap::new(),
                    RuntimeValue::Object(object) => object.fields.clone(),
                    _ => return Eval::unknown(),
                };
                // createElement copies children onto the props object. The automatic runtime
                // supplies them there already; the third compiled operand is undefined for it.
                if !matches!(children, RuntimeValue::Undefined) {
                    fields.insert("children".into(), children.clone());
                }
                Eval::known(runtime_element(
                    tag.clone(),
                    RuntimeValue::Object(Rc::new(RuntimeObject {
                        excluded_keys: BTreeSet::new(),
                        fields,
                        closed: true,
                    })),
                ))
            }
            "objectSet" => match (values.first(), values.get(1), values.get(2)) {
                (
                    Some(RuntimeValue::Object(object)),
                    Some(RuntimeValue::String(key)),
                    Some(value),
                ) if !object.fields.keys().any(|field| field.starts_with("$dui")) => {
                    let mut fields = object.fields.clone();
                    fields.insert(key.clone(), value.clone());
                    let mut excluded_keys = object.excluded_keys.clone();
                    excluded_keys.remove(key);
                    Eval::known(RuntimeValue::Object(Rc::new(RuntimeObject {
                        excluded_keys,
                        fields,
                        closed: object.closed,
                    })))
                }
                _ => Eval::unknown(),
            },
            "objectEntry" => match (values.first(), values.get(1)) {
                (Some(RuntimeValue::String(key)), Some(value)) => {
                    let mut fields = BTreeMap::new();
                    fields.insert(key.clone(), value.clone());
                    Eval::known(RuntimeValue::Object(Rc::new(RuntimeObject {
                        excluded_keys: BTreeSet::new(),
                        fields,
                        closed: true,
                    })))
                }
                (Some(RuntimeValue::Number(key)), Some(value))
                    if key.fract() == 0.0 && key.is_finite() =>
                {
                    let mut fields = BTreeMap::new();
                    fields.insert((*key as u64).to_string(), value.clone());
                    Eval::known(RuntimeValue::Object(Rc::new(RuntimeObject {
                        excluded_keys: BTreeSet::new(),
                        fields,
                        closed: true,
                    })))
                }
                _ => Eval::unknown(),
            },
            "object" => {
                // JavaScript object spread is a left-to-right own-key merge. Nullish spread
                // inputs are ignored (ES2018, object spread semantics); non-objects stay unknown.
                let mut fields = BTreeMap::new();
                let mut closed = true;
                let mut inputs = Vec::new();
                for value in &values {
                    match value {
                        RuntimeValue::Null | RuntimeValue::Undefined => {}
                        RuntimeValue::Object(object) => {
                            closed &= object.closed;
                            fields.extend(object.fields.clone());
                            inputs.push(object.clone());
                        }
                        RuntimeValue::Bool(_) | RuntimeValue::Number(_) => {}
                        _ => return Eval::unknown(),
                    }
                }
                let excluded_keys = merged_excluded_keys(inputs.iter(), &fields, closed);
                Eval::known(RuntimeValue::Object(Rc::new(RuntimeObject {
                    excluded_keys,
                    fields,
                    closed,
                })))
            }
            "array" => {
                let mut out = Vec::new();
                for value in &values {
                    if let RuntimeValue::Object(object) = value
                        && object.fields.len() == 1
                        && let Some(RuntimeValue::Array(items)) =
                            object.fields.get("$duiPureSpread")
                    {
                        out.extend(items.clone());
                    } else {
                        out.push(value.clone());
                    }
                }
                Eval::known(RuntimeValue::LocalArray(Rc::new(RefCell::new(out))))
            }
            "set" => {
                let mut out: Vec<RuntimeValue> = Vec::new();
                if let Some(value) = values.first() {
                    let Some(items) = array_items(value) else {
                        return Eval::unknown();
                    };
                    for item in items {
                        if !out.iter().any(|existing| same_json(existing, &item)) {
                            out.push(item.clone());
                        }
                    }
                }
                Eval::known(RuntimeValue::LocalArray(Rc::new(RefCell::new(out))))
            }
            "setAdd" => {
                let Some(items) = values.first().and_then(array_items) else {
                    return Eval::unknown();
                };
                let Some(value) = values.get(1) else {
                    return Eval::unknown();
                };
                let mut out = items.clone();
                if !out.iter().any(|existing| same_json(existing, value)) {
                    out.push(value.clone());
                }
                Eval::known(RuntimeValue::LocalArray(Rc::new(RefCell::new(out))))
            }
            "setHas" => {
                let Some(receiver) = values.first() else {
                    return Eval::unknown();
                };
                let Some(value) = values.get(1) else {
                    return Eval::unknown();
                };
                if let Some(entries) = map_entries(receiver) {
                    return Eval::known(RuntimeValue::Bool(
                        entries.iter().any(|(key, _)| same_json(key, value)),
                    ));
                }
                let Some(items) = array_items(receiver) else {
                    return Eval::unknown();
                };
                Eval::known(RuntimeValue::Bool(
                    items.iter().any(|existing| same_json(existing, value)),
                ))
            }
            "map.create" => {
                let mut out: Vec<(RuntimeValue, RuntimeValue)> = Vec::new();
                if let Some(value) = values.first() {
                    let Some(entries) = array_items(value) else {
                        return Eval::unknown();
                    };
                    for entry in entries {
                        let Some(pair) = array_items(&entry) else {
                            return Eval::unknown();
                        };
                        if pair.len() != 2 {
                            return Eval::unknown();
                        }
                        if let Some((_, existing)) =
                            out.iter_mut().find(|(key, _)| same_json(key, &pair[0]))
                        {
                            *existing = pair[1].clone();
                        } else {
                            out.push((pair[0].clone(), pair[1].clone()));
                        }
                    }
                }
                Eval::known(RuntimeValue::LocalMap(Rc::new(RefCell::new(out))))
            }
            "get" => {
                let Some(receiver) = values.first() else {
                    return Eval::unknown();
                };
                let Some(key) = values.get(1) else {
                    return Eval::unknown();
                };
                if let Some(entries) = map_entries(receiver) {
                    return Eval::known(
                        entries
                            .iter()
                            .find(|(entry_key, _)| same_json(entry_key, key))
                            .map(|(_, value)| value.clone())
                            .unwrap_or(RuntimeValue::Undefined),
                    );
                }
                let Some(RuntimeValue::Object(object)) = Some(receiver) else {
                    return Eval::unknown();
                };
                if object.fields.len() != 1 {
                    return Eval::unknown();
                }
                let Some(RuntimeValue::String(input)) = object.fields.get("$duiUrlSearchParams")
                else {
                    return Eval::unknown();
                };
                let Some(RuntimeValue::String(key)) = Some(key) else {
                    return Eval::unknown();
                };
                match url_search_param(input, key) {
                    Some(Some(value)) => Eval::known(RuntimeValue::String(value)),
                    Some(None) => Eval::known(RuntimeValue::Null),
                    None => Eval::unknown(),
                }
            }
            "url.create" => {
                let Some(input) = values.first() else {
                    return Eval::unknown();
                };
                if values.len() > 2 {
                    return Eval::unknown();
                }
                url_create_pure(input, values.get(1))
                    .map(Eval::known)
                    .unwrap_or_else(Eval::unknown)
            }
            "urlSearchParams" => {
                let input = match values.first() {
                    None | Some(RuntimeValue::Undefined) => String::new(),
                    Some(RuntimeValue::String(input)) => input.clone(),
                    _ => return Eval::unknown(),
                };
                Eval::known(url_params_marker(input))
            }
            "urlSearchParams.get" => {
                let Some(RuntimeValue::Object(object)) = values.first() else {
                    return Eval::unknown();
                };
                if object.fields.len() != 1 {
                    return Eval::unknown();
                }
                let Some(RuntimeValue::String(input)) = object.fields.get("$duiUrlSearchParams")
                else {
                    return Eval::unknown();
                };
                let Some(RuntimeValue::String(key)) = values.get(1) else {
                    return Eval::unknown();
                };
                match url_search_param(input, key) {
                    Some(Some(value)) => Eval::known(RuntimeValue::String(value)),
                    Some(None) => Eval::known(RuntimeValue::Null),
                    None => Eval::unknown(),
                }
            }
            "findIndex" => {
                let Some(items) = values.first().and_then(array_items) else {
                    return Eval::unknown();
                };
                let Some(RuntimeValue::PureFunction(callback)) = values.get(1) else {
                    return Eval::unknown();
                };
                if items.len() > 2048 {
                    return Eval::unknown();
                }
                for (index, item) in items.iter().enumerate() {
                    let mut nested = callback.scope.clone();
                    for (parameter_index, parameter) in callback.parameters.iter().enumerate() {
                        let argument = match parameter_index {
                            0 => Some(Eval::known(item.clone())),
                            1 => Some(Eval::known(RuntimeValue::Number(index as f64))),
                            2 => Some(Eval::known(RuntimeValue::Array(items.clone()))),
                            _ => None,
                        };
                        Self::bind_pure_parameter(&mut nested, parameter, argument);
                    }
                    let result = self.eval_expr(&callback.body, &nested, None, budget);
                    if !result.known {
                        return Eval::unknown();
                    }
                    if truthy(&result.value) {
                        return Eval::known(RuntimeValue::Number(index as f64));
                    }
                }
                Eval::known(RuntimeValue::Number(-1.0))
            }
            "find" | "map" | "filter" | "some" | "every" | "flatMap" => {
                let Some(items) = values.first().and_then(array_items) else {
                    return Eval::unknown();
                };
                let Some(RuntimeValue::PureFunction(callback)) = values.get(1) else {
                    return Eval::unknown();
                };
                if items.len() > 2048 {
                    return Eval::unknown();
                }
                let mut out = Vec::new();
                for (index, item) in items.iter().enumerate() {
                    let mut nested = callback.scope.clone();
                    for (parameter_index, parameter) in callback.parameters.iter().enumerate() {
                        let argument = match parameter_index {
                            0 => Some(Eval::known(item.clone())),
                            1 => Some(Eval::known(RuntimeValue::Number(index as f64))),
                            2 => Some(Eval::known(RuntimeValue::Array(items.clone()))),
                            _ => None,
                        };
                        Self::bind_pure_parameter(&mut nested, parameter, argument);
                    }
                    let result = self.eval_expr(&callback.body, &nested, None, budget);
                    if !result.known {
                        return Eval::unknown();
                    }
                    match name {
                        "find" if truthy(&result.value) => return Eval::known(item.clone()),
                        "some" if truthy(&result.value) => {
                            return Eval::known(RuntimeValue::Bool(true));
                        }
                        "every" if !truthy(&result.value) => {
                            return Eval::known(RuntimeValue::Bool(false));
                        }
                        "map" => out.push(result.value),
                        "flatMap" => match result.value {
                            RuntimeValue::Array(nested) => out.extend(nested),
                            RuntimeValue::LocalArray(nested) => out.extend(nested.borrow().clone()),
                            value => out.push(value),
                        },
                        "filter" if truthy(&result.value) => out.push(item.clone()),
                        _ => {}
                    }
                }
                match name {
                    "find" => Eval::known(RuntimeValue::Undefined),
                    "some" => Eval::known(RuntimeValue::Bool(false)),
                    "every" => Eval::known(RuntimeValue::Bool(true)),
                    _ => Eval::known(RuntimeValue::LocalArray(Rc::new(RefCell::new(out)))),
                }
            }
            "reduce" => {
                let Some(items) = values.first().and_then(array_items) else {
                    return Eval::unknown();
                };
                let Some(RuntimeValue::PureFunction(callback)) = values.get(1) else {
                    return Eval::unknown();
                };
                if items.len() > 2048 {
                    return Eval::unknown();
                }
                let mut index = 0;
                let mut acc = if values.len() > 2 {
                    values[2].clone()
                } else {
                    let Some(first) = items.first() else {
                        return Eval::unknown();
                    };
                    index = 1;
                    first.clone()
                };
                while index < items.len() {
                    let item = &items[index];
                    let mut nested = callback.scope.clone();
                    for (parameter_index, parameter) in callback.parameters.iter().enumerate() {
                        let argument = match parameter_index {
                            0 => Some(Eval::known(acc.clone())),
                            1 => Some(Eval::known(item.clone())),
                            2 => Some(Eval::known(RuntimeValue::Number(index as f64))),
                            3 => Some(Eval::known(RuntimeValue::Array(items.clone()))),
                            _ => None,
                        };
                        Self::bind_pure_parameter(&mut nested, parameter, argument);
                    }
                    let result = self.eval_expr(&callback.body, &nested, None, budget);
                    if !result.known {
                        return Eval::unknown();
                    }
                    acc = result.value;
                    index += 1;
                }
                Eval::known(acc)
            }
            "sort" | "toSorted" => {
                let Some(items) = values.first().and_then(array_items) else {
                    return Eval::unknown();
                };
                if items.len() > 2048 {
                    return Eval::unknown();
                }
                let mut out = items.clone();
                for index in 1..out.len() {
                    let mut cursor = index;
                    while cursor > 0 {
                        let ordering =
                            if let Some(RuntimeValue::PureFunction(callback)) = values.get(1) {
                                let mut nested = callback.scope.clone();
                                for (parameter_index, parameter) in
                                    callback.parameters.iter().enumerate()
                                {
                                    let argument = match parameter_index {
                                        0 => Some(Eval::known(out[cursor - 1].clone())),
                                        1 => Some(Eval::known(out[cursor].clone())),
                                        _ => None,
                                    };
                                    Self::bind_pure_parameter(&mut nested, parameter, argument);
                                }
                                let result = self.eval_expr(&callback.body, &nested, None, budget);
                                if !result.known {
                                    return Eval::unknown();
                                }
                                let Some(number) = runtime_number(&result.value) else {
                                    return Eval::unknown();
                                };
                                if number > 0.0 {
                                    std::cmp::Ordering::Greater
                                } else if number < 0.0 {
                                    std::cmp::Ordering::Less
                                } else {
                                    std::cmp::Ordering::Equal
                                }
                            } else {
                                let (Some(a), Some(b)) =
                                    (js_string(&out[cursor - 1]), js_string(&out[cursor]))
                                else {
                                    return Eval::unknown();
                                };
                                a.cmp(&b)
                            };
                        if ordering != std::cmp::Ordering::Greater {
                            break;
                        }
                        out.swap(cursor - 1, cursor);
                        cursor -= 1;
                    }
                }
                Eval::known(RuntimeValue::LocalArray(Rc::new(RefCell::new(out))))
            }
            "includes" => match values.first() {
                Some(value) if array_items(value).is_some() => {
                    let items = array_items(value).unwrap_or_default();
                    let Some(expected) = values.get(1) else {
                        return Eval::unknown();
                    };
                    Eval::known(RuntimeValue::Bool(
                        items.iter().any(|item| same_json(item, expected)),
                    ))
                }
                Some(RuntimeValue::String(text)) => {
                    let Some(RuntimeValue::String(needle)) = values.get(1) else {
                        return Eval::unknown();
                    };
                    Eval::known(RuntimeValue::Bool(text.contains(needle)))
                }
                _ => Eval::unknown(),
            },
            "indexOf" => {
                let Some(RuntimeValue::String(input)) = values.first() else {
                    return Eval::unknown();
                };
                let Some(RuntimeValue::String(needle)) = values.get(1) else {
                    return Eval::unknown();
                };
                let position = match values.get(2).and_then(runtime_number) {
                    Some(value) if value.is_finite() => value as isize,
                    Some(_) => return Eval::unknown(),
                    None => 0,
                };
                Eval::known(RuntimeValue::Number(
                    string_index_of_utf16(input, needle, position) as f64,
                ))
            }
            "split" => {
                let Some(RuntimeValue::String(input)) = values.first() else {
                    return Eval::unknown();
                };
                let limit = match values.get(2).and_then(runtime_number) {
                    Some(value) if value.is_finite() && value >= 0.0 => Some(value as usize),
                    Some(_) => return Eval::unknown(),
                    None => None,
                };
                match values.get(1) {
                    Some(RuntimeValue::String(separator)) => {
                        string_split_utf16(input, separator, limit)
                            .map(|items| {
                                Eval::known(RuntimeValue::LocalArray(Rc::new(RefCell::new(items))))
                            })
                            .unwrap_or_else(Eval::unknown)
                    }
                    Some(RuntimeValue::Object(object))
                        if matches!(
                            object.fields.get("$duiPureRegex"),
                            Some(RuntimeValue::Bool(true))
                        ) =>
                    {
                        let Some(RuntimeValue::String(pattern)) = object.fields.get("pattern")
                        else {
                            return Eval::unknown();
                        };
                        // Capturing groups are inserted into JavaScript split results, and
                        // empty matches have iterator positions that this subset does not model.
                        // Reject both rather than approximate. ASCII input makes the accepted
                        // escape classes agree between JavaScript and Rust regex semantics.
                        if !input.is_ascii() {
                            return Eval::unknown();
                        }
                        let Some(regex) = regex::Regex::new(pattern).ok() else {
                            return Eval::unknown();
                        };
                        if regex.captures_len() != 1 || regex.is_match("") {
                            return Eval::unknown();
                        }
                        let mut items: Vec<RuntimeValue> = regex
                            .split(input)
                            .map(|part| RuntimeValue::String(part.to_owned()))
                            .collect();
                        if let Some(limit) = limit {
                            items.truncate(limit);
                        }
                        Eval::known(RuntimeValue::LocalArray(Rc::new(RefCell::new(items))))
                    }
                    _ => Eval::unknown(),
                }
            }
            "at" => {
                let Some(RuntimeValue::Number(index)) = values.get(1) else {
                    return Eval::unknown();
                };
                if index.fract() != 0.0 {
                    return Eval::unknown();
                }
                match values.first().map(|value| (value, array_items(value))) {
                    Some((_, Some(items))) => {
                        let len = items.len() as isize;
                        let index = *index as isize;
                        let index = if index < 0 { len + index } else { index };
                        Eval::known(
                            items
                                .get(usize::try_from(index).unwrap_or(usize::MAX))
                                .cloned()
                                .unwrap_or(RuntimeValue::Undefined),
                        )
                    }
                    Some((RuntimeValue::String(text), _)) => {
                        let units: Vec<u16> = text.encode_utf16().collect();
                        let len = units.len() as isize;
                        let index = *index as isize;
                        let index = if index < 0 { len + index } else { index };
                        if index < 0 || index >= len {
                            Eval::known(RuntimeValue::Undefined)
                        } else {
                            String::from_utf16(&units[index as usize..index as usize + 1])
                                .ok()
                                .map(|value| Eval::known(RuntimeValue::String(value)))
                                .unwrap_or_else(Eval::unknown)
                        }
                    }
                    _ => Eval::unknown(),
                }
            }
            "json.stringify" => {
                let Some(value) = values.first() else {
                    return Eval::unknown();
                };
                match json_stringify_pure(value, false) {
                    Some(value) => Eval::known(RuntimeValue::String(value)),
                    None if matches!(value, RuntimeValue::Undefined) => {
                        Eval::known(RuntimeValue::Undefined)
                    }
                    None => Eval::unknown(),
                }
            }
            "join" => {
                let Some(items) = values.first().and_then(array_items) else {
                    return Eval::unknown();
                };
                let separator = match values.get(1) {
                    Some(RuntimeValue::String(value)) => value.clone(),
                    None => ",".into(),
                    _ => return Eval::unknown(),
                };
                let mut parts = Vec::new();
                for item in items {
                    if matches!(item, RuntimeValue::Null | RuntimeValue::Undefined) {
                        parts.push(String::new());
                    } else if let Some(value) = js_string(&item) {
                        parts.push(value);
                    } else {
                        return Eval::unknown();
                    }
                }
                Eval::known(RuntimeValue::String(parts.join(&separator)))
            }
            "slice" => {
                let start = match values.get(1) {
                    Some(RuntimeValue::Number(n)) if n.is_finite() => *n as isize,
                    None => 0,
                    _ => return Eval::unknown(),
                };
                let end = match values.get(2) {
                    Some(RuntimeValue::Number(n)) if n.is_finite() => Some(*n as isize),
                    None => None,
                    _ => return Eval::unknown(),
                };
                match values.first().map(|value| (value, array_items(value))) {
                    Some((_, Some(items))) => {
                        let len = items.len() as isize;
                        let clamp = |value: isize| {
                            if value < 0 {
                                (len + value).max(0)
                            } else {
                                value.min(len)
                            }
                        };
                        let start = clamp(start) as usize;
                        let end = clamp(end.unwrap_or(len)) as usize;
                        Eval::known(RuntimeValue::LocalArray(Rc::new(RefCell::new(
                            if end > start {
                                items[start..end].to_vec()
                            } else {
                                vec![]
                            },
                        ))))
                    }
                    Some((RuntimeValue::String(input), _)) => string_slice_utf16(input, start, end)
                        .map(|value| Eval::known(RuntimeValue::String(value)))
                        .unwrap_or_else(Eval::unknown),
                    _ => Eval::unknown(),
                }
            }
            "reverse" => values
                .first()
                .and_then(array_items)
                .map(|mut items| {
                    items.reverse();
                    Eval::known(RuntimeValue::LocalArray(Rc::new(RefCell::new(items))))
                })
                .unwrap_or_else(Eval::unknown),
            "keys" => match values.first() {
                Some(value) if map_entries(value).is_some() => {
                    let entries = map_entries(value).unwrap_or_default();
                    Eval::known(RuntimeValue::LocalArray(Rc::new(RefCell::new(
                        entries.into_iter().map(|(key, _)| key).collect(),
                    ))))
                }
                Some(RuntimeValue::Object(object))
                    if !object.fields.keys().any(|key| key.starts_with("$dui")) =>
                {
                    Eval::known(RuntimeValue::LocalArray(Rc::new(RefCell::new(
                        object
                            .fields
                            .keys()
                            .cloned()
                            .map(RuntimeValue::String)
                            .collect(),
                    ))))
                }
                _ => Eval::unknown(),
            },
            "objectHas" => match (values.first(), values.get(1)) {
                (Some(RuntimeValue::Object(object)), Some(RuntimeValue::String(key)))
                    if !object.fields.keys().any(|field| field.starts_with("$dui")) =>
                {
                    if object.fields.contains_key(key) {
                        Eval::known(RuntimeValue::Bool(true))
                    } else if object.closed {
                        Eval::known(RuntimeValue::Bool(false))
                    } else {
                        Eval::unknown()
                    }
                }
                _ => Eval::unknown(),
            },
            "size" => match values.first() {
                Some(value) if map_entries(value).is_some() => Eval::known(RuntimeValue::Number(
                    map_entries(value).unwrap_or_default().len() as f64,
                )),
                Some(value) => array_items(value)
                    .map(|items| Eval::known(RuntimeValue::Number(items.len() as f64)))
                    .unwrap_or_else(Eval::unknown),
                None => Eval::unknown(),
            },
            _ => Eval::unknown(),
        }
    }
}
