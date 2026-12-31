//! The plain values that the converters read and build. The functions have the names and meaning
//! of the operations of the Node host, so a group of converters can move here unchanged.
//!
//! Lists and records are shared: a write is seen by every holder, and [`equal`] asks whether two
//! of them are the same one. The rules tell by that which fact a declaration came from. Contents
//! are compared elsewhere, on JSON.
//!
//! A read copies the member and holds nothing, so a write during a walk is safe. `length` and
//! `keys` answer for the time of the call: a walk skips what is added later and reads what was
//! removed as missing.
use super::Operation;
use dui_native_map::foundation::number::js_text;
use serde_json::{Map, Value as Json};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

#[derive(Clone, Default)]
pub(crate) enum Value {
    #[default]
    Missing,
    Null,
    Bool(bool),
    Number(f64),
    Text(Rc<str>),
    /// The time of a date in milliseconds, NaN for a date without one.
    Instant(f64),
    Operation(Rc<Operation>),
    List(Rc<Shared<Vec<Value>>>),
    Record(Rc<Shared<Fields>>),
}
/// Run an operation of the application. A failure is its message, and any other value is an
/// error too.
pub(crate) fn callback(operation: Js, args: &[Js]) -> Result<Js, Js> {
    if let Value::Operation(operation) = value(operation) {
        return operation.run(args).map(hold).map_err(|e| text(&e));
    }
    let given = string_value(operation);
    Err(text(&format!("TypeError: {given} is not a function")))
}

type Fields = Vec<(Rc<str>, Value)>;

thread_local! {
    static VALUES: RefCell<Vec<Value>> = const { RefCell::new(Vec::new()) };
    static LIVING: Cell<usize> = const { Cell::new(0) };
}

/// What the SDK readers note about one list or record: the type that a constructor gave it, or
/// why it could not be read. The note belongs to that very value, so a copy has none.
#[derive(Clone, Default)]
struct Note {
    kind: Option<Rc<str>>,
    problem: Option<Rc<str>>,
    /// The list stands for a set, whose items no JSON has.
    is_set: bool,
}

/// A list or a record in memory. The count shows what a run leaves behind.
pub(crate) struct Shared<T>(RefCell<T>, RefCell<Note>);
impl<T> Shared<T> {
    fn new(value: T) -> Rc<Self> {
        LIVING.set(LIVING.get() + 1);
        Rc::new(Self(RefCell::new(value), RefCell::default()))
    }
}
impl<T> Drop for Shared<T> {
    fn drop(&mut self) {
        // The count of a thread that ends is gone before its last values.
        let _ = LIVING.try_with(|living| living.set(living.get() - 1));
    }
}

/// One value of the current run, by its place. The first place holds nothing.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct Js(u32);
pub(crate) const NONE: Js = Js(0);

/// Run a converter on these arguments. Its other values end with it.
pub(crate) fn scope<R>(args: &[Value], run: impl FnOnce(&[Js]) -> R) -> R {
    /// Put the values of the outer run back, also when this one panics.
    struct Outer(Vec<Value>);
    impl Drop for Outer {
        fn drop(&mut self) {
            let _ended = VALUES.replace(std::mem::take(&mut self.0));
        }
    }
    let _outer = Outer(VALUES.replace(vec![Value::Missing]));
    let args: Vec<_> = args.iter().cloned().map(hold).collect();
    run(&args)
}
pub(crate) fn hold(value: Value) -> Js {
    if matches!(value, Value::Missing) {
        return NONE;
    }
    VALUES.with_borrow_mut(|values| {
        values.push(value);
        Js((values.len() - 1) as u32)
    })
}
pub(crate) fn value(v: Js) -> Value {
    VALUES.with_borrow(|values| values.get(v.0 as usize).cloned().unwrap_or_default())
}

