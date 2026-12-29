//! Records of source values. A missing field stands for an undefined one and
//! `Null` for a null of the source, so `field` and `given` differ on purpose.
use super::{F, Read};
use crate::foundation::number::js_text;

pub(super) trait Put {
    fn put(self) -> Option<F>;
}
impl Put for F {
    fn put(self) -> Option<F> {
        Some(self)
    }
}
impl Put for &F {
    fn put(self) -> Option<F> {
        Some(self.clone())
    }
}
impl Put for f64 {
    fn put(self) -> Option<F> {
        Some(F::numeric(self))
    }
}
impl Put for bool {
    fn put(self) -> Option<F> {
        Some(F::Bool(self))
    }
}
impl Put for &str {
    fn put(self) -> Option<F> {
        Some(F::Text(self.to_owned()))
    }
}
impl Put for String {
    fn put(self) -> Option<F> {
        Some(F::Text(self))
    }
}
impl<T: Put> Put for Vec<T> {
    fn put(self) -> Option<F> {
        Some(F::List(self.into_iter().filter_map(Put::put).collect()))
    }
}
impl<T: Put, const N: usize> Put for [T; N] {
    fn put(self) -> Option<F> {
        Some(F::List(self.into_iter().filter_map(Put::put).collect()))
    }
}
/// A field that is not known is left out of its record.
impl<T: Put> Put for Option<T> {
    fn put(self) -> Option<F> {
        self.and_then(Put::put)
    }
}

/// A record of the fields that are there, in the order given.
macro_rules! rec {
    ($($key:expr => $value:expr),* $(,)?) => {{
        #[allow(unused_mut)]
        let mut fields: Vec<(String, $crate::FactValue)> = Vec::new();
        $(if let Some(value) = $crate::motion::native::value::Put::put($value) {
            fields.push(($key.to_owned(), value));
        })*
        $crate::FactValue::Record(fields)
    }};
}
pub(super) use rec;

