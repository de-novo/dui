//! The values that the builders of a table share and write into. A recorded table depends on what
//! JavaScript makes of a missing or a wrong value, so reads follow its rules: a field that is not
//! there is `UNDEFINED`, and `numeric`, `text` and `yes` convert as `Number`, `String` and `Boolean` do.
use dui_native_map::foundation::{fact::FactValue as F, number::js_text};
use std::{cell::RefCell, rc::Rc};

pub(super) type Reply = Result<Js, String>;
/// A place in the store. Copies name the same record or list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Js(usize);

#[derive(Clone, Debug, PartialEq)]
enum Value {
    Undefined,
    Null,
    Bool(bool),
    Number(f64),
    Text(Rc<str>),
    List(Vec<Js>),
    Record(Vec<(Rc<str>, Js)>),
}
/// The constants of `Js` name these places.
const FIXED: [Value; 4] = [
    Value::Undefined,
    Value::Null,
    Value::Bool(true),
    Value::Bool(false),
];
thread_local! {
    static STORE: RefCell<Vec<Value>> = RefCell::new(FIXED.to_vec());
}
/// Builds one table. Its values are dropped at the end, and none can leave the closure.
pub(super) fn scoped<T>(build: impl FnOnce() -> T) -> T {
    let outer = STORE.replace(FIXED.to_vec());
    let built = build();
    STORE.set(outer);
    built
}
fn add(value: Value) -> Js {
    STORE.with_borrow_mut(|store| {
        store.push(value);
        Js(store.len() - 1)
    })
}

/// `Number(text)`.
fn number_of(text: &str) -> f64 {
    match text.trim() {
        "" => 0.,
        "Infinity" | "+Infinity" => f64::INFINITY,
        "-Infinity" => f64::NEG_INFINITY,
        text if text.contains(|c: char| c.is_ascii_alphabetic() && !matches!(c, 'e' | 'E')) => {
            f64::NAN
        }
        text => text.parse().unwrap_or(f64::NAN),
    }
}

impl Js {
    pub const UNDEFINED: Self = Self(0);
    pub const NULL: Self = Self(1);
    pub const TRUE: Self = Self(2);
    pub const FALSE: Self = Self(3);

