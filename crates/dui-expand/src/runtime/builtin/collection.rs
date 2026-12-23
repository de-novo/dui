//! Built-ins of arrays, sets and maps, and those that arrays share with strings.

use crate::runtime::js_string::string_slice_utf16;
use crate::runtime::js_url::{map_entries, spread_items};
use crate::runtime::js_value::{array_items, pair_items, same_json};
use crate::runtime::value::RuntimeValue as V;
use std::cell::RefCell;
use std::rc::Rc;

fn has(items: &[V], value: &V) -> bool {
    items.iter().any(|item| same_json(item, value))
}

pub(super) fn array(values: &[V]) -> V {
    let mut out = Vec::new();
    for value in values {
        match spread_items(value) {
            Some(items) => out.extend(items.iter().cloned()),
            None => out.push(value.clone()),
        }
    }
    V::local_array(out)
}

pub(super) fn set(values: &[V]) -> Option<V> {
    let mut out = Vec::new();
    if let Some(value) = values.first() {
        for item in array_items(value)? {
            if !has(&out, &item) {
                out.push(item);
            }
        }
    }
    Some(V::local_array(out))
}

pub(super) fn set_add(values: &[V]) -> Option<V> {
    let [set, value, ..] = values else {
        return None;
    };
    let mut items = array_items(set)?;
    if !has(&items, value) {
        items.push(value.clone());
    }
    Some(V::local_array(items))
}

pub(super) fn set_has(values: &[V]) -> Option<V> {
    let [receiver, value, ..] = values else {
        return None;
    };
    let found = match map_entries(receiver) {
        Some(entries) => entries.iter().any(|(key, _)| same_json(key, value)),
        None => has(&array_items(receiver)?, value),
    };
    Some(V::Bool(found))
}

pub(super) fn map_create(values: &[V]) -> Option<V> {
    let mut out: Vec<(V, V)> = Vec::new();
    if let Some(value) = values.first() {
        for entry in array_items(value)? {
            let (key, value) = pair_items(&entry)?;
            match out.iter_mut().find(|(known, _)| same_json(known, &key)) {
                Some((_, existing)) => *existing = value,
                None => out.push((key, value)),
            }
        }
    }
    Some(V::LocalMap(Rc::new(RefCell::new(out))))
}

/// `None` when the receiver is no map.
pub(super) fn map_get(values: &[V]) -> Option<V> {
    let [receiver, key, ..] = values else {
        return None;
    };
    let entries = map_entries(receiver)?.into_iter();
    let value = entries
        .filter(|(known, _)| same_json(known, key))
        .map(|(_, value)| value)
        .next();
    Some(value.unwrap_or(V::Undefined))
}

pub(super) fn includes(values: &[V]) -> Option<V> {
    let [receiver, wanted, ..] = values else {
        return None;
    };
    if let Some(items) = array_items(receiver) {
        return Some(V::Bool(has(&items, wanted)));
    }
    let (V::String(text), V::String(part)) = (receiver, wanted) else {
        return None;
    };
    Some(V::Bool(text.contains(part)))
}

pub(super) fn at(values: &[V]) -> Option<V> {
    let [receiver, V::Number(index), ..] = values else {
        return None;
    };
    if index.fract() != 0.0 {
        return None;
    }
    let position = |len: usize| {
        let index = *index as isize;
        let index = if index < 0 {
            len as isize + index
        } else {
            index
        };
        usize::try_from(index).ok().filter(|index| *index < len)
    };
    if let Some(items) = array_items(receiver) {
        let item = position(items.len()).map(|index| items[index].clone());
        return Some(item.unwrap_or(V::Undefined));
    }
    let V::String(text) = receiver else {
        return None;
    };
    let units: Vec<u16> = text.encode_utf16().collect();
    match position(units.len()) {
        Some(index) => String::from_utf16(&units[index..=index])
            .ok()
            .map(V::String),
        None => Some(V::Undefined),
    }
}

pub(super) fn slice(values: &[V]) -> Option<V> {
    let bound = |index: usize| match values.get(index) {
        Some(V::Number(bound)) if bound.is_finite() => Some(Some(*bound as isize)),
        None => Some(None),
        Some(_) => None,
    };
    let (start, end) = (bound(1)?.unwrap_or(0), bound(2)?);
    let receiver = values.first()?;
    if let Some(items) = array_items(receiver) {
        let len = items.len() as isize;
        let clamp = |bound: isize| {
            if bound < 0 {
                (len + bound).max(0) as usize
            } else {
                bound.min(len) as usize
            }
        };
        let (start, end) = (clamp(start), clamp(end.unwrap_or(len)));
        let part = items.get(start..end).unwrap_or_default();
        return Some(V::local_array(part.to_vec()));
    }
    let V::String(input) = receiver else {
        return None;
    };
    string_slice_utf16(input, start, end).map(V::String)
}

pub(super) fn reverse(values: &[V]) -> Option<V> {
    let mut items = array_items(values.first()?)?;
    items.reverse();
    Some(V::local_array(items))
}

pub(super) fn size(values: &[V]) -> Option<V> {
    let receiver = values.first()?;
    let size = match map_entries(receiver) {
        Some(entries) => entries.len(),
        None => array_items(receiver)?.len(),
    };
    Some(V::Number(size as f64))
}
