//! Owns the values a script can hold, and ECMAScript's conversions and comparisons of them.

use super::{
    syntax::node_text,
    url_values::{Proven, SearchParamsData, UrlData},
};
use std::{cell::RefCell, collections::BTreeMap, rc::Rc};
use tree_sitter::Node as Ast;

#[derive(Clone, Debug)]
pub(super) enum Host {
    Document,
    DocumentBaseUri,
    DocumentResolvedUrl(String),
    Window,
    LocalStorage,
    Location,
    Navigator,
    Dataset(usize),
    ClassList(usize),
    UrlSearchParams(Rc<RefCell<SearchParamsData>>),
    Url(Rc<RefCell<UrlData>>),
    MatchMedia,
    MediaQueryList(String),
    EncodeUriComponent,
    DecodeUriComponent,
    ArrayConstructor,
    ObjectConstructor,
    StringConstructor,
    NumberConstructor,
    BooleanConstructor,
}

#[derive(Clone)]
pub(super) enum V<'a> {
    Undefined,
    Null,
    Bool(bool),
    Number(f64),
    String(String),
    Object(Rc<RefCell<BTreeMap<String, V<'a>>>>),
    Array(Rc<RefCell<Vec<V<'a>>>>),
    Function(Rc<Function<'a>>),
    Element(usize),
    ElementList(Vec<usize>),
    Host(Host),
    Unknown(String),
}

impl std::fmt::Debug for V<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Undefined => write!(f, "undefined"),
            Self::Null => write!(f, "null"),
            Self::Bool(v) => write!(f, "bool:{v}"),
            Self::Number(v) => write!(f, "number:{v}"),
            Self::String(v) => write!(f, "string:{v:?}"),
            Self::Object(_) => write!(f, "object"),
            Self::Array(_) => write!(f, "array"),
            Self::Function(_) => write!(f, "function"),
            Self::Element(v) => write!(f, "element:{v}"),
            Self::ElementList(v) => write!(f, "elements:{v:?}"),
            Self::Host(v) => write!(f, "host:{v:?}"),
            Self::Unknown(v) => write!(f, "unknown:{v}"),
        }
    }
}

impl<'a> V<'a> {
    pub(super) fn unknown(reason: impl Into<String>) -> Self {
        Self::Unknown(reason.into())
    }
    pub(super) fn array(items: Vec<V<'a>>) -> Self {
        Self::Array(Rc::new(RefCell::new(items)))
    }
    pub(super) fn object(fields: BTreeMap<String, V<'a>>) -> Self {
        Self::Object(Rc::new(RefCell::new(fields)))
    }
    pub(super) fn search_params(params: SearchParamsData) -> Self {
        Self::Host(Host::UrlSearchParams(Rc::new(RefCell::new(params))))
    }
    pub(super) fn url(url: UrlData) -> Self {
        Self::Host(Host::Url(Rc::new(RefCell::new(url))))
    }
    pub(super) fn is_unknown(&self) -> bool {
        matches!(self, Self::Unknown(_))
    }
    pub(super) fn type_name(&self) -> &'static str {
        match self {
            Self::Undefined => "undefined",
            Self::Null => "object",
            Self::Bool(_) => "boolean",
            Self::Number(_) => "number",
            Self::String(_) | Self::Host(Host::DocumentBaseUri | Host::DocumentResolvedUrl(_)) => {
                "string"
            }
            Self::Host(
                Host::MatchMedia
                | Host::EncodeUriComponent
                | Host::DecodeUriComponent
                | Host::ArrayConstructor
                | Host::ObjectConstructor
                | Host::StringConstructor
                | Host::NumberConstructor
                | Host::BooleanConstructor,
            )
            | Self::Function(_) => "function",
            Self::Object(_)
            | Self::Array(_)
            | Self::Element(_)
            | Self::ElementList(_)
            | Self::Host(
                Host::Document
                | Host::Window
                | Host::LocalStorage
                | Host::Location
                | Host::Navigator
                | Host::Dataset(_)
                | Host::ClassList(_)
                | Host::UrlSearchParams(_)
                | Host::Url(_)
                | Host::MediaQueryList(_),
            ) => "object",
            Self::Unknown(_) => "unknown",
        }
    }
}

impl From<Proven> for V<'_> {
    fn from(text: Proven) -> Self {
        text.map_or_else(V::Unknown, V::String)
    }
}

pub(super) struct Function<'a> {
    pub(super) parameters: Vec<String>,
    pub(super) body: Ast<'a>,
    pub(super) expression_body: bool,
    /// Where the function was written.
    pub(super) scope: Scope<'a>,
    pub(super) is_async: bool,
}

/// The variables in reach of a piece of code, and the source text it is written in.
#[derive(Clone)]
pub(super) struct Scope<'a> {
    pub(super) env: EnvRef<'a>,
    pub(super) src: &'a str,
}

impl<'a> Scope<'a> {
    pub(super) fn nested(&self) -> Self {
        Self {
            env: Env::new(Some(self.env.clone())),
            src: self.src,
        }
    }

    pub(super) fn text(&self, node: Ast<'_>) -> &'a str {
        node_text(self.src, node)
    }

    /// Writes to the variable in reach, or defines it here when there is none.
    pub(super) fn assign(&self, name: &str, value: V<'a>) {
        if !Env::assign(&self.env, name, value.clone()) {
            Env::define(&self.env, name, value);
        }
    }
}

pub(super) type EnvRef<'a> = Rc<RefCell<Env<'a>>>;

pub(super) struct Env<'a> {
    vars: BTreeMap<String, V<'a>>,
    parent: Option<EnvRef<'a>>,
}