    fn value(self) -> Value {
        STORE.with_borrow(|store| store[self.0].clone())
    }
    pub fn object() -> Self {
        add(Value::Record(Vec::new()))
    }
    pub fn array() -> Self {
        add(Value::List(Vec::new()))
    }
    pub fn num(n: f64) -> Self {
        add(Value::Number(n))
    }
    pub fn str(text: &str) -> Self {
        add(Value::Text(text.into()))
    }
    pub fn literal(text: &'static str) -> Self {
        Self::str(text)
    }
    pub fn absent(self) -> bool {
        self == Self::UNDEFINED || self == Self::NULL
    }
    pub fn n(self) -> f64 {
        match self.value() {
            Value::Undefined => f64::NAN,
            Value::Null | Value::Bool(false) => 0.,
            Value::Bool(true) => 1.,
            Value::Number(n) => n,
            Value::Text(text) => number_of(&text),
            Value::List(_) => number_of(&self.text()),
            Value::Record(_) => f64::NAN,
        }
    }
    pub fn yes(self) -> bool {
        match self.value() {
            Value::Undefined | Value::Null => false,
            Value::Bool(yes) => yes,
            Value::Number(n) => n != 0. && !n.is_nan(),
            Value::Text(text) => !text.is_empty(),
            Value::List(_) | Value::Record(_) => true,
        }
    }
    pub fn is_text(self) -> bool {
        matches!(self.value(), Value::Text(_))
    }
    pub fn is_record(self) -> bool {
        matches!(self.value(), Value::Record(_))
    }
    pub fn text(self) -> String {
        match self.value() {
            Value::Undefined => "undefined".to_owned(),
            Value::Null => "null".to_owned(),
            Value::Bool(yes) => yes.to_string(),
            Value::Number(n) => js_text(n),
            Value::Text(text) => text.to_string(),
            Value::List(items) => {
                let item = |item: Js| {
                    if item.absent() {
                        String::new()
                    } else {
                        item.text()
                    }
                };
                items.into_iter().map(item).collect::<Vec<_>>().join(",")
            }
            Value::Record(_) => "[object Object]".to_owned(),
        }
    }
    /// `===`
    pub fn same(self, other: Self) -> bool {
        self == other
            || match (self.value(), other.value()) {
                (Value::Number(a), Value::Number(b)) => a == b,
                (Value::Text(a), Value::Text(b)) => a == b,
                _ => false,
            }
    }
    pub fn at(self, key: Self) -> Self {
        self.field(&key.text())
    }
    pub fn field(self, name: &str) -> Self {
        let letters = |text: &Rc<str>| text.encode_utf16().count() as f64;
        let index = || {
            let index: usize = name.parse().ok()?;
            (index.to_string() == name).then_some(index)
        };
        let found = STORE.with_borrow(|store| match &store[self.0] {
            Value::Record(fields) => {
                let found = fields.iter().find(|(key, _)| **key == *name);
                Ok(found.map_or(Self::UNDEFINED, |(_, value)| *value))
            }
            Value::List(items) if name == "length" => Err(Value::Number(items.len() as f64)),
            Value::List(items) => {
                let item = index().and_then(|index| items.get(index));
                Ok(item.copied().unwrap_or(Self::UNDEFINED))
            }
            Value::Text(text) if name == "length" => Err(Value::Number(letters(text))),
            Value::Text(text) => index()
                .and_then(|index| text.chars().nth(index))
                .map_or(Ok(Self::UNDEFINED), |letter| {
                    Err(Value::Text(letter.to_string().into()))
                }),
            Value::Undefined | Value::Null | Value::Bool(_) | Value::Number(_) => {
                Ok(Self::UNDEFINED)
            }
        });
        found.unwrap_or_else(add)
    }
    /// A field of a value that has to be there itself; what it holds may be missing.
    pub fn need(self, name: &str) -> Reply {
        if self.absent() {
            return Err(format!(
                "Cannot read properties of {} (reading '{name}')",
                self.text()
            ));
        }
        Ok(self.field(name))
    }
    /// Only records and lists that a builder made itself are written into.
    pub fn write(self, name: &str, item: Self) {
        STORE.with_borrow_mut(|store| match &mut store[self.0] {
            Value::Record(fields) => match fields.iter_mut().find(|(key, _)| **key == *name) {
                Some((_, value)) => *value = item,
                None => fields.push((name.into(), item)),
            },
            Value::List(items) => match name.parse::<usize>() {
                Ok(index) if index < items.len() => items[index] = item,
                Ok(index) if index == items.len() => items.push(item),
                _ => unreachable!("a list has no place {name}"),
            },
            value => unreachable!("{value:?} has no field {name}"),
        });
    }
    pub fn set(self, key: Self, item: Self) {
        self.write(&key.text(), item);
    }
    pub fn items(self) -> impl DoubleEndedIterator<Item = Self> + ExactSizeIterator {
        let items = match self.value() {
            Value::List(items) => items,
            Value::Text(text) => text
                .chars()
                .map(|letter| Self::str(&letter.to_string()))
                .collect(),
            // Another record can say a `length` of its own, but none of its items is an entry.
            Value::Undefined | Value::Null | Value::Bool(_) => Vec::new(),
            Value::Number(_) | Value::Record(_) => Vec::new(),
        };
        items.into_iter()
    }
    pub fn fields(self) -> Vec<(Rc<str>, Self)> {
        match self.value() {
            Value::Record(fields) => fields,
            Value::Undefined | Value::Null | Value::Bool(_) => Vec::new(),
            Value::Number(_) | Value::Text(_) | Value::List(_) => Vec::new(),
        }
    }
    pub fn keys(self) -> impl Iterator<Item = Self> {
        self.fields().into_iter().map(|(key, _)| Self::str(&key))
    }
    pub fn copy(self) -> Self {
        add(Value::Record(self.fields()))
    }