/// The place of a list item that a name stands for.
fn index(name: &str) -> Option<usize> {
    let place: u32 = name.parse().ok()?;
    (place != u32::MAX && place.to_string() == name).then_some(place as usize)
}
/// Set a field. Names that are places stand first in their order, all others as they came.
fn put(fields: &mut Fields, name: &str, value: Value) {
    if let Some((_, old)) = fields.iter_mut().find(|(known, _)| **known == *name) {
        *old = value;
        return;
    }
    let at = index(name).and_then(|place| {
        fields
            .iter()
            .position(|(known, _)| index(known).is_none_or(|known| known > place))
    });
    fields.insert(at.unwrap_or(fields.len()), (name.into(), value));
}

impl Value {
    fn list(items: Vec<Value>) -> Self {
        Self::List(Shared::new(items))
    }
    /// A number as a text, and a text as itself, as they name a member.
    fn name(&self) -> String {
        match self {
            Value::Missing => "undefined".into(),
            Value::Null => "null".into(),
            Value::Bool(value) => value.to_string(),
            Value::Number(value) => js_text(*value),
            Value::Text(text) => text.to_string(),
            Value::Instant(time) => iso_text(*time).unwrap_or("Invalid Date".into()),
            Value::Operation(_) => "[operation]".into(),
            Value::List(items) => {
                let items = items.0.borrow().clone();
                let items = items.iter().map(|item| match item {
                    Value::Missing | Value::Null => String::new(),
                    item => item.name(),
                });
                items.collect::<Vec<_>>().join(",")
            }
            Value::Record(_) => "[object Object]".into(),
        }
    }
    fn member(&self, name: &Value) -> Value {
        match self {
            Value::List(items) => {
                let items = items.0.borrow();
                let name = name.name();
                if name == "length" {
                    return Value::Number(items.len() as f64);
                }
                index(&name)
                    .and_then(|place| items.get(place).cloned())
                    .unwrap_or_default()
            }
            Value::Record(fields) => {
                let name = name.name();
                let fields = fields.0.borrow();
                let found = fields.iter().find(|(known, _)| **known == *name);
                found.map(|(_, value)| value.clone()).unwrap_or_default()
            }
            // The length of a text counts in UTF-16.
            Value::Text(text) if name.name() == "length" => {
                Value::Number(text.encode_utf16().count() as f64)
            }
            Value::Missing
            | Value::Null
            | Value::Bool(_)
            | Value::Number(_)
            | Value::Text(_)
            | Value::Instant(_)
            | Value::Operation(_) => Value::Missing,
        }
    }
    /// The items of a list as they are now. Any other value has none.
    pub(crate) fn items(&self) -> Vec<Value> {
        if let Value::List(items) = self {
            items.0.borrow().clone()
        } else {
            Vec::new()
        }
    }
    /// The members of a record as they are now. Any other value has none.
    pub(crate) fn fields(&self) -> Vec<(Rc<str>, Value)> {
        if let Value::Record(fields) = self {
            fields.0.borrow().clone()
        } else {
            Vec::new()
        }
    }
    /// Read JSON. A record keeps the order that its map gives.
    pub(crate) fn of(json: &Json) -> Self {
        match json {
            Json::Null => Value::Null,
            Json::Bool(value) => Value::Bool(*value),
            Json::Number(value) => Value::Number(value.as_f64().unwrap_or(f64::NAN)),
            Json::String(text) => Value::Text(text.as_str().into()),
            Json::Array(items) => Value::list(items.iter().map(Value::of).collect()),
            Json::Object(entries) => {
                let mut fields = Fields::with_capacity(entries.len());
                for (name, value) in entries {
                    put(&mut fields, name, Value::of(value));
                }
                Value::Record(Shared::new(fields))
            }
        }
    }
    /// Write JSON. A record leaves a missing member and an operation out. As an item they are
    /// null, and so are a number that is not finite and a date without a time.
    pub(crate) fn json(&self) -> Json {
        match self {
            Value::Missing | Value::Null | Value::Operation(_) => Json::Null,
            Value::Bool(value) => (*value).into(),
            // JSON tells 4 from 4.0, and a whole number is written without a fraction.
            Value::Number(value) if value.fract() == 0. && value.abs() < 1e15 => {
                (*value as i64).into()
            }
            Value::Number(value) => (*value).into(),
            Value::Text(text) => text.as_ref().into(),
            Value::Instant(time) => iso_text(*time).into(),
            Value::List(items) => items.0.borrow().iter().map(Value::json).collect(),
            Value::Record(fields) => {
                let fields = fields.0.borrow();
                let known = fields
                    .iter()
                    .filter(|(_, value)| !matches!(value, Value::Missing | Value::Operation(_)));
                let known = known.map(|(name, value)| (name.to_string(), value.json()));
                Json::Object(known.collect::<Map<_, _>>())
            }
        }
    }
}

