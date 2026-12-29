//! Tables of the Apple looks as plain Rust values. The builders write records in the order in which
//! the recorded table lists their fields, and register tokens and glyphs in the order they run.
use crate::{builders, channels, near, nearest, over, round, tint};
use dui_native_map::foundation::fact::FactValue as F;

pub(crate) mod accessory;
pub(crate) mod facts;
pub(crate) mod fills;
pub(crate) mod lines;
pub(crate) mod states;
pub(crate) mod tints;
pub(crate) mod written;
pub(crate) use facts::{Facts, Shade, System};

pub(crate) type Read<T> = Result<T, String>;
/// A color in the light and in the dark scheme.
pub(crate) type Pair = [String; 2];
pub(crate) const SCHEMES: [&str; 2] = ["light", "dark"];

/// What can stand in a record or a list. An absent option writes nothing.
pub(crate) trait Value: Sized {
    fn fact(self) -> Option<F>;
    fn append(self, items: &mut Vec<F>) {
        items.extend(self.fact());
    }
}
impl Value for F {
    fn fact(self) -> Option<F> {
        Some(self)
    }
}
impl Value for &F {
    fn fact(self) -> Option<F> {
        Some(self.clone())
    }
}
impl Value for &str {
    fn fact(self) -> Option<F> {
        Some(F::Text(self.to_owned()))
    }
}
impl Value for String {
    fn fact(self) -> Option<F> {
        Some(F::Text(self))
    }
}
impl Value for &String {
    fn fact(self) -> Option<F> {
        self.as_str().fact()
    }
}
impl Value for f64 {
    fn fact(self) -> Option<F> {
        Some(F::numeric(self))
    }
}
impl Value for i32 {
    fn fact(self) -> Option<F> {
        f64::from(self).fact()
    }
}
impl Value for bool {
    fn fact(self) -> Option<F> {
        Some(F::Bool(self))
    }
}
impl Value for &Pair {
    fn fact(self) -> Option<F> {
        Some(F::object([
            ("light", text(&self[0])),
            ("dark", text(&self[1])),
        ]))
    }
}
impl<T: Value> Value for Option<T> {
    fn fact(self) -> Option<F> {
        self.and_then(Value::fact)
    }
}
impl<T: Value> Value for Vec<T> {
    fn fact(self) -> Option<F> {
        Some(F::List(self.into_iter().filter_map(Value::fact).collect()))
    }
}
impl<T: Value, const N: usize> Value for [T; N] {
    fn fact(self) -> Option<F> {
        self.into_iter().collect::<Vec<_>>().fact()
    }
}
/// Every item of a list in place of the list itself.
pub(crate) struct Each<T>(pub T);
impl<T: Value> Value for Each<T> {
    fn fact(self) -> Option<F> {
        self.0.fact()
    }
    fn append(self, items: &mut Vec<F>) {
        if let Some(F::List(list)) = self.fact() {
            items.extend(list);
        }
    }
}

/// A record: `name: value`, `"any name": value`, `[computed]: value`, and `_: record` for the
/// fields of another record.
macro_rules! obj {
    ($($key:tt : $value:expr),* $(,)?) => {{
        #[allow(unused_mut)]
        let mut record = dui_native_map::foundation::fact::FactValue::object([]);
        $(obj!(@ record $key $value);)*
        record
    }};
    (@ $record:ident _ $value:expr) => { $crate::native::spread(&mut $record, &$value) };
    (@ $record:ident [$key:expr] $value:expr) => { $crate::native::write(&mut $record, &$key, $value) };
    (@ $record:ident $key:literal $value:expr) => { $crate::native::write(&mut $record, $key, $value) };
    (@ $record:ident $key:ident $value:expr) => { $crate::native::write(&mut $record, stringify!($key), $value) };
}
/// A list of values of any kind; `Each` puts in the items of another list.
macro_rules! arr {
    ($($item:expr),* $(,)?) => {{
        #[allow(unused_mut)]
        let mut items = Vec::new();
        $($crate::native::Value::append($item, &mut items);)*
        dui_native_map::foundation::fact::FactValue::List(items)
    }};
}
pub(crate) use {arr, obj};