    pub fn from_fact(fact: &F) -> Self {
        match fact {
            F::Null => Self::NULL,
            F::Bool(yes) => Self::from(*yes),
            F::Number(number) => Self::num(number.value),
            F::Text(text) => Self::str(text),
            F::List(items) => add(Value::List(items.iter().map(Self::from_fact).collect())),
            F::Record(fields) => {
                let field = |(key, value): &(String, F)| (key.as_str().into(), value.into());
                add(Value::Record(fields.iter().map(field).collect()))
            }
        }
    }
    /// The value as JSON keeps it: without the fields that hold nothing.
    pub fn fact(self) -> F {
        match self.value() {
            Value::Undefined | Value::Null => F::Null,
            Value::Bool(yes) => F::Bool(yes),
            // JSON has no negative zero.
            Value::Number(n) => F::numeric(n + 0.),
            Value::Text(text) => F::Text(text.to_string()),
            Value::List(items) => F::List(items.into_iter().map(Self::fact).collect()),
            Value::Record(fields) => {
                let kept = fields
                    .into_iter()
                    .filter(|(_, value)| *value != Self::UNDEFINED);
                F::Record(
                    kept.map(|(key, value)| (key.to_string(), value.fact()))
                        .collect(),
                )
            }
        }
    }
}
impl From<&F> for Js {
    fn from(fact: &F) -> Self {
        Self::from_fact(fact)
    }
}
impl From<bool> for Js {
    fn from(yes: bool) -> Self {
        if yes { Self::TRUE } else { Self::FALSE }
    }
}

#[test]
fn values_convert_as_in_javascript() {
    scoped(|| {
        let record = Js::object();
        for (text, number) in [
            ("", 0.),
            (" 12.5 ", 12.5),
            ("1e3", 1000.),
            ("Infinity", f64::INFINITY),
        ] {
            assert_eq!(Js::str(text).n(), number, "{text}");
        }
        for wrong in ["1x", "inf", "nan", "$text"] {
            assert!(Js::str(wrong).n().is_nan(), "{wrong}");
        }
        assert!(record.n().is_nan() && Js::UNDEFINED.n().is_nan());
        assert_eq!([Js::NULL, Js::TRUE, Js::array()].map(Js::n), [0., 1., 0.]);
        assert!(!Js::num(f64::NAN).yes() && !Js::str("").yes() && Js::array().yes());
        assert!(Js::str("a").same(Js::str("a")) && !record.same(Js::object()));
        assert_eq!(record.text(), "[object Object]");
        assert_eq!(Js::str("$é😀").field("length").n(), 4.);
    });
}
#[test]
fn copies_share_what_they_hold_and_missing_fields_are_not_kept() {
    scoped(|| {
        let [root, style] = [(); 2].map(|()| Js::object());
        root.write("style", style);
        let copy = root.copy();
        copy.write("name", Js::UNDEFINED);
        style.write("width", Js::num(2.));
        let expected = F::object([("style", F::object([("width", F::numeric(2.))]))]);
        assert_eq!(copy.fact(), expected);
        assert_eq!(Js::from(&expected).fact(), expected);
        let F::Number(zero) = Js::num(-0.).fact() else {
            unreachable!("a number")
        };
        assert!(zero.value.is_sign_positive());
        assert_eq!(copy.field("a").field("b"), Js::UNDEFINED);
        assert_eq!(
            Js::UNDEFINED.need("frame"),
            Err("Cannot read properties of undefined (reading 'frame')".to_owned())
        );
        let list = Js::array();
        list.write("0", style);
        list.set(list.field("length"), root);
        assert_eq!(list.at(Js::num(1.)), root);
        assert_eq!((list.field("01"), list.items().len()), (Js::UNDEFINED, 2));
    });
}