pub(crate) fn array() -> Js {
    hold(Value::list(Vec::new()))
}
pub(crate) fn list(items: &[Js]) -> Js {
    hold(Value::list(items.iter().map(|&item| value(item)).collect()))
}
pub(crate) fn object<const N: usize>(fields: [(&str, Js); N]) -> Js {
    let out = hold(Value::Record(Shared::new(Vec::with_capacity(N))));
    for (name, item) in fields {
        set(out, text(name), item)
    }
    out
}
pub(crate) fn text(text: &str) -> Js {
    hold(Value::Text(text.into()))
}
pub(crate) fn numeric(number: f64) -> Js {
    hold(Value::Number(number))
}

/// The number of items of a list, or of UTF-16 units of a text. Any other value has none.
pub(crate) fn length(v: Js) -> u32 {
    match value(v) {
        Value::List(items) => items.0.borrow().len() as u32,
        Value::Text(text) => text.encode_utf16().count() as u32,
        Value::Missing
        | Value::Null
        | Value::Bool(_)
        | Value::Number(_)
        | Value::Instant(_)
        | Value::Operation(_)
        | Value::Record(_) => 0,
    }
}
pub(crate) fn at(v: Js, place: u32) -> Js {
    get(v, numeric(f64::from(place)))
}
/// A member, and nothing where there is none, also of a value that has no members.
pub(crate) fn get(v: Js, name: Js) -> Js {
    hold(value(v).member(&value(name)))
}
pub(crate) fn keys(v: Js) -> Js {
    let names = match value(v) {
        Value::List(items) => (0..items.0.borrow().len())
            .map(|place| place.to_string().as_str().into())
            .collect(),
        Value::Record(fields) => {
            let fields = fields.0.borrow();
            fields.iter().map(|(name, _)| name.clone()).collect()
        }
        Value::Missing
        | Value::Null
        | Value::Bool(_)
        | Value::Number(_)
        | Value::Text(_)
        | Value::Instant(_)
        | Value::Operation(_) => Vec::<Rc<str>>::new(),
    };
    hold(Value::list(names.into_iter().map(Value::Text).collect()))
}
/// Write a member of a record. No converter writes into any other value by a name.
/// Only [`define`] writes into a list.
pub(crate) fn set(v: Js, name: Js, item: Js) {
    if let Value::Record(fields) = value(v) {
        let (name, item) = (value(name).name(), value(item));
        put(&mut fields.0.borrow_mut(), &name, item)
    }
}
/// Write a member of a record, or an item at a place of a list. Behind its end the list grows, and
/// what lies between is missing.
pub(crate) fn define(v: Js, name: Js, item: Js) {
    let Value::List(items) = value(v) else {
        return set(v, name, item);
    };
    let (place, item) = (index(&string_value(name)), value(item));
    let mut items = items.0.borrow_mut();
    let Some(place) = place else { return };
    if place >= items.len() {
        items.resize(place + 1, Value::Missing)
    }
    items[place] = item
}
/// Give a list this number of items. The new ones are missing.
pub(crate) fn resize(v: Js, count: u32) {
    if let Value::List(items) = value(v) {
        items.0.borrow_mut().resize(count as usize, Value::Missing)
    }
}
pub(crate) fn leave_out(v: Js, name: Js) {
    if let Value::Record(fields) = value(v) {
        let name = value(name).name();
        fields.0.borrow_mut().retain(|(known, _)| **known != *name)
    }
}
pub(crate) fn append(v: Js, item: Js) {
    let item = value(item);
    if let Value::List(items) = value(v) {
        items.0.borrow_mut().push(item)
    }
}

