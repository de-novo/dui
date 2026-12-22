//! Owns the ECMAScript methods of arrays, element lists and strings.

use super::{
    host_methods::text_arg,
    interpreter::Interpreter,
    value::{V, js_string_value, numeric, truthiness},
};
use std::{cell::RefCell, rc::Rc};

impl<'a> Interpreter<'a> {
    /// Calls an array method. `None` means the model does not know the method.
    pub(super) fn array_method(
        &mut self,
        items: &Rc<RefCell<Vec<V<'a>>>>,
        method: &str,
        args: Vec<V<'a>>,
    ) -> Option<V<'a>> {
        Some(match method {
            "entries" | "keys" | "values" => list_iterator(&items.borrow(), method)?,
            "push" => {
                items.borrow_mut().extend(args);
                V::Number(items.borrow().len() as f64)
            }
            "join" => {
                let separator = text_arg(&args, 0).unwrap_or_else(|| ",".into());
                let parts: Option<Vec<String>> =
                    items.borrow().iter().map(js_string_value).collect();
                parts.map_or_else(
                    || V::unknown("unproven array join item"),
                    |parts| V::String(parts.join(&separator)),
                )
            }
            "find" | "forEach" | "map" | "filter" | "some" | "every" => {
                match args.into_iter().next() {
                    Some(callback) => self.visit_items(items, method, &callback),
                    None => V::unknown("array callback missing"),
                }
            }
            _ => return None,
        })
    }

    fn visit_items(
        &mut self,
        items: &Rc<RefCell<Vec<V<'a>>>>,
        method: &str,
        callback: &V<'a>,
    ) -> V<'a> {
        let snapshot = items.borrow().clone();
        let mut kept = Vec::new();
        for (index, item) in snapshot.into_iter().enumerate() {
            let result = self.call_function(
                callback.clone(),
                vec![
                    item.clone(),
                    V::Number(index as f64),
                    V::Array(items.clone()),
                ],
            );
            if method == "map" {
                kept.push(result);
                continue;
            }
            if method == "forEach" {
                continue;
            }
            let Some(accepted) = truthiness(&result) else {
                return V::unknown(format!("unproven array {method} predicate"));
            };
            match (method, accepted) {
                ("find", true) => return item,
                ("some", true) => return V::Bool(true),
                ("every", false) => return V::Bool(false),
                ("filter", true) => kept.push(item),
                _ => {}
            }
        }
        match method {
            "map" | "filter" => V::array(kept),
            "some" => V::Bool(false),
            "every" => V::Bool(true),
            _ => V::Undefined,
        }
    }
}

/// The items `entries`, `keys` or `values` iterate over.
pub(super) fn list_iterator<'a>(items: &[V<'a>], method: &str) -> Option<V<'a>> {
    let position = |index: usize| V::Number(index as f64);
    Some(V::array(match method {
        "entries" => items
            .iter()
            .enumerate()
            .map(|(index, item)| V::array(vec![position(index), item.clone()]))
            .collect(),
        "keys" => (0..items.len()).map(position).collect(),
        "values" => items.to_vec(),
        _ => return None,
    }))
}

pub(super) fn string_method<'a>(text: &str, method: &str, args: &[V<'a>]) -> Option<V<'a>> {
    let first = || text_arg(args, 0);
    Some(match method {
        "split" => V::array(
            text.split(&first()?)
                .map(|part| V::String(part.into()))
                .collect(),
        ),
        "trim" => V::String(text.trim().into()),
        "toLowerCase" => V::String(text.to_lowercase()),
        "toUpperCase" => V::String(text.to_uppercase()),
        "startsWith" => V::Bool(text.starts_with(&first()?)),
        "endsWith" => V::Bool(text.ends_with(&first()?)),
        "includes" => V::Bool(text.contains(&first()?)),
        "slice" => V::String(slice(text, args)),
        _ => return None,
    })
}

fn slice(text: &str, args: &[V<'_>]) -> String {
    let chars: Vec<char> = text.chars().collect();
    let start = args.first().and_then(numeric).unwrap_or(0.0) as isize;
    let start = if start < 0 {
        chars.len().saturating_sub((-start) as usize)
    } else {
        (start as usize).min(chars.len())
    };
    let end = match args.get(1).and_then(numeric) {
        Some(end) if end >= 0.0 => (end as usize).min(chars.len()),
        Some(end) => chars.len().saturating_sub((-end as isize) as usize),
        None => chars.len(),
    };
    chars[start.min(end)..end.max(start.min(end))]
        .iter()
        .collect()
}
