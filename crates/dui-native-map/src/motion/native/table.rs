//! Rules, arguments and gaps, and the calls into the solvers. The solvers see
//! finite numbers only.
use super::value::{crossing, is_known, plain, rec, spelled};
use super::{F, Read, assembly, prepare, scroll, solvers};
use crate::motion::{arguments, numeric, rule};
use solvers::{Solver, sample};

pub(super) const FINAL: &str = "A motion value is not known";

pub(super) fn gap<T>(key: &str) -> Read<T> {
    Err(crate::motion::gap(key, ""))
}
pub(super) fn gap_at<T>(key: &str, detail: impl AsRef<str>) -> Read<T> {
    Err(crate::motion::gap(key, detail.as_ref()))
}
/// A gap that names a value of the source where it has one.
pub(super) fn gap_of<T>(key: &str, detail: Option<&F>) -> Read<T> {
    if super::value::truth(detail) {
        gap_at(key, spelled(detail))
    } else {
        gap(key)
    }
}
pub(super) trait Known<T> {
    fn or_gap(self, key: &str) -> Read<T>;
    fn or_gap_at(self, key: &str, detail: impl AsRef<str>) -> Read<T>;
}
impl<T> Known<T> for Option<T> {
    fn or_gap(self, key: &str) -> Read<T> {
        self.map_or_else(|| gap(key), Ok)
    }
    fn or_gap_at(self, key: &str, detail: impl AsRef<str>) -> Read<T> {
        self.map_or_else(|| gap_at(key, detail), Ok)
    }
}

pub(super) fn rule_of(platform: &str, group: &str, name: &str) -> Read<Option<F>> {
    rule(platform, group, name)
}
pub(super) fn arguments_of(rule: &F, given: Option<&F>) -> Read<F> {
    arguments::resolve(rule, given.unwrap_or(&F::Null))
}
/// The arguments of a call of the source. One that it leaves unset on purpose has no default.
pub(super) fn arguments_from(rule: &F, node: &F) -> Read<F> {
    let mut values = arguments_of(rule, node.field("arguments"))?;
    for key in node.at("unset").items().iter().filter_map(F::text) {
        values.assign(rule.at("rename").string(key).unwrap_or(key), None);
    }
    Ok(values)
}
/// A call with its arguments, of which one may be left unset on purpose.
pub(super) fn call_of(name: Option<&F>, arguments: Vec<(String, Option<F>)>) -> F {
    let mut given = rec! {};
    let mut unset = Vec::new();
    for (key, value) in arguments {
        match value {
            Some(value) => given.put(&key, value),
            None => {
                given.assign(&key, None);
                unset.push(key);
            }
        }
    }
    let unset = (!unset.is_empty()).then_some(unset);
    rec! {"type" => name, "arguments" => given, "unset" => unset}
}
pub(super) fn number_of(platform: &str, value: Option<&F>, what: &str) -> Read<f64> {
    match value.and_then(F::number) {
        Some(n) if n == f64::INFINITY || n.is_finite() => Ok(n),
        Some(_) => gap_at(FINAL, what),
        None => numeric(platform, &plain(value.cloned().unwrap_or(F::Null)), what),
    }
}
pub(super) fn list_of<'a>(values: &'a F, name: &str) -> Read<&'a [F]> {
    match values.field(name) {
        Some(F::List(items)) => Ok(items),
        _ => gap_at("The list is not known", name),
    }
}

/// A list that may be missing. Any other value in its place is no empty list, and an unknown
/// item is not one item less.
pub(super) fn list_in<'a>(values: &'a F, name: &str) -> Read<&'a [F]> {
    if !values.has(name) {
        return Ok(&[]);
    }
    let items = list_of(values, name)?;
    if items.iter().all(is_known) {
        Ok(items)
    } else {
        gap_at("An item of the list is not known", name)
    }
}

pub(super) fn prep(action: prepare::Action, input: F) -> Read<F> {
    action.read(&plain(input)).map(plain_reply)
}
pub(super) fn plan(action: assembly::Action, input: F) -> Read<F> {
    action.read(&crossing(input)).map(plain_reply)
}
pub(super) fn scrolling(action: scroll::Action, input: F) -> Read<F> {
    action.read(&plain(input)).map(plain_reply)
}
/// A reply loses its numbers that are not finite in the same way, but keeps
/// the sign of a zero.
pub(super) fn plain_reply(v: F) -> F {
    match v {
        F::Number(n) if !n.value.is_finite() => F::Null,
        F::List(items) => F::List(items.into_iter().map(plain_reply).collect()),
        F::Record(fields) => F::Record(
            fields
                .into_iter()
                .map(|(k, v)| (k, plain_reply(v)))
                .collect(),
        ),
        F::Null | F::Bool(_) | F::Number(_) | F::Text(_) => v,
    }
}

/// The scalar functions of the host that records the platform animations.
#[derive(Clone, Copy)]
pub struct Math {
    pub sin_cos: fn(f64) -> (f64, f64),
    pub exp: fn(f64) -> f64,
    pub log: fn(f64) -> f64,
    pub pow: fn(f64, f64) -> f64,
}
impl Default for Math {
    fn default() -> Self {
        Self {
            sin_cos: f64::sin_cos,
            exp: f64::exp,
            log: f64::ln,
            pow: f64::powf,
        }
    }
}
impl Math {
    pub(super) fn sin(self, x: f64) -> f64 {
        (self.sin_cos)(x).0
    }
    pub(super) fn cos(self, x: f64) -> f64 {
        (self.sin_cos)(x).1
    }
    pub(super) fn solve(self, solver: Solver, input: F) -> Read<F> {
        solver.solve(&plain(input), self.sin_cos).map(plain_reply)
    }
    pub(super) fn sample(self, action: sample::Action, input: F) -> Read<F> {
        action
            .run_with_power(&plain(input), self.sin_cos, self.exp, self.log, self.pow)
            .map(plain_reply)
    }
}

/// The values that a solver rule names.
pub(super) fn solver_values(rule: &F, values: &F) -> F {
    let mut out = rec! {};
    for (_, name) in rule.pairs() {
        let Some(name) = name.text() else { continue };
        if let Some(value) = values.field(name) {
            out.put(
                name,
                match value {
                    F::Text(_) | F::Number(_) | F::Bool(_) => value.clone(),
                    F::Null | F::List(_) | F::Record(_) => F::Null,
                },
            );
        }
    }
    out
}