/// Put these items before those of a list.
pub(crate) fn put_first(v: Js, more: Js) {
    let more = value(more).items();
    if let Value::List(items) = value(v) {
        items.0.borrow_mut().splice(..0, more);
    }
}

fn note<R>(v: &Value, read: impl FnOnce(&RefCell<Note>) -> R) -> Option<R> {
    match v {
        Value::List(items) => Some(read(&items.1)),
        Value::Record(fields) => Some(read(&fields.1)),
        Value::Missing
        | Value::Null
        | Value::Bool(_)
        | Value::Number(_)
        | Value::Text(_)
        | Value::Instant(_)
        | Value::Operation(_) => None,
    }
}
fn noted(v: Js, pick: impl FnOnce(&Note) -> &Option<Rc<str>>) -> Js {
    let found = note(&value(v), |note| pick(&note.borrow()).clone());
    found.flatten().map_or(NONE, |found| text(&found))
}
/// The SDK type of a value, and nothing for a value that no constructor made.
pub(crate) fn type_of(v: Js) -> Js {
    noted(v, |note| &note.kind)
}
/// Why a value could not be read.
pub(crate) fn problem_of(v: Js) -> Js {
    noted(v, |note| &note.problem)
}
pub(crate) fn set_type(v: Js, kind: Js) {
    let kind = string_value(kind).as_str().into();
    let _plain = note(&value(v), |note| note.borrow_mut().kind = Some(kind));
}
pub(crate) fn set_problem(v: Js, reason: Js) {
    let reason = string_value(reason).as_str().into();
    let _plain = note(&value(v), |note| note.borrow_mut().problem = Some(reason));
}
/// Let a list stand for a set.
pub(crate) fn mark_set(v: Js) -> Js {
    let _plain = note(&value(v), |note| note.borrow_mut().is_set = true);
    v
}
pub(crate) fn is_set(v: Js) -> bool {
    note(&value(v), |note| note.borrow().is_set).unwrap_or(false)
}
/// Whether a value must stay the same one on its way through the shipped crate.
pub(crate) fn has_note(v: &Value) -> bool {
    let known = |note: &RefCell<Note>| {
        let note = note.borrow();
        note.kind.is_some() || note.problem.is_some()
    };
    note(v, known).unwrap_or(false)
}

