//! Built-in functions an expression may call, and the callbacks they run.

use super::state::Expander;
use crate::runtime::builtin;
use crate::runtime::js_string::js_string;
use crate::runtime::js_value::{array_items, runtime_number, truthy};
use crate::runtime::value::{Eval, PureFunction, RuntimeValue as V};
use std::rc::Rc;

/// The most items a list may have to be read one by one.
const MAX_ITEMS: usize = 2048;

pub(super) fn bounded_items(value: &V) -> Option<Vec<V>> {
    array_items(value).filter(|items| items.len() <= MAX_ITEMS)
}

fn items_and_callback(values: &[V]) -> Option<(Vec<V>, &Rc<PureFunction>)> {
    let [list, V::PureFunction(callback), ..] = values else {
        return None;
    };
    Some((bounded_items(list)?, callback))
}

impl<'a> Expander<'a> {
    pub(super) fn eval_builtin(
        &mut self,
        name: &str,
        values: &[V],
        budget: &mut usize,
    ) -> Option<V> {
        match name {
            "find" => self.search(values, budget, V::Undefined, |_, item, result| {
                truthy(&result).then(|| item.clone())
            }),
            "findIndex" => self.search(values, budget, V::Number(-1.0), |index, _, result| {
                truthy(&result).then_some(V::Number(index as f64))
            }),
            "some" => self.search(values, budget, V::Bool(false), |_, _, result| {
                truthy(&result).then_some(V::Bool(true))
            }),
            "every" => self.search(values, budget, V::Bool(true), |_, _, result| {
                (!truthy(&result)).then_some(V::Bool(false))
            }),
            "map" => self.collect(values, budget, |out, _, result| out.push(result)),
            "filter" => self.collect(values, budget, |out, item, result| {
                if truthy(&result) {
                    out.push(item.clone());
                }
            }),
            "flatMap" => self.collect(values, budget, |out, _, result| {
                match array_items(&result) {
                    Some(items) => out.extend(items),
                    None => out.push(result),
                }
            }),
            "reduce" => self.reduce(values, budget),
            "sort" | "toSorted" => self.sort(values, budget),
            _ => builtin::call(name, values),
        }
    }

    fn call_back(
        &mut self,
        callback: &PureFunction,
        argument: impl Fn(usize) -> Option<V>,
        budget: &mut usize,
    ) -> Option<V> {
        let mut nested = callback.scope.clone();
        for (index, parameter) in callback.parameters.iter().enumerate() {
            Self::bind_pure_parameter(&mut nested, parameter, argument(index).map(Eval::known));
        }
        self.eval_expr(&callback.body, &nested, None, budget)
            .proven()
    }

    /// The first answer `found` gives for an item and what the callback returned for it.
    fn search(
        &mut self,
        values: &[V],
        budget: &mut usize,
        otherwise: V,
        mut found: impl FnMut(usize, &V, V) -> Option<V>,
    ) -> Option<V> {
        let (items, callback) = items_and_callback(values)?;
        for (index, item) in items.iter().enumerate() {
            let argument = |parameter: usize| match parameter {
                0 => Some(item.clone()),
                1 => Some(V::Number(index as f64)),
                2 => Some(V::Array(items.clone())),
                _ => None,
            };
            let result = self.call_back(callback, argument, budget)?;
            if let Some(answer) = found(index, item, result) {
                return Some(answer);
            }
        }
        Some(otherwise)
    }

    fn collect(
        &mut self,
        values: &[V],
        budget: &mut usize,
        add: impl Fn(&mut Vec<V>, &V, V),
    ) -> Option<V> {
        let mut out = Vec::new();
        self.search(values, budget, V::Undefined, |_, item, result| {
            add(&mut out, item, result);
            None
        })?;
        Some(V::local_array(out))
    }

    fn reduce(&mut self, values: &[V], budget: &mut usize) -> Option<V> {
        let (items, callback) = items_and_callback(values)?;
        let (mut total, start) = match values.get(2) {
            Some(initial) => (initial.clone(), 0),
            None => (items.first()?.clone(), 1),
        };
        for (index, item) in items.iter().enumerate().skip(start) {
            let argument = |parameter: usize| match parameter {
                0 => Some(total.clone()),
                1 => Some(item.clone()),
                2 => Some(V::Number(index as f64)),
                3 => Some(V::Array(items.clone())),
                _ => None,
            };
            total = self.call_back(callback, argument, budget)?;
        }
        Some(total)
    }

    /// A stable insertion sort, so the comparisons a program sees are deterministic.
    fn sort(&mut self, values: &[V], budget: &mut usize) -> Option<V> {
        let mut out = bounded_items(values.first()?)?;
        for index in 1..out.len() {
            for cursor in (1..=index).rev() {
                let (left, right) = (&out[cursor - 1], &out[cursor]);
                if !self.sorts_after(values.get(1), left, right, budget)? {
                    break;
                }
                out.swap(cursor - 1, cursor);
            }
        }
        Some(V::local_array(out))
    }

    fn sorts_after(
        &mut self,
        comparator: Option<&V>,
        left: &V,
        right: &V,
        budget: &mut usize,
    ) -> Option<bool> {
        let Some(V::PureFunction(callback)) = comparator else {
            return Some(js_string(left)? > js_string(right)?);
        };
        let argument = |parameter: usize| match parameter {
            0 => Some(left.clone()),
            1 => Some(right.clone()),
            _ => None,
        };
        let order = self.call_back(callback, argument, budget)?;
        Some(runtime_number(&order)? > 0.0)
    }
}