pub(crate) fn write(record: &mut F, key: &str, value: impl Value) {
    if let Some(value) = value.fact() {
        record.put(key, value);
    }
}
pub(crate) fn spread(record: &mut F, from: &F) {
    for (key, value) in from.pairs() {
        record.put(key, value.clone());
    }
}
pub(crate) fn text(s: &str) -> F {
    F::Text(s.to_owned())
}
/// An entry of `when`: a style under conditions.
pub(crate) fn rule(conditions: impl Value, style: F) -> F {
    obj! { if: conditions, style: style }
}
pub(crate) fn without(record: &F, keys: &[&str]) -> F {
    let kept = record
        .pairs()
        .iter()
        .filter(|(key, _)| !keys.contains(&key.as_str()));
    F::Record(kept.cloned().collect())
}

/// Reads of a measured record. What the measurement lacks is an error that names it.
pub(crate) trait Measured {
    fn n(&self, key: &str) -> Read<f64>;
    fn s(&self, key: &str) -> Read<&str>;
    fn nth(&self, index: usize) -> Read<&F>;
    fn last(&self) -> Read<&F>;
    fn rect(&self) -> Read<Rect>;
}
impl Measured for F {
    fn n(&self, key: &str) -> Read<f64> {
        let found = self.at(key).number();
        found.ok_or_else(|| format!("missing numeric field {key}"))
    }
    fn s(&self, key: &str) -> Read<&str> {
        self.string(key)
            .ok_or_else(|| format!("missing text field {key}"))
    }
    fn nth(&self, index: usize) -> Read<&F> {
        self.items()
            .get(index)
            .ok_or_else(|| format!("missing item {index}"))
    }
    fn last(&self) -> Read<&F> {
        self.items()
            .last()
            .ok_or_else(|| "missing last item".to_owned())
    }
    fn rect(&self) -> Read<Rect> {
        // The frame of a case has no place of its own.
        let place = |key| self.at(key).number().unwrap_or(0.);
        Ok(Rect {
            x: place("x"),
            y: place("y"),
            width: self.n("width")?,
            height: self.n("height")?,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}
impl Rect {
    pub const ZERO: Self = Self {
        x: 0.,
        y: 0.,
        width: 0.,
        height: 0.,
    };
    pub fn right(&self) -> f64 {
        self.x + self.width
    }
    pub fn bottom(&self) -> f64 {
        self.y + self.height
    }
    pub fn middle_x(&self) -> f64 {
        self.x + self.width / 2.
    }
    pub fn middle_y(&self) -> f64 {
        self.y + self.height / 2.
    }
}

/// The red, green and blue of a color as numbers.
pub(crate) fn rgb(color: &str) -> [f64; 3] {
    [1, 3, 5].map(|at| hex_at(color, at))
}
pub(crate) fn hex_at(color: &str, at: usize) -> f64 {
    let digits = color.get(at..(at + 2).min(color.len())).unwrap_or_default();
    u8::from_str_radix(digits, 16).map_or(f64::NAN, f64::from)
}
/// `Math.round` with a number of decimals.
pub(crate) fn rounded_to(n: f64, scale: f64) -> f64 {
    nearest(n * scale) / scale
}
/// The horizontal room that a corner cut `depth` below the edge has at `inset`.
pub(crate) fn corner_at(inset: f64, depth: f64) -> f64 {
    round(inset + depth + (2. * inset * depth).sqrt())
}
pub(crate) fn mark(m: &F, draw: &str, direction: &str) -> Read<F> {
    builders::panels::mark_shape(m, draw, direction, 0.)
}
pub(crate) fn note(what: &str) -> F {
    obj! { what: what }
}
pub(crate) fn camel(name: &str) -> String {
    let mut parts = name.split('-');
    let first = parts.next().unwrap_or_default().to_owned();
    parts.fold(first, |out, part| out + &capital(part))
}
pub(crate) fn capital(name: &str) -> String {
    let mut chars = name.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}