/// Whether two values are the same: one shared list, record or operation, or equal plain values. Missing
/// is not null, NaN equals nothing and 0 equals -0.
pub(crate) fn equal(a: Js, b: Js) -> bool {
    match (value(a), value(b)) {
        (Value::Missing, Value::Missing) | (Value::Null, Value::Null) => true,
        (Value::Bool(a), Value::Bool(b)) => a == b,
        (Value::Number(a), Value::Number(b)) => a == b,
        (Value::Text(a), Value::Text(b)) => a == b,
        (Value::Instant(a), Value::Instant(b)) => a == b,
        (Value::Operation(a), Value::Operation(b)) => Rc::ptr_eq(&a, &b),
        (Value::List(a), Value::List(b)) => Rc::ptr_eq(&a, &b),
        (Value::Record(a), Value::Record(b)) => Rc::ptr_eq(&a, &b),
        (_, _) => false,
    }
}
/// Whether two values have equal content. The order of members does not count, a missing member
/// is not the same as none, NaN equals NaN and 0 is not -0.
pub(crate) fn deep_equal(a: Js, b: Js) -> bool {
    fn alike(a: &Value, b: &Value) -> bool {
        match (a, b) {
            (Value::Number(a), Value::Number(b)) | (Value::Instant(a), Value::Instant(b)) => {
                a.is_nan() && b.is_nan() || a == b && a.is_sign_negative() == b.is_sign_negative()
            }
            (Value::List(one), Value::List(other)) => {
                Rc::ptr_eq(one, other) || {
                    let (one, other) = (a.items(), b.items());
                    one.len() == other.len()
                        && one.iter().zip(&other).all(|(one, other)| alike(one, other))
                }
            }
            (Value::Record(one), Value::Record(other)) => {
                Rc::ptr_eq(one, other) || {
                    let (one, other) = (a.fields(), b.fields());
                    one.len() == other.len()
                        && one.iter().all(|(name, item)| {
                            let known = other.iter().find(|(known, _)| known == name);
                            known.is_some_and(|(_, known)| alike(item, known))
                        })
                }
            }
            (_, _) => equal(hold(a.clone()), hold(b.clone())),
        }
    }
    alike(&value(a), &value(b))
}
/// Whether a value counts as yes: not missing, null, false, 0, NaN or an empty text.
pub(crate) fn truth(v: Js) -> bool {
    match value(v) {
        Value::Missing | Value::Null => false,
        Value::Bool(value) => value,
        Value::Number(value) => value != 0. && !value.is_nan(),
        Value::Text(text) => !text.is_empty(),
        Value::Instant(_) | Value::Operation(_) | Value::List(_) | Value::Record(_) => true,
    }
}
pub(crate) fn null(v: Js) -> bool {
    matches!(value(v), Value::Null)
}
pub(crate) fn is_array(v: Js) -> bool {
    matches!(value(v), Value::List(_))
}
/// The value as a text, as a key or a message takes it.
pub(crate) fn string_value(v: Js) -> String {
    value(v).name()
}
pub(crate) fn js_string(v: Js) -> Js {
    text(&string_value(v))
}
/// The value as a number, and NaN for what is none. An empty text and null are 0.
pub(crate) fn as_number(v: Js) -> f64 {
    match value(v) {
        Value::Missing | Value::Record(_) | Value::Operation(_) => f64::NAN,
        Value::Null => 0.,
        Value::Bool(value) => f64::from(u8::from(value)),
        Value::Number(value) | Value::Instant(value) => value,
        Value::Text(text) => parsed(&text),
        list @ Value::List(_) => parsed(&list.name()),
    }
}
/// A date as ISO text in UTC. Nothing for a date without a time.
pub(crate) fn iso_text(time: f64) -> Option<String> {
    let at = super::days::fields(time)?;
    let year = match at.year {
        year @ 0..=9999 => format!("{year:04}"),
        year => format!("{year:+07}"),
    };
    let rest = (time.trunc() as i64).rem_euclid(1000);
    let (month, day) = (at.month + 1, at.day);
    let (hour, minute, second) = (at.hour, at.minute, at.second);
    Some(format!(
        "{year}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}.{rest:03}Z"
    ))
}
fn parsed(text: &str) -> f64 {
    let space = |c: char| c == '\u{feff}' || c != '\u{85}' && c.is_whitespace();
    let text = text.trim_matches(space);
    let based = |start: [&str; 2], base| {
        Some((
            text.strip_prefix(start[0])
                .or(text.strip_prefix(start[1]))?,
            base,
        ))
    };
    let based = based(["0b", "0B"], 2)
        .or_else(|| based(["0o", "0O"], 8))
        .or_else(|| based(["0x", "0X"], 16));
    if let Some((digits, base)) = based.filter(|(digits, _)| !digits.is_empty()) {
        // Exact up to 2^53.
        let read = digits.chars().try_fold(0., |sum, digit| {
            Some(sum * f64::from(base) + f64::from(digit.to_digit(base)?))
        });
        return read.unwrap_or(f64::NAN);
    }
    let digits = text.strip_prefix(['+', '-']).unwrap_or(text);
    match digits {
        "" if text.is_empty() => 0.,
        "Infinity" => text.replace("Infinity", "inf").parse().unwrap_or(f64::NAN),
        // Rust also reads the words inf and nan.
        _ if digits.starts_with(|c: char| c.is_ascii_digit() || c == '.') => {
            text.parse().unwrap_or(f64::NAN)
        }
        _ => f64::NAN,
    }
}

