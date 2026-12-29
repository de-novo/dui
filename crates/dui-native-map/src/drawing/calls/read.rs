//! Recorded arguments of a drawing call. A number that was not recorded reads as
//! NaN and travels through the arithmetic; the finished drawing rejects it once.
use crate::FactValue as V;
use crate::drawing::shapes::Rect;
use crate::foundation::{color::color, fact::Number, number::js_text};
use dui_core::source_model::{DrawBlend, DrawSegment as S};
use serde::de::DeserializeOwned;

/// Why a value gives no commands: the model has no form for it, which the drawing
/// says by name, or the record itself is broken and the whole drawing is refused.
#[derive(Debug)]
pub enum Halt {
    Unmodeled(String),
    Invalid(String),
}
pub type Read<T> = Result<T, Halt>;

pub fn unmodeled<T>(reason: impl Into<String>) -> Read<T> {
    Err(Halt::Unmodeled(reason.into()))
}
pub fn invalid<T>(reason: impl Into<String>) -> Read<T> {
    Err(Halt::Invalid(reason.into()))
}

pub static NOTHING: V = V::Null;

/// A field that is there and not null.
pub fn given<'a>(v: &'a V, key: &str) -> Option<&'a V> {
    v.field(key).filter(|v| **v != V::Null)
}
/// A field, or null, whose own fields are all absent.
pub fn part<'a>(v: &'a V, key: &str) -> &'a V {
    v.field(key).unwrap_or(&NOTHING)
}
pub fn truth(v: &V) -> bool {
    match v {
        V::Null => false,
        V::Bool(b) => *b,
        V::Number(n) => n.value != 0. && !n.value.is_nan(),
        V::Text(s) => !s.is_empty(),
        V::List(_) | V::Record(_) => true,
    }
}
pub fn flag(v: &V, key: &str) -> bool {
    truth(part(v, key))
}
pub fn number(v: &V, key: &str) -> f64 {
    v.field(key).and_then(V::number).unwrap_or(f64::NAN)
}
pub fn number_or(v: &V, key: &str, default: f64) -> f64 {
    given(v, key).map_or(default, |n| n.number().unwrap_or(f64::NAN))
}
pub fn pair_or(v: &V, key: &str, default: f64) -> [f64; 2] {
    let p = part(v, key);
    [number_or(p, "x", default), number_or(p, "y", default)]
}
pub fn text<'a>(v: &'a V, key: &str) -> Option<&'a str> {
    v.field(key)?.text()
}
pub fn text_or<'a>(v: &'a V, key: &str, default: &'a str) -> &'a str {
    given(v, key).map_or(default, |v| v.text().unwrap_or("undefined"))
}
pub fn list<'a>(v: &'a V, key: &str) -> Option<&'a [V]> {
    items(v.field(key)?)
}
pub fn items(v: &V) -> Option<&[V]> {
    if let V::List(items) = v {
        Some(items)
    } else {
        None
    }
}
pub fn has_option(v: &V, name: &str) -> bool {
    list(v, "options").is_some_and(|o| o.iter().any(|o| o.text() == Some(name)))
}

/// A value as the diagnostics have always written it.
pub fn said(v: Option<&V>) -> String {
    match v {
        None => "undefined".into(),
        Some(V::Null) => "null".into(),
        Some(V::Bool(b)) => b.to_string(),
        Some(V::Number(n)) => js_text(n.value),
        Some(V::Text(s)) => s.clone(),
        Some(V::List(l)) => l
            .iter()
            .map(|v| said(Some(v)))
            .collect::<Vec<_>>()
            .join(","),
        Some(V::Record(_)) => "[object Object]".into(),
    }
}

pub fn named<T: DeserializeOwned>(name: &str) -> Option<T> {
    serde_json::from_value(name.into()).ok()
}
/// An enumerated value of the model under its own name.
pub fn choice<T: DeserializeOwned>(v: &V, key: &str, default: &str) -> Read<T> {
    let name = text_or(v, key, default);
    named(name).map_or_else(|| invalid(format!("{key} is {name}")), Ok)
}
/// The blend that a value names. Reported when the model has none of that name.
pub fn blend(v: &V, key: &str) -> Read<DrawBlend> {
    let name = given(v, key).map_or_else(|| "source-over".into(), |v| said(Some(v)));
    named(&name).map_or_else(|| unmodeled(format!("the blend {name} is not modeled")), Ok)
}

/// A rectangle by its four edges.
pub fn edges(v: &V) -> Rect {
    Rect {
        left: number(v, "left"),
        top: number(v, "top"),
        right: number(v, "right"),
        bottom: number(v, "bottom"),
    }
}
/// A rectangle by its edges, or by its corner and its size.
pub fn rect(v: &V) -> Rect {
    let [left, top, right, bottom] =
        crate::drawing::shapes::edges(v).map(|n| n.unwrap_or(f64::NAN));
    Rect {
        left,
        top,
        right,
        bottom,
    }
}
pub fn place(r: Rect) -> [f64; 4] {
    [r.left, r.top, r.right - r.left, r.bottom - r.top]
}
pub fn sized(width: f64, height: f64) -> Rect {
    Rect {
        left: 0.,
        top: 0.,
        right: width,
        bottom: height,
    }
}

pub fn numbers<const N: usize>(v: &V) -> Read<[f64; N]> {
    items(v)
        .filter(|l| l.len() == N)
        .map(|l| std::array::from_fn(|i| l[i].number().unwrap_or(f64::NAN)))
        .map_or_else(|| invalid(format!("expected {N} numbers")), Ok)
}
pub fn ink(v: &V) -> Read<String> {
    color(v).map_or_else(|| invalid("a color was not recorded"), Ok)
}

pub fn num(value: f64) -> V {
    V::Number(Number {
        value,
        whole: false,
    })
}
pub fn word(value: &str) -> V {
    V::Text(value.into())
}
pub fn record<const N: usize>(fields: [(&str, V); N]) -> V {
    V::Record(fields.map(|(k, v)| (k.to_owned(), v)).into())
}
/// The record with some fields replaced or added.
pub fn with<const N: usize>(v: &V, fields: [(&str, V); N]) -> V {
    let mut out = if let V::Record(old) = v {
        old.clone()
    } else {
        vec![]
    };
    for (key, value) in fields {
        out.retain(|(k, _)| k != key);
        out.push((key.to_owned(), value));
    }
    V::Record(out)
}
pub fn without(v: &V, key: &str) -> V {
    let mut out = v.clone();
    if let V::Record(fields) = &mut out {
        fields.retain(|(k, _)| k != key)
    }
    out
}
/// Every field of `more` over those of `v`.
pub fn over(v: &V, more: &V) -> V {
    let V::Record(more) = more else {
        return v.clone();
    };
    more.iter()
        .fold(v.clone(), |v, (k, value)| with(&v, [(k, value.clone())]))
}

/// The points of a recorded list, one record each or their coordinates in turn.
pub fn points(v: Option<&V>) -> Vec<[f64; 2]> {
    let Some(l) = v.and_then(items) else {
        return vec![];
    };
    if l.iter().all(|n| n.number().is_some()) {
        return l
            .as_chunks::<2>()
            .0
            .iter()
            .map(|p| p.each_ref().map(|n| n.number().unwrap_or(f64::NAN)))
            .collect();
    }
    l.iter().map(|p| [number(p, "x"), number(p, "y")]).collect()
}
pub fn start([x, y]: [f64; 2]) -> S {
    S::Move { x, y }
}
pub fn line([x, y]: [f64; 2]) -> S {
    S::Line { x, y }
}