impl<'a> Env<'a> {
    pub(super) fn new(parent: Option<EnvRef<'a>>) -> EnvRef<'a> {
        Rc::new(RefCell::new(Self {
            vars: BTreeMap::new(),
            parent,
        }))
    }
    pub(super) fn get(env: &EnvRef<'a>, name: &str) -> Option<V<'a>> {
        let (value, parent) = {
            let env = env.borrow();
            (env.vars.get(name).cloned(), env.parent.clone())
        };
        value.or_else(|| parent.and_then(|parent| Self::get(&parent, name)))
    }
    pub(super) fn define(env: &EnvRef<'a>, name: impl Into<String>, value: V<'a>) {
        env.borrow_mut().vars.insert(name.into(), value);
    }
    pub(super) fn assign(env: &EnvRef<'a>, name: &str, value: V<'a>) -> bool {
        let parent = {
            let mut borrowed = env.borrow_mut();
            if borrowed.vars.contains_key(name) {
                borrowed.vars.insert(name.into(), value);
                return true;
            }
            borrowed.parent.clone()
        };
        if let Some(parent) = parent {
            Self::assign(&parent, name, value)
        } else {
            false
        }
    }
}

pub(super) fn truthiness(value: &V<'_>) -> Option<bool> {
    match value {
        V::Undefined | V::Null => Some(false),
        V::Bool(value) => Some(*value),
        V::Number(value) => Some(*value != 0.0 && !value.is_nan()),
        V::String(value) => Some(!value.is_empty()),
        V::Object(_)
        | V::Array(_)
        | V::Function(_)
        | V::Element(_)
        | V::ElementList(_)
        | V::Host(_) => Some(true),
        V::Unknown(_) => None,
    }
}

pub(super) fn js_string_value(value: &V<'_>) -> Option<String> {
    match value {
        V::Undefined => Some("undefined".into()),
        V::Null => Some("null".into()),
        V::Bool(value) => Some(value.to_string()),
        V::Number(value) => {
            if value.fract() == 0.0 && value.is_finite() {
                Some(format!("{}", *value as i64))
            } else {
                Some(value.to_string())
            }
        }
        V::String(value) => Some(value.clone()),
        V::Array(items) => {
            let items = items.borrow();
            let mut parts = Vec::new();
            for item in items.iter() {
                parts.push(js_string_value(item)?);
            }
            Some(parts.join(","))
        }
        V::Host(Host::DocumentBaseUri | Host::DocumentResolvedUrl(_)) => None,
        V::Host(Host::Url(url)) => url.borrow().href().ok(),
        V::Host(Host::UrlSearchParams(params)) => params.borrow().serialized().ok(),
        V::Object(_) | V::Element(_) | V::ElementList(_) | V::Host(_) => {
            Some("[object Object]".into())
        }
        V::Function(_) => Some("function".into()),
        V::Unknown(_) => None,
    }
}

fn is_unproven_string(value: &V<'_>) -> bool {
    matches!(
        value,
        V::Host(Host::DocumentBaseUri | Host::DocumentResolvedUrl(_))
    )
}

pub(super) fn strict_equal<'x>(left: &V<'x>, right: &V<'x>) -> Option<bool> {
    match (left, right) {
        (V::Undefined, V::Undefined) | (V::Null, V::Null) => Some(true),
        (V::Bool(a), V::Bool(b)) => Some(a == b),
        (V::Number(a), V::Number(b)) => Some(a == b),
        (V::String(a), V::String(b)) => Some(a == b),
        (V::Element(a), V::Element(b)) => Some(a == b),
        (V::Object(a), V::Object(b)) => Some(Rc::ptr_eq(a, b)),
        (V::Array(a), V::Array(b)) => Some(Rc::ptr_eq(a, b)),
        (V::Function(a), V::Function(b)) => Some(Rc::ptr_eq(a, b)),
        (V::Unknown(_), _) | (_, V::Unknown(_)) => None,
        (a, b) if is_unproven_string(a) || is_unproven_string(b) => None,
        _ => Some(false),
    }
}

pub(super) fn loose_equal<'x>(left: &V<'x>, right: &V<'x>) -> Option<bool> {
    if let Some(equal) = strict_equal(left, right) {
        return Some(equal);
    }
    match (left, right) {
        (V::Null, V::Undefined) | (V::Undefined, V::Null) => Some(true),
        (V::Unknown(_), _) | (_, V::Unknown(_)) => None,
        (a, b) if is_unproven_string(a) || is_unproven_string(b) => None,
        _ => Some(false),
    }
}

pub(super) fn numeric(value: &V<'_>) -> Option<f64> {
    match value {
        V::Number(value) => Some(*value),
        V::Bool(value) => Some(if *value { 1.0 } else { 0.0 }),
        V::String(value) => value.trim().parse().ok(),
        V::Null => Some(0.0),
        _ => None,
    }
}

pub(super) fn iterated_values<'a>(value: V<'a>) -> Option<Vec<V<'a>>> {
    match value {
        V::Array(items) => Some(items.borrow().iter().cloned().collect()),
        V::ElementList(items) => Some(items.into_iter().map(V::Element).collect()),
        V::String(text) => Some(text.chars().map(|c| V::String(c.to_string())).collect()),
        _ => None,
    }
}

pub(super) fn object_key(key: V<'_>) -> Option<String> {
    match key {
        V::String(text) => Some(text),
        V::Number(number) => js_string_value(&V::Number(number)),
        V::Bool(value) => Some(value.to_string()),
        _ => None,
    }
}

/// Writes one array item. Missing items before it become undefined.
pub(super) fn set_item<'a>(items: &mut Vec<V<'a>>, index: usize, value: V<'a>) {
    if index >= items.len() {
        items.resize(index + 1, V::Undefined);
    }
    items[index] = value;
}
