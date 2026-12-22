//! Built-in functions an expression may call with values alone. `None` is an unknown result.

mod collection;
mod number;
mod object;
mod text;

use super::js_number::{js_number, json_stringify_pure};
use super::js_string::js_string;
use super::js_url::{spread_marker, url_create_pure, url_params_marker, url_search_param};
use super::js_value::{array_items, truthy};
use super::value::RuntimeValue;
use RuntimeValue as V;

pub(crate) fn call(name: &str, values: &[V]) -> Option<V> {
    let first = values.first();
    match name {
        "encodeURIComponent" => text::encode_uri_component(values),
        "trim" => text::map(values, |text| Some(text.trim().to_owned())),
        "toLowerCase" => text::map_ascii(values, str::to_ascii_lowercase),
        "toUpperCase" => text::map_ascii(values, str::to_ascii_uppercase),
        "startsWith" => text::test(values, |text, part| text.starts_with(part)),
        "endsWith" => text::test(values, |text, part| text.ends_with(part)),
        "charAt" => text::char_at(values),
        "indexOf" => text::index_of(values),
        "replace" => text::replace(values),
        "match" => text::matches(values),
        "regexTest" => text::regex_test(values),
        "split" => text::split(values),
        "join" => text::join(values),
        "string" => js_string(first?).map(V::String),
        "json.stringify" => json_stringify(first?),

        "nan" => Some(V::Number(f64::NAN)),
        "infinity" => Some(V::Number(f64::INFINITY)),
        "number" => js_number(first?).map(V::Number),
        "number.toFixed" => number::to_fixed(values),
        "number.isInteger" => {
            js_number(first?).map(|number| V::Bool(number.is_finite() && number.fract() == 0.0))
        }
        "number.isFinite" => js_number(first?).map(|number| V::Bool(number.is_finite())),
        "round" | "math.round" => number::map_finite(values, number::round_half_up),
        "math.abs" => number::map_finite(values, f64::abs),
        "math.ceil" => number::map_finite(values, f64::ceil),
        "math.floor" => number::map_finite(values, f64::floor),
        "math.sqrt" => number::map_finite(values, f64::sqrt),
        "math.min" => number::extreme(values, f64::INFINITY, f64::min),
        "math.max" => number::extreme(values, f64::NEG_INFINITY, f64::max),
        "math.hypot" => number::hypot(values),

        "boolean" => first.map(|value| V::Bool(truthy(value))),
        "array.isArray" => {
            first.map(|value| V::Bool(matches!(value, V::Array(_) | V::LocalArray(_))))
        }
        "spread" => array_items(first?).map(spread_marker),
        "array" => Some(collection::array(values)),
        "set" => collection::set(values),
        "setAdd" => collection::set_add(values),
        "setHas" => collection::set_has(values),
        "map.create" => collection::map_create(values),
        "get" => collection::map_get(values).or_else(|| url_params_get(values)),
        "includes" => collection::includes(values),
        "at" => collection::at(values),
        "slice" => collection::slice(values),
        "reverse" => collection::reverse(values),
        "size" => collection::size(values),

        "keys" => object::keys(values),
        "object" => object::merge(values),
        "objectSet" => object::set(values),
        "objectEntry" => object::entry(values),
        "objectHas" => object::has(values),
        "react.createElement" | "react.jsx" => object::create_element(values),

        "url.create" if values.len() <= 2 => url_create_pure(first?, values.get(1)),
        "urlSearchParams" => match first {
            None | Some(V::Undefined) => Some(url_params_marker(String::new())),
            Some(V::String(input)) => Some(url_params_marker(input.clone())),
            Some(_) => None,
        },
        "urlSearchParams.get" => url_params_get(values),
        _ => None,
    }
}

fn json_stringify(value: &V) -> Option<V> {
    match json_stringify_pure(value, false) {
        Some(text) => Some(V::String(text)),
        None => matches!(value, V::Undefined).then_some(V::Undefined),
    }
}

fn url_params_get(values: &[V]) -> Option<V> {
    let [V::Object(object), V::String(key), ..] = values else {
        return None;
    };
    if object.fields.len() != 1 {
        return None;
    }
    let Some(V::String(input)) = object.fields.get("$duiUrlSearchParams") else {
        return None;
    };
    Some(url_search_param(input, key)?.map_or(V::Null, V::String))
}