pub(crate) fn is_string(v: Js) -> bool {
    matches!(value(v), Value::Text(_))
}
pub(crate) fn is_number(v: Js) -> bool {
    matches!(value(v), Value::Number(_))
}
pub(crate) fn finite(v: Js) -> bool {
    matches!(value(v), Value::Number(number) if number.is_finite())
}
pub(crate) fn integer(v: Js) -> bool {
    matches!(value(v), Value::Number(number) if number.fract() == 0.)
}
pub(crate) fn is_object(v: Js) -> bool {
    matches!(
        value(v),
        Value::List(_) | Value::Record(_) | Value::Instant(_)
    )
}
pub(crate) fn boolean(yes: bool) -> Js {
    hold(Value::Bool(yes))
}
pub(crate) fn fresh() -> Js {
    object([])
}
/// Whether a record or a list has this member.
pub(crate) fn own(v: Js, name: Js) -> bool {
    let name = string_value(name);
    match value(v) {
        Value::List(items) => {
            name == "length" || index(&name).is_some_and(|at| at < items.0.borrow().len())
        }
        Value::Record(fields) => fields.0.borrow().iter().any(|(known, _)| **known == *name),
        Value::Missing
        | Value::Null
        | Value::Bool(_)
        | Value::Number(_)
        | Value::Text(_)
        | Value::Instant(_)
        | Value::Operation(_) => false,
    }
}
/// Whether a list has this item. NaN is found too.
pub(crate) fn includes(v: Js, item: Js) -> bool {
    let is_nan = |v: Js| matches!(value(v), Value::Number(number) if number.is_nan());
    (0..length(v)).any(|place| {
        let known = at(v, place);
        equal(known, item) || is_nan(known) && is_nan(item)
    })
}
/// Copy the members of one record into another. What has none changes nothing.
pub(crate) fn assign(target: Js, source: Js) {
    for (name, item) in value(source).fields() {
        set(target, text(&name), hold(item))
    }
}
pub(crate) fn spread(first: Js, second: Js) -> Js {
    let out = fresh();
    assign(out, first);
    assign(out, second);
    out
}
/// A part of a list or of a text, whose places count in UTF-16.
pub(crate) fn slice(v: Js, start: f64, end: f64) -> Js {
    let part = |count: usize| {
        let end = end.min(count as f64) as usize;
        (start as usize).min(end)..end
    };
    if let Value::Text(words) = value(v) {
        let units: Vec<_> = words.encode_utf16().collect();
        return text(&String::from_utf16_lossy(&units[part(units.len())]));
    }
    let items = value(v).items();
    hold(Value::list(items[part(items.len())].to_vec()))
}
/// The items of a list, with those of the lists in it at their place.
pub(crate) fn flat_one(v: Js) -> Js {
    let mut out = Vec::new();
    for item in value(v).items() {
        if let Value::List(_) = item {
            out.extend(item.items())
        } else {
            out.push(item)
        }
    }
    hold(Value::list(out))
}

impl Js {
    /// The names of the members.
    pub(crate) fn fields(self) -> impl Iterator<Item = Js> {
        let names = keys(self);
        (0..length(names)).map(move |place| at(names, place))
    }
    pub(crate) fn field(self, name: &str) -> Self {
        get(self, text(name))
    }
    /// The member `value`, or the value itself without one.
    pub(crate) fn unwrapped(self) -> Self {
        let name = text("value");
        if own(self, name) {
            get(self, name)
        } else {
            self
        }
    }
    pub(crate) fn yes(self, name: &str) -> bool {
        truth(self.field(name))
    }
    pub(crate) fn is(self, name: &str, word: &str) -> bool {
        equal(self.field(name), text(word))
    }
}

#[cfg(test)]
#[path = "values_tests.rs"]
mod tests;