/// `base` with the fields of `more` in place of its own.
pub(super) fn with(base: &F, more: F) -> F {
    super::overlay(base, &more)
}
pub(super) fn without(v: &F, names: &[&str]) -> F {
    F::Record(
        v.pairs()
            .iter()
            .filter(|(key, _)| !names.contains(&key.as_str()))
            .cloned()
            .collect(),
    )
}
/// A field that is neither missing nor null.
pub(super) fn given<'a>(v: &'a F, key: &str) -> Option<&'a F> {
    v.field(key).filter(|item| *item != &F::Null)
}
/// The field that `key`, a name in a rule, names among the values.
pub(super) fn named<'a>(values: &'a F, key: &F) -> Option<&'a F> {
    values.field(key.text()?)
}
pub(super) fn is_node(v: Option<&F>) -> bool {
    v.is_some_and(|v| v.string("type").is_some())
}
pub(super) fn is_list(v: Option<&F>) -> bool {
    matches!(v, Some(F::List(_)))
}
pub(super) fn is(v: Option<&F>, flag: bool) -> bool {
    v == Some(&F::Bool(flag))
}
pub(super) fn truth(v: Option<&F>) -> bool {
    match v {
        None | Some(F::Null | F::Bool(false)) => false,
        Some(F::Number(n)) => n.value != 0. && !n.value.is_nan(),
        Some(F::Text(s)) => !s.is_empty(),
        Some(F::Bool(true) | F::List(_) | F::Record(_)) => true,
    }
}
/// The spelling of a value of the source.
pub(super) fn spelled(v: Option<&F>) -> String {
    match v {
        None => "undefined".into(),
        Some(F::Null) => "null".into(),
        Some(F::Text(s)) => s.clone(),
        Some(F::Bool(b)) => b.to_string(),
        Some(F::Number(n)) => js_text(n.value),
        Some(F::Record(_)) => "[object Object]".into(),
        Some(F::List(items)) => items
            .iter()
            .map(|item| match item {
                F::Null => String::new(),
                F::Bool(_) | F::Number(_) | F::Text(_) | F::List(_) | F::Record(_) => {
                    spelled(Some(item))
                }
            })
            .collect::<Vec<_>>()
            .join(","),
    }
}
/// The last part of a dotted name.
pub(super) fn last(v: Option<&F>) -> String {
    tail(&spelled(v)).to_owned()
}
pub(super) fn tail(name: &str) -> &str {
    name.rsplit('.').next().unwrap_or(name)
}
/// The number a source text or switch stands for.
pub(super) fn coerced(v: Option<&F>) -> f64 {
    match v {
        None | Some(F::Record(_)) => f64::NAN,
        Some(F::Null | F::Bool(false)) => 0.,
        Some(F::Bool(true)) => 1.,
        Some(F::Number(n)) => n.value,
        Some(F::Text(s)) => numeral(s.trim()),
        Some(F::List(items)) => match items.as_slice() {
            [] => 0.,
            [one] => coerced(Some(one)),
            [..] => f64::NAN,
        },
    }
}
fn numeral(s: &str) -> f64 {
    let radix = |digits: &str, base| {
        u64::from_str_radix(digits, base).map_or(f64::NAN, |whole| whole as f64)
    };
    match (s, s.get(..2)) {
        ("", _) => 0.,
        ("Infinity" | "+Infinity", _) => f64::INFINITY,
        ("-Infinity", _) => f64::NEG_INFINITY,
        (_, Some("0x" | "0X")) => radix(&s[2..], 16),
        (_, Some("0o" | "0O")) => radix(&s[2..], 8),
        (_, Some("0b" | "0B")) => radix(&s[2..], 2),
        _ if s
            .bytes()
            .all(|b| b.is_ascii_digit() || matches!(b, b'.' | b'e' | b'E' | b'+' | b'-')) =>
        {
            s.parse().unwrap_or(f64::NAN)
        }
        _ => f64::NAN,
    }
}
pub(super) fn finite(v: Option<&F>) -> Option<f64> {
    v.and_then(F::number).filter(|n| n.is_finite())
}
/// The four numbers of a box given as a record.
pub(super) fn sides(v: Option<&F>) -> Option<[f64; 4]> {
    let v = v?;
    let [x, y, w, h] = ["x", "y", "width", "height"].map(|side| finite(v.field(side)));
    Some([x?, y?, w?, h?])
}
/// What crosses into a solver: a number that is not finite is not known there.
pub(super) fn plain(v: F) -> F {
    match v {
        F::Number(n) if !n.value.is_finite() => F::Null,
        F::Number(n) if n.value == 0. => F::numeric(0.),
        F::List(items) => F::List(items.into_iter().map(plain).collect()),
        F::Record(fields) => F::Record(fields.into_iter().map(|(k, v)| (k, plain(v))).collect()),
        F::Null | F::Bool(_) | F::Number(_) | F::Text(_) => v,
    }
}
/// Equal whatever way a number is written.
pub(super) fn same(a: Option<&F>, b: Option<&F>) -> bool {
    a.cloned().map(plain).map(|v| v.to_json()) == b.cloned().map(plain).map(|v| v.to_json())
}
/// Every item through a step that may fail.
pub(super) fn each<'a, T>(
    items: impl IntoIterator<Item = &'a F>,
    run: impl FnMut(&'a F) -> Read<T>,
) -> Read<Vec<T>> {
    items.into_iter().map(run).collect()
}
/// `[0, 1]` as the offsets of a value that stays.
pub(super) fn held(value: &F) -> Vec<F> {
    [0., 1.]
        .map(|offset| rec! {"offset" => offset, "value" => value})
        .to_vec()
}
pub(super) fn way(from: impl Put, to: impl Put) -> Vec<F> {
    vec![
        rec! {"offset" => 0., "value" => from},
        rec! {"offset" => 1., "value" => to},
    ]
}
pub(super) fn count(value: f64) -> F {
    rec! {"kind" => "number", "value" => value}
}
pub(super) fn keyword(value: &str) -> F {
    rec! {"kind" => "keyword", "value" => value}
}
pub(super) fn px(value: f64) -> F {
    rec! {"value" => value, "unit" => "px"}
}
pub(super) fn length(value: impl Put, unit: &str) -> F {
    rec! {"kind" => "length", "value" => value, "unit" => unit}
}
pub(super) fn transform(operations: Vec<F>) -> F {
    rec! {"kind" => "transforms", "operations" => operations}
}
pub(super) fn moved(x: f64, y: f64) -> F {
    transform(vec![rec! {"translate" => rec!{"x" => px(x), "y" => px(y)}}])
}
pub(super) fn scaled(x: f64, y: f64) -> F {
    transform(vec![rec! {"scale" => rec!{"x" => x, "y" => y}}])
}
/// The same distance as the host's `Math.hypot`: scaled, with a compensated sum.
pub(super) fn hypot(parts: &[f64]) -> f64 {
    let largest = parts.iter().fold(0_f64, |most, part| most.max(part.abs()));
    if parts.iter().any(|part| part.is_nan()) {
        return f64::NAN;
    }
    if largest == 0. || largest.is_infinite() {
        return largest;
    }
    let (mut sum, mut error) = (0., 0.);
    for part in parts {
        let share = part.abs() / largest;
        let term = share * share - error;
        let next = sum + term;
        error = (next - sum) - term;
        sum = next;
    }
    f64::sqrt(sum) * largest
}
/// The host rounds a tie up.
pub(super) fn nearest(x: f64) -> f64 {
    let low = x.floor();
    if x - low >= 0.5 { low + 1. } else { low }
}
