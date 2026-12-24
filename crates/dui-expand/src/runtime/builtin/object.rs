//! Built-ins of objects and elements.

use crate::runtime::element::runtime_element;
use crate::runtime::js_url::map_entries;
use crate::runtime::js_value::has_own;
use crate::runtime::style_input::merged_excluded_keys;
use crate::runtime::value::{RuntimeObject, RuntimeValue as V};
use std::collections::BTreeMap;
use std::rc::Rc;

/// Whether an object is one of the program, not a marker for another kind of value.
fn is_plain(object: &RuntimeObject) -> bool {
    !object.fields.keys().any(|key| key.starts_with("$dui"))
}

pub(super) fn keys(values: &[V]) -> Option<V> {
    let receiver = values.first()?;
    if let Some(entries) = map_entries(receiver) {
        let keys = entries.into_iter().map(|(key, _)| key);
        return Some(V::local_array(keys.collect()));
    }
    let V::Object(object) = receiver else {
        return None;
    };
    let keys = || object.fields.keys().cloned().map(V::String).collect();
    is_plain(object).then(|| V::local_array(keys()))
}

pub(super) fn has(values: &[V]) -> Option<V> {
    let [V::Object(object), V::String(key), ..] = values else {
        return None;
    };
    if !is_plain(object) {
        return None;
    }
    has_own(object, key).map(V::Bool)
}

/// JavaScript object spread is a left-to-right own-key merge. Nullish spread inputs are
/// ignored (ES2018, object spread semantics); other values than objects stay unknown.
pub(super) fn merge(values: &[V]) -> Option<V> {
    let mut fields = BTreeMap::new();
    let mut closed = true;
    let mut inputs = Vec::new();
    for value in values {
        match value {
            V::Null | V::Undefined | V::Bool(_) | V::Number(_) => {}
            V::Object(object) => {
                closed &= object.closed;
                fields.extend(object.fields.clone());
                inputs.push(object.clone());
            }
            _ => return None,
        }
    }
    let excluded_keys = merged_excluded_keys(inputs.iter(), &fields, closed);
    Some(V::Object(Rc::new(RuntimeObject {
        excluded_keys,
        fields,
        closed,
    })))
}

pub(super) fn set(values: &[V]) -> Option<V> {
    let [V::Object(object), V::String(key), value, ..] = values else {
        return None;
    };
    if !is_plain(object) {
        return None;
    }
    let mut object = (**object).clone();
    object.fields.insert(key.clone(), value.clone());
    object.excluded_keys.remove(key);
    Some(V::Object(Rc::new(object)))
}

/// An object of one property.
pub(super) fn entry(values: &[V]) -> Option<V> {
    let [key, value, ..] = values else {
        return None;
    };
    let key = match key {
        V::String(key) => key.clone(),
        V::Number(key) if key.fract() == 0.0 && key.is_finite() => (*key as u64).to_string(),
        _ => return None,
    };
    Some(V::closed_object(BTreeMap::from([(key, value.clone())])))
}

pub(super) fn create_element(values: &[V]) -> Option<V> {
    let [tag, props, children, ..] = values else {
        return None;
    };
    let mut fields = match props {
        V::Null | V::Undefined => BTreeMap::new(),
        V::Object(object) => object.fields.clone(),
        _ => return None,
    };
    // createElement copies children onto the props object. The automatic runtime
    // supplies them there already; the third compiled operand is undefined for it.
    if !matches!(children, V::Undefined) {
        fields.insert("children".into(), children.clone());
    }
    Some(runtime_element(tag.clone(), V::closed_object(fields)))
}
