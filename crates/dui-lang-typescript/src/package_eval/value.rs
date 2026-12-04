use serde_json::Value as Json;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::rc::Rc;

#[derive(Clone)]
pub(crate) enum JValue {
    Undefined,
    Null,
    Bool(bool),
    Number(f64),
    String(String),
    Regex(Rc<RegexValue>),
    Array(Rc<RefCell<Vec<JValue>>>),
    Set(Rc<RefCell<Vec<JValue>>>),
    Object(Rc<JObject>),
    Function(Rc<JFunction>),
    Native(Native),
    NativeObject(&'static str),
    BoundMethod(Rc<JValue>, String),
    Callable(Rc<JValue>),
    Element(Rc<ElementValue>),
    Context(Rc<ContextValue>),
    Provider(Rc<ContextValue>),
}

pub(crate) struct RegexValue {
    pub(crate) pattern: String,
    pub(crate) flags: String,
}

pub(crate) struct JObject {
    pub(crate) fields: RefCell<BTreeMap<String, JValue>>,
}

pub(crate) struct JFunction {
    pub(crate) module: PathBuf,
    pub(crate) start: usize,
    pub(crate) end: usize,
    pub(crate) closure: Rc<Scope>,
    pub(crate) fields: RefCell<BTreeMap<String, JValue>>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Native {
    CreateElement,
    ForwardRef,
    Memo,
    CreateContext,
    UseContext,
    UseMemo,
    Jsx,
    Boolean,
    Number,
    String,
}

pub(crate) struct ElementValue {
    pub(crate) kind: ElementKind,
    pub(crate) props: BTreeMap<String, JValue>,
    pub(crate) children: Vec<JValue>,
}

pub(crate) enum ElementKind {
    Intrinsic(String),
    Provider(Rc<ContextValue>),
    Other(JValue),
}

pub(crate) struct ContextValue {
    pub(crate) id: u64,
    pub(crate) default: JValue,
    pub(crate) package: PathBuf,
}

pub(crate) struct Scope {
    values: RefCell<BTreeMap<String, JValue>>,
    parent: Option<Rc<Scope>>,
}

impl Scope {
    pub(crate) fn new() -> Rc<Self> {
        Rc::new(Self {
            values: RefCell::new(BTreeMap::new()),
            parent: None,
        })
    }

    pub(crate) fn child(parent: &Rc<Self>) -> Rc<Self> {
        Rc::new(Self {
            values: RefCell::new(BTreeMap::new()),
            parent: Some(parent.clone()),
        })
    }

    pub(crate) fn define(&self, name: impl Into<String>, value: JValue) {
        self.values.borrow_mut().insert(name.into(), value);
    }

    pub(crate) fn get(&self, name: &str) -> Option<JValue> {
        if let Some(value) = self.values.borrow().get(name) {
            return Some(value.clone());
        }
        self.parent.as_ref().and_then(|parent| parent.get(name))
    }

    pub(crate) fn assign(&self, name: &str, value: JValue) -> bool {
        if self.values.borrow().contains_key(name) {
            self.values.borrow_mut().insert(name.into(), value);
            return true;
        }
        self.parent
            .as_ref()
            .is_some_and(|parent| parent.assign(name, value))
    }
}

impl JObject {
    pub(crate) fn new() -> Rc<Self> {
        Rc::new(Self {
            fields: RefCell::new(BTreeMap::new()),
        })
    }
}

pub(crate) fn truthy(value: &JValue) -> bool {
    match value {
        JValue::Undefined | JValue::Null => false,
        JValue::Bool(value) => *value,
        JValue::Number(value) => *value != 0.0 && !value.is_nan(),
        JValue::String(value) => !value.is_empty(),
        JValue::Regex(_)
        | JValue::Array(_)
        | JValue::Set(_)
        | JValue::Object(_)
        | JValue::Function(_)
        | JValue::Native(_)
        | JValue::NativeObject(_)
        | JValue::BoundMethod(_, _)
        | JValue::Callable(_)
        | JValue::Element(_)
        | JValue::Context(_)
        | JValue::Provider(_) => true,
    }
}

pub(crate) fn strict_equal(left: &JValue, right: &JValue) -> bool {
    match (left, right) {
        (JValue::Undefined, JValue::Undefined) | (JValue::Null, JValue::Null) => true,
        (JValue::Bool(a), JValue::Bool(b)) => a == b,
        (JValue::Number(a), JValue::Number(b)) => a == b,
        (JValue::String(a), JValue::String(b)) => a == b,
        (JValue::Array(a), JValue::Array(b)) => Rc::ptr_eq(a, b),
        (JValue::Set(a), JValue::Set(b)) => Rc::ptr_eq(a, b),
        (JValue::Object(a), JValue::Object(b)) => Rc::ptr_eq(a, b),
        (JValue::Function(a), JValue::Function(b)) => Rc::ptr_eq(a, b),
        (JValue::Element(a), JValue::Element(b)) => Rc::ptr_eq(a, b),
        (JValue::Context(a), JValue::Context(b)) => Rc::ptr_eq(a, b),
        (JValue::Provider(a), JValue::Provider(b)) => Rc::ptr_eq(a, b),
        (JValue::Native(a), JValue::Native(b)) => a == b,
        (JValue::NativeObject(a), JValue::NativeObject(b)) => a == b,
        _ => false,
    }
}

pub(crate) fn same_value_zero(left: &JValue, right: &JValue) -> bool {
    strict_equal(left, right)
}

pub(crate) fn loose_equal(left: &JValue, right: &JValue) -> bool {
    if strict_equal(left, right) {
        return true;
    }
    matches!(
        (left, right),
        (JValue::Null, JValue::Undefined) | (JValue::Undefined, JValue::Null)
    )
}

pub(crate) fn type_of(value: &JValue) -> &'static str {
    match value {
        JValue::Undefined => "undefined",
        JValue::Null => "object",
        JValue::Bool(_) => "boolean",
        JValue::Number(_) => "number",
        JValue::String(_) => "string",
        JValue::Function(_) | JValue::Native(_) | JValue::Callable(_) => "function",
        JValue::Regex(_)
        | JValue::Array(_)
        | JValue::Set(_)
        | JValue::Object(_)
        | JValue::NativeObject(_)
        | JValue::BoundMethod(_, _)
        | JValue::Element(_)
        | JValue::Context(_)
        | JValue::Provider(_) => "object",
    }
}

pub(crate) fn js_string(value: &JValue) -> Option<String> {
    match value {
        JValue::String(value) => Some(value.clone()),
        JValue::Number(value) if value.is_finite() => {
            if value.fract() == 0.0 && value.abs() < 9_007_199_254_740_992.0 {
                Some(format!("{}", *value as i64))
            } else {
                Some(value.to_string())
            }
        }
        JValue::Bool(value) => Some(value.to_string()),
        JValue::Null => Some("null".into()),
        JValue::Undefined => Some("undefined".into()),
        _ => None,
    }
}

pub(crate) fn js_number(value: &JValue) -> Option<f64> {
    match value {
        JValue::Number(value) => Some(*value),
        JValue::Bool(value) => Some(if *value { 1.0 } else { 0.0 }),
        JValue::Null => Some(0.0),
        JValue::String(value) => {
            let trimmed = value.trim();
            if trimmed.is_empty() {
                Some(0.0)
            } else {
                trimmed.parse::<f64>().ok().or(Some(f64::NAN))
            }
        }
        _ => None,
    }
}

pub(crate) fn json_scalar(value: &JValue) -> Option<Json> {
    match value {
        JValue::Null => Some(Json::Null),
        JValue::Bool(value) => Some(Json::Bool(*value)),
        JValue::Number(value) if value.is_finite() => {
            serde_json::Number::from_f64(*value).map(Json::Number)
        }
        JValue::String(value) => Some(Json::String(value.clone())),
        _ => None,
    }
}
