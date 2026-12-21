//! Bounded first-visit analysis for a document's own JavaScript.
//!
//! This interpreter is deliberately small and conservative. It models syntax and host
//! objects from the ECMAScript and DOM specifications; unsupported or unbounded behavior
//! produces unknown evidence rather than a guessed DOM value.

use super::{Dom, normalize_relative, project_relative, safe_project_path};
use dui_core::source_model as m;
use serde_json::Value;
use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
    rc::Rc,
};
use tree_sitter::{Node as Ast, Parser, Tree};

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum AttrFact {
    Value(Value),
    Unknown(String),
    Removed,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum TextFact {
    Value(String),
    Unknown(String),
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct ScriptFacts {
    pub(crate) attrs: BTreeMap<usize, BTreeMap<String, AttrFact>>,
    pub(crate) text: BTreeMap<usize, TextFact>,
    pub(crate) changed_sources: BTreeSet<usize>,
    pub(crate) has_unproven_effects: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
enum AttrRuntime {
    Present(String),
    Unknown(String),
    Absent,
}

impl AttrRuntime {
    fn text(&self) -> Option<&str> {
        match self {
            Self::Present(text) => Some(text),
            Self::Unknown(_) | Self::Absent => None,
        }
    }
}

#[derive(Clone)]
struct DomState {
    attrs: BTreeMap<usize, BTreeMap<String, AttrRuntime>>,
    text: BTreeMap<usize, TextFact>,
}

#[derive(Clone, Debug)]
enum SearchParamsData {
    Known(Vec<(String, String)>),
    Unknown(String),
}

#[derive(Clone, Debug)]
struct UrlData {
    absolute: Option<url::Url>,
    params: Rc<RefCell<SearchParamsData>>,
    hash: Option<String>,
}

impl UrlData {
    fn from_absolute(parsed: url::Url) -> Self {
        let pairs: Vec<(String, String)> = parsed
            .query_pairs()
            .map(|(k, v)| (k.into_owned(), v.into_owned()))
            .collect();
        let hash = Some(
            parsed
                .fragment()
                .map(|fragment| format!("#{fragment}"))
                .unwrap_or_default(),
        );
        Self {
            absolute: Some(parsed),
            params: Rc::new(RefCell::new(SearchParamsData::Known(pairs))),
            hash,
        }
    }

    fn from_relative_to_document_base(raw: &str, base_query_known_empty: bool) -> Option<Self> {
        let dummy_base = url::Url::parse("https://dui.invalid/dir/page").ok()?;
        let parsed = dummy_base.join(raw).ok()?;
        let before_hash = raw.split('#').next().unwrap_or(raw);
        // RFC 3986 §5.2.2: when the reference carries a non-empty path or explicit query, the
        // target query is completely independent of the base URL's query.
        let params = if !before_hash.is_empty() || base_query_known_empty {
            let pairs: Vec<(String, String)> = parsed
                .query_pairs()
                .map(|(k, v)| (k.into_owned(), v.into_owned()))
                .collect();
            SearchParamsData::Known(pairs)
        } else {
            SearchParamsData::Unknown("query inherits from unproven base URL".into())
        };
        let hash = Some(
            parsed
                .fragment()
                .map(|fragment| format!("#{fragment}"))
                .unwrap_or_default(),
        );
        Some(Self {
            absolute: None,
            params: Rc::new(RefCell::new(params)),
            hash,
        })
    }

    fn href<'a>(&self) -> V<'a> {
        let Some(mut parsed) = self.absolute.clone() else {
            return V::unknown("resolved URL depends on document base URI");
        };
        match &*self.params.borrow() {
            SearchParamsData::Known(pairs) => {
                if pairs.is_empty() {
                    parsed.set_query(None);
                } else {
                    parsed.query_pairs_mut().clear().extend_pairs(pairs.iter());
                }
                V::String(parsed.into())
            }
            SearchParamsData::Unknown(reason) => V::unknown(reason.clone()),
        }
    }

    fn search<'a>(&self) -> V<'a> {
        match &*self.params.borrow() {
            SearchParamsData::Known(pairs) => {
                if pairs.is_empty() {
                    V::String(String::new())
                } else {
                    let mut serializer = url::form_urlencoded::Serializer::new(String::new());
                    serializer.extend_pairs(pairs.iter());
                    V::String(format!("?{}", serializer.finish()))
                }
            }
            SearchParamsData::Unknown(reason) => V::unknown(reason.clone()),
        }
    }
}

#[derive(Clone, Debug)]
enum Host {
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
enum V<'a> {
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
    fn unknown(reason: impl Into<String>) -> Self {
        Self::Unknown(reason.into())
    }
    fn is_unknown(&self) -> bool {
        matches!(self, Self::Unknown(_))
    }
    fn type_name(&self) -> &'static str {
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

struct Function<'a> {
    parameters: Vec<String>,
    body: Ast<'a>,
    expression_body: bool,
    env: EnvRef<'a>,
    is_async: bool,
    source: &'a str,
}

type EnvRef<'a> = Rc<RefCell<Env<'a>>>;

struct Env<'a> {
    vars: BTreeMap<String, V<'a>>,
    parent: Option<EnvRef<'a>>,
}

impl<'a> Env<'a> {
    fn new(parent: Option<EnvRef<'a>>) -> EnvRef<'a> {
        Rc::new(RefCell::new(Self {
            vars: BTreeMap::new(),
            parent,
        }))
    }
    fn get(env: &EnvRef<'a>, name: &str) -> Option<V<'a>> {
        let (value, parent) = {
            let env = env.borrow();
            (env.vars.get(name).cloned(), env.parent.clone())
        };
        value.or_else(|| parent.and_then(|parent| Self::get(&parent, name)))
    }
    fn define(env: &EnvRef<'a>, name: impl Into<String>, value: V<'a>) {
        env.borrow_mut().vars.insert(name.into(), value);
    }
    fn assign(env: &EnvRef<'a>, name: &str, value: V<'a>) -> bool {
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

#[derive(Clone, Copy, Eq, PartialEq)]
enum Tri {
    No,
    Maybe,
    Yes,
}

impl Tri {
    fn and(self, other: Self) -> Self {
        match (self, other) {
            (Self::No, _) | (_, Self::No) => Self::No,
            (Self::Yes, Self::Yes) => Self::Yes,
            _ => Self::Maybe,
        }
    }
}

#[derive(Clone)]
struct ScriptInput {
    project_path: String,
    source: String,
    defer: bool,
    async_script: bool,
    cutoff: usize,
    location: m::Location,
}

struct CollectedScripts {
    inputs: Vec<ScriptInput>,
    unproven: Option<String>,
}

struct Interpreter<'a> {
    dom: &'a Dom,
    parents: BTreeMap<usize, usize>,
    state: DomState,
    initial_text: BTreeMap<usize, String>,
    global: EnvRef<'a>,
    dom_content_loaded: Vec<V<'a>>,
    load: Vec<V<'a>>,
    cutoff: usize,
    work: usize,
    call_depth: usize,
    unproven_effects: Vec<String>,
}

fn children(node: Ast<'_>) -> Vec<Ast<'_>> {
    let mut cursor = node.walk();
    node.children(&mut cursor).collect()
}

fn named_children(node: Ast<'_>) -> Vec<Ast<'_>> {
    let mut cursor = node.walk();
    node.named_children(&mut cursor).collect()
}

fn field<'n>(node: Ast<'n>, name: &str) -> Option<Ast<'n>> {
    node.child_by_field_name(name)
}

fn first_named(node: Ast<'_>) -> Option<Ast<'_>> {
    let mut cursor = node.walk();
    node.named_children(&mut cursor).next()
}

fn node_text<'s>(src: &'s str, node: Ast<'_>) -> &'s str {
    node.utf8_text(src.as_bytes()).unwrap_or_default()
}

fn js_string(raw: &str) -> String {
    let body = raw
        .strip_prefix(['"', '\'', '`'])
        .and_then(|rest| rest.strip_suffix(['"', '\'', '`']))
        .unwrap_or(raw);
    let mut out = String::new();
    let mut chars = body.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        let Some(escaped) = chars.next() else {
            break;
        };
        match escaped {
            'n' => out.push('\n'),
            'r' => out.push('\r'),
            't' => out.push('\t'),
            'b' => out.push('\u{8}'),
            'f' => out.push('\u{c}'),
            'v' => out.push('\u{b}'),
            '0' => out.push('\0'),
            '\\' => out.push('\\'),
            '\'' => out.push('\''),
            '"' => out.push('"'),
            '`' => out.push('`'),
            '$' => out.push('$'),
            'x' => {
                let hex: String = chars.by_ref().take(2).collect();
                if let Ok(value) = u32::from_str_radix(&hex, 16)
                    && let Some(c) = char::from_u32(value)
                {
                    out.push(c);
                }
            }
            'u' => {
                if chars.peek() == Some(&'{') {
                    chars.next();
                    let mut hex = String::new();
                    for c in chars.by_ref() {
                        if c == '}' {
                            break;
                        }
                        hex.push(c);
                    }
                    if let Ok(value) = u32::from_str_radix(&hex, 16)
                        && let Some(c) = char::from_u32(value)
                    {
                        out.push(c);
                    }
                } else {
                    let hex: String = chars.by_ref().take(4).collect();
                    if let Ok(value) = u32::from_str_radix(&hex, 16)
                        && let Some(c) = char::from_u32(value)
                    {
                        out.push(c);
                    }
                }
            }
            '\n' => {}
            other => out.push(other),
        }
    }
    out
}

fn truthiness(value: &V<'_>) -> Option<bool> {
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

fn js_string_value(value: &V<'_>) -> Option<String> {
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
        V::Host(Host::Url(url)) => match url.borrow().href() {
            V::String(text) => Some(text),
            _ => None,
        },
        V::Host(Host::UrlSearchParams(params)) => match &*params.borrow() {
            SearchParamsData::Known(pairs) => {
                let mut serializer = url::form_urlencoded::Serializer::new(String::new());
                serializer.extend_pairs(pairs.iter());
                Some(serializer.finish())
            }
            SearchParamsData::Unknown(_) => None,
        },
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

fn strict_equal<'x>(left: &V<'x>, right: &V<'x>) -> Option<bool> {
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

fn loose_equal<'x>(left: &V<'x>, right: &V<'x>) -> Option<bool> {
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

fn static_attr_text(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Bool(true) => String::new(),
        Value::Bool(false) => "false".into(),
        Value::Number(number) => number.to_string(),
        Value::Null => "null".into(),
        other => other.to_string(),
    }
}

fn initial_attrs(dom: &Dom, index: usize) -> BTreeMap<String, AttrRuntime> {
    dom.nodes[index]
        .attrs
        .iter()
        .map(|(name, value)| (name.clone(), AttrRuntime::Present(static_attr_text(value))))
        .collect()
}

fn initial_text(dom: &Dom, index: usize) -> String {
    fn visit(dom: &Dom, index: usize, out: &mut String) {
        let node = &dom.nodes[index];
        if let Some(text) = &node.text {
            out.push_str(text);
        }
        for child in &node.children {
            visit(dom, *child, out);
        }
    }
    let mut out = String::new();
    visit(dom, index, &mut out);
    out
}

fn split_selector_list(selector: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut depth = 0usize;
    let mut current = String::new();
    for c in selector.chars() {
        match c {
            '[' | '(' => depth += 1,
            ']' | ')' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                if !current.trim().is_empty() {
                    out.push(current.trim().into());
                }
                current.clear();
                continue;
            }
            _ => {}
        }
        current.push(c);
    }
    if !current.trim().is_empty() {
        out.push(current.trim().into());
    }
    out
}

fn selector_compounds(selector: &str) -> Option<Vec<(String, bool)>> {
    let mut out = Vec::new();
    let mut current = String::new();
    let mut bracket = 0usize;
    let mut child = false;
    let mut pending_child = false;
    for c in selector.trim().chars() {
        match c {
            '[' => bracket += 1,
            ']' => bracket = bracket.saturating_sub(1),
            '>' if bracket == 0 => {
                if !current.trim().is_empty() {
                    out.push((current.trim().to_owned(), child));
                    current.clear();
                }
                pending_child = true;
                continue;
            }
            c if c.is_whitespace() && bracket == 0 => {
                if !current.trim().is_empty() {
                    out.push((current.trim().to_owned(), child));
                    current.clear();
                    child = pending_child;
                    pending_child = false;
                }
                continue;
            }
            _ => {}
        }
        current.push(c);
    }
    if bracket != 0 {
        return None;
    }
    if !current.trim().is_empty() {
        out.push((current.trim().to_owned(), child || pending_child));
    }
    (!out.is_empty()).then_some(out)
}

struct SimpleCompound {
    tag: Option<String>,
    classes: Vec<String>,
    id: Option<String>,
    attrs: Vec<(String, Option<String>)>,
}

fn parse_simple_compound(compound: &str) -> Option<SimpleCompound> {
    let bytes = compound.as_bytes();
    let mut at = 0usize;
    let mut tag = None;
    if at < bytes.len() && (bytes[at] as char).is_ascii_alphabetic() {
        let start = at;
        while at < bytes.len() && (bytes[at] as char).is_ascii_alphanumeric() {
            at += 1;
        }
        tag = Some(compound[start..at].to_ascii_lowercase());
    }
    let mut id = None;
    let mut classes = Vec::new();
    let mut attrs = Vec::new();
    while at < bytes.len() {
        match bytes[at] {
            b'#' | b'.' => {
                let class = bytes[at] == b'.';
                at += 1;
                let start = at;
                while at < bytes.len() && !matches!(bytes[at], b'#' | b'.' | b'[' | b':' | b'*') {
                    at += 1;
                }
                let name = &compound[start..at];
                if name.is_empty() {
                    return None;
                }
                if class {
                    classes.push(name.to_owned());
                } else {
                    id = Some(name.to_owned());
                }
            }
            b'[' => {
                at += 1;
                let start = at;
                while at < bytes.len() && bytes[at] != b']' {
                    at += 1;
                }
                if at >= bytes.len() {
                    return None;
                }
                let inner = compound[start..at].trim();
                at += 1;
                if let Some((name, raw)) = inner.split_once('=') {
                    let raw = raw
                        .trim()
                        .trim_start_matches(['"', '\''])
                        .trim_end_matches(['"', '\'']);
                    attrs.push((name.trim().to_ascii_lowercase(), Some(raw.to_owned())));
                } else if !inner.is_empty() {
                    attrs.push((inner.to_ascii_lowercase(), None));
                } else {
                    return None;
                }
            }
            b'*' => at += 1,
            _ => return None,
        }
    }
    Some(SimpleCompound {
        tag,
        classes,
        id,
        attrs,
    })
}

impl<'a> Interpreter<'a> {
    fn new(dom: &'a Dom) -> Self {
        let mut parents = BTreeMap::new();
        for (index, node) in dom.nodes.iter().enumerate() {
            for child in &node.children {
                parents.insert(*child, index);
            }
        }
        let mut attrs = BTreeMap::new();
        let mut initial_text_map = BTreeMap::new();
        for (index, node) in dom.nodes.iter().enumerate() {
            if node.tag.is_some() {
                attrs.insert(index, initial_attrs(dom, index));
                initial_text_map.insert(index, initial_text(dom, index));
            }
        }
        Self {
            dom,
            parents,
            state: DomState {
                attrs,
                text: BTreeMap::new(),
            },
            initial_text: initial_text_map,
            global: Env::new(None),
            dom_content_loaded: vec![],
            load: vec![],
            cutoff: usize::MAX,
            work: 65_536,
            call_depth: 0,
            unproven_effects: vec![],
        }
    }

    fn spend(&mut self) -> bool {
        if self.work == 0 {
            self.unproven_effects
                .push("script analysis work budget exceeded".into());
            return false;
        }
        self.work -= 1;
        true
    }

    fn unknown(&mut self, node: Ast<'a>, src: &'a str) -> V<'a> {
        V::unknown(format!(
            "unsupported script expression `{}`",
            node_text(src, node)
        ))
    }

    fn global_unknown_effect(&mut self, reason: impl Into<String>) {
        self.unproven_effects.push(reason.into());
    }

    fn attr(&self, index: usize, name: &str) -> Option<&AttrRuntime> {
        self.state
            .attrs
            .get(&index)
            .and_then(|attrs| attrs.get(&name.to_ascii_lowercase()))
    }

    fn set_attr(&mut self, index: usize, name: &str, value: AttrRuntime) {
        self.state
            .attrs
            .entry(index)
            .or_default()
            .insert(name.to_ascii_lowercase(), value);
    }

    fn element_text(&self, index: usize) -> String {
        if let Some(text) = self.state.text.get(&index) {
            return match text {
                TextFact::Value(value) => value.clone(),
                TextFact::Unknown(_) => return String::new(),
            };
        }
        self.initial_text.get(&index).cloned().unwrap_or_default()
    }

    fn set_text(&mut self, index: usize, value: V<'a>, reason: String) {
        let fact = match js_string_value(&value) {
            Some(text) if !value.is_unknown() => TextFact::Value(text),
            _ => TextFact::Unknown(reason),
        };
        self.state.text.insert(index, fact);
    }

    fn visible_element(&self, index: usize) -> bool {
        self.dom.nodes[index].tag.is_some()
            && self.dom.nodes[index].location.start < self.cutoff as u32
    }

    fn compound_match(&self, index: usize, compound: &str) -> Tri {
        let Some(compound) = parse_simple_compound(compound) else {
            return Tri::Maybe;
        };
        let node = &self.dom.nodes[index];
        if let Some(tag) = compound.tag
            && node.tag.as_deref() != Some(tag.as_str())
        {
            return Tri::No;
        }
        let mut result = Tri::Yes;
        if let Some(id) = compound.id {
            result = result.and(match self.attr(index, "id") {
                Some(AttrRuntime::Present(actual)) if *actual == id => Tri::Yes,
                Some(AttrRuntime::Unknown(_)) => Tri::Maybe,
                _ => Tri::No,
            });
        }
        for class in compound.classes {
            result = result.and(match self.attr(index, "class") {
                Some(AttrRuntime::Present(actual)) => {
                    if actual.split_ascii_whitespace().any(|part| part == class) {
                        Tri::Yes
                    } else {
                        Tri::No
                    }
                }
                Some(AttrRuntime::Unknown(_)) => Tri::Maybe,
                _ => Tri::No,
            });
        }
        for (name, expected) in compound.attrs {
            result = result.and(match (self.attr(index, &name), expected) {
                (Some(AttrRuntime::Present(_)), None) => Tri::Yes,
                (Some(AttrRuntime::Present(actual)), Some(expected)) if *actual == expected => {
                    Tri::Yes
                }
                (Some(AttrRuntime::Unknown(_)), _) => Tri::Maybe,
                (Some(AttrRuntime::Present(_)), Some(_))
                | (Some(AttrRuntime::Absent), _)
                | (None, _) => Tri::No,
            });
        }
        result
    }

    fn selector_match_one(&self, index: usize, selector: &str) -> Tri {
        let Some(compounds) = selector_compounds(selector) else {
            return Tri::Maybe;
        };
        let Some((subject, _)) = compounds.last().cloned() else {
            return Tri::Maybe;
        };
        let mut result = self.compound_match(index, &subject);
        if result == Tri::No || compounds.len() == 1 {
            return result;
        }
        let mut current = self.parents.get(&index).copied();
        for (compound, child_combinator) in compounds.iter().rev().skip(1) {
            let mut found = Tri::No;
            while let Some(ancestor) = current {
                let state = self.compound_match(ancestor, compound);
                if state != Tri::No {
                    found = found.and(state);
                    if state == Tri::Yes {
                        current = self.parents.get(&ancestor).copied();
                        break;
                    }
                }
                if *child_combinator {
                    break;
                }
                current = self.parents.get(&ancestor).copied();
            }
            result = result.and(found);
            if result == Tri::No {
                return result;
            }
        }
        result
    }

    fn selector_match(&self, index: usize, selector: &str) -> Tri {
        let parts = split_selector_list(selector);
        if parts.is_empty() {
            return Tri::Maybe;
        }
        let mut any_yes = false;
        let mut any_maybe = false;
        for part in parts {
            match self.selector_match_one(index, &part) {
                Tri::Yes => any_yes = true,
                Tri::Maybe => any_maybe = true,
                Tri::No => {}
            }
        }
        if any_yes {
            Tri::Yes
        } else if any_maybe {
            Tri::Maybe
        } else {
            Tri::No
        }
    }

    fn query_all(&mut self, selector: &str, root: Option<usize>) -> V<'a> {
        let mut out = Vec::new();
        let mut uncertain = false;
        let candidates: Vec<usize> = match root {
            Some(root) => {
                let mut values = Vec::new();
                fn descendants(dom: &Dom, index: usize, out: &mut Vec<usize>) {
                    for child in &dom.nodes[index].children {
                        if dom.nodes[*child].tag.is_some() {
                            out.push(*child);
                        }
                        descendants(dom, *child, out);
                    }
                }
                descendants(self.dom, root, &mut values);
                values
            }
            None => (0..self.dom.nodes.len()).collect::<Vec<_>>(),
        };
        for index in candidates {
            if !self.visible_element(index) {
                continue;
            }
            match self.selector_match(index, selector) {
                Tri::Yes => out.push(index),
                Tri::Maybe => uncertain = true,
                Tri::No => {}
            }
        }
        if uncertain {
            V::unknown(format!(
                "selector `{selector}` depends on unproven DOM state"
            ))
        } else {
            V::ElementList(out)
        }
    }

    fn query_one(&mut self, selector: &str, root: Option<usize>) -> V<'a> {
        match self.query_all(selector, root) {
            V::ElementList(items) => items.first().copied().map(V::Element).unwrap_or(V::Null),
            other => other,
        }
    }

    fn get_element_by_id(&mut self, id: &str) -> V<'a> {
        let mut uncertain = false;
        for index in 0..self.dom.nodes.len() {
            if !self.visible_element(index) || self.dom.nodes[index].tag.is_none() {
                continue;
            }
            match self.attr(index, "id") {
                Some(AttrRuntime::Present(actual)) if actual == id => return V::Element(index),
                Some(AttrRuntime::Unknown(_)) => uncertain = true,
                _ => {}
            }
        }
        if uncertain {
            V::unknown("element id is unproven")
        } else {
            V::Null
        }
    }

    fn env_value(&mut self, name: &str) -> V<'a> {
        if let Some(value) = Env::get(&self.global, name) {
            return value;
        }
        match name {
            "undefined" => V::Undefined,
            "NaN" => V::Number(f64::NAN),
            "Infinity" => V::Number(f64::INFINITY),
            "document" => V::Host(Host::Document),
            "window" | "globalThis" => V::Host(Host::Window),
            "localStorage" => V::Host(Host::LocalStorage),
            "navigator" => V::Host(Host::Navigator),
            "location" => V::Host(Host::Location),
            "matchMedia" => V::Host(Host::MatchMedia),
            "encodeURIComponent" => V::Host(Host::EncodeUriComponent),
            "decodeURIComponent" => V::Host(Host::DecodeUriComponent),
            "Array" => V::Host(Host::ArrayConstructor),
            "Object" => V::Host(Host::ObjectConstructor),
            "String" => V::Host(Host::StringConstructor),
            "Number" => V::Host(Host::NumberConstructor),
            "Boolean" => V::Host(Host::BooleanConstructor),
            "URLSearchParams" | "URL" => V::unknown(format!(
                "host constructor {name} is only available through new"
            )),
            _ => V::unknown(format!("unknown global `{name}`")),
        }
    }

    fn object_key(&mut self, key: V<'a>) -> Option<String> {
        match key {
            V::String(text) => Some(text),
            V::Number(number) => js_string_value(&V::Number(number)),
            V::Bool(value) => Some(value.to_string()),
            _ => None,
        }
    }

    fn get_property(
        &mut self,
        object: &V<'a>,
        property: &str,
        src: &'a str,
        node: Ast<'_>,
    ) -> V<'a> {
        match object {
            V::Unknown(reason) => V::unknown(reason.clone()),
            V::Undefined | V::Null => V::unknown("property read of nullish value"),
            V::Object(fields) => fields
                .borrow()
                .get(property)
                .cloned()
                .unwrap_or(V::Undefined),
            V::Array(items) if property == "length" => V::Number(items.borrow().len() as f64),
            V::String(text) if property == "length" => V::Number(text.chars().count() as f64),
            V::Element(index) => self.element_property(*index, property),
            V::ElementList(items) if property == "length" => V::Number(items.len() as f64),
            V::Host(Host::Document) => match property {
                "documentElement" => self
                    .dom
                    .nodes
                    .iter()
                    .position(|node| node.tag.as_deref() == Some("html"))
                    .map(V::Element)
                    .unwrap_or(V::Null),
                "body" => self
                    .dom
                    .nodes
                    .iter()
                    .position(|node| node.tag.as_deref() == Some("body"))
                    .map(V::Element)
                    .unwrap_or(V::Null),
                "hidden" => V::Bool(false),
                "baseURI" => V::Host(Host::DocumentBaseUri),
                _ => V::unknown(format!("unsupported document property {property}")),
            },
            V::Host(Host::Window) => match property {
                "document" => V::Host(Host::Document),
                "localStorage" => V::Host(Host::LocalStorage),
                "navigator" => V::Host(Host::Navigator),
                "location" => V::Host(Host::Location),
                "matchMedia" => V::Host(Host::MatchMedia),
                "encodeURIComponent" => V::Host(Host::EncodeUriComponent),
                "decodeURIComponent" => V::Host(Host::DecodeUriComponent),
                _ => V::unknown(format!("unsupported window property {property}")),
            },
            V::Host(Host::Location) => match property {
                "search" => V::String(String::new()),
                "hash" => V::String(String::new()),
                "href" => V::unknown("the document URL is host input"),
                _ => V::unknown(format!("unsupported location property {property}")),
            },
            V::Host(Host::Navigator) => match property {
                "language" | "userAgent" => {
                    V::unknown(format!("navigator.{property} is a host-set browser value"))
                }
                _ => V::unknown(format!("unsupported navigator property {property}")),
            },
            V::Host(Host::Dataset(index)) => {
                let name = dataset_name(property);
                match self.attr(*index, &name) {
                    Some(AttrRuntime::Present(text)) => V::String(text.clone()),
                    Some(AttrRuntime::Unknown(reason)) => V::unknown(reason.clone()),
                    Some(AttrRuntime::Absent) | None => V::Undefined,
                }
            }
            V::Host(Host::Url(url)) => {
                let data = url.borrow();
                match property {
                    "href" => data.href(),
                    "search" => data.search(),
                    "searchParams" => V::Host(Host::UrlSearchParams(data.params.clone())),
                    "hash" => data
                        .hash
                        .clone()
                        .map(V::String)
                        .unwrap_or_else(|| V::unknown("unproven URL hash")),
                    "pathname" => data
                        .absolute
                        .as_ref()
                        .map(|parsed| V::String(parsed.path().to_owned()))
                        .unwrap_or_else(|| {
                            V::unknown("resolved URL pathname depends on document base URI")
                        }),
                    "origin" => data
                        .absolute
                        .as_ref()
                        .map(|parsed| V::String(parsed.origin().ascii_serialization()))
                        .unwrap_or_else(|| {
                            V::unknown("resolved URL origin depends on document base URI")
                        }),
                    "protocol" => data
                        .absolute
                        .as_ref()
                        .map(|parsed| V::String(format!("{}:", parsed.scheme())))
                        .unwrap_or_else(|| {
                            V::unknown("resolved URL protocol depends on document base URI")
                        }),
                    "host" => data
                        .absolute
                        .as_ref()
                        .map(|parsed| {
                            let host = parsed.host_str().unwrap_or_default();
                            match parsed.port() {
                                Some(port) => V::String(format!("{host}:{port}")),
                                None => V::String(host.to_owned()),
                            }
                        })
                        .unwrap_or_else(|| {
                            V::unknown("resolved URL host depends on document base URI")
                        }),
                    "hostname" => data
                        .absolute
                        .as_ref()
                        .map(|parsed| V::String(parsed.host_str().unwrap_or_default().to_owned()))
                        .unwrap_or_else(|| {
                            V::unknown("resolved URL hostname depends on document base URI")
                        }),
                    _ => V::unknown(format!("unsupported URL property {property}")),
                }
            }
            V::Host(Host::MediaQueryList(query)) => match property {
                "media" => V::String(query.clone()),
                "matches" => {
                    V::unknown("matchMedia().matches depends on the viewport and media environment")
                }
                _ => V::unknown(format!("unsupported MediaQueryList property {property}")),
            },
            _ => V::unknown(format!(
                "unsupported property {property} on {}",
                node_text(src, node)
            )),
        }
    }

    fn element_property(&self, index: usize, property: &str) -> V<'a> {
        match property {
            "textContent" => V::String(self.element_text(index)),
            "dataset" => V::Host(Host::Dataset(index)),
            "classList" => V::Host(Host::ClassList(index)),
            "className" => match self.attr(index, "class") {
                Some(AttrRuntime::Present(text)) => V::String(text.clone()),
                Some(AttrRuntime::Unknown(reason)) => V::unknown(reason.clone()),
                Some(AttrRuntime::Absent) | None => V::String(String::new()),
            },
            "href" => match self.attr(index, "href") {
                Some(AttrRuntime::Present(text)) => {
                    if url::Url::parse(text).is_ok() {
                        V::String(text.clone())
                    } else {
                        // HTMLHyperlinkElementUtils.href resolves relative URLs against
                        // document.baseURI; keep the relative reference so `new URL(link.href)`
                        // can prove RFC 3986 §5.2.2 query/hash parts while base-dependent parts
                        // stay unresolved.
                        V::Host(Host::DocumentResolvedUrl(text.clone()))
                    }
                }
                Some(AttrRuntime::Unknown(reason)) => V::unknown(reason.clone()),
                Some(AttrRuntime::Absent) | None => V::String(String::new()),
            },
            "lang" | "alt" | "src" | "id" | "title" | "type" => match self.attr(index, property) {
                Some(AttrRuntime::Present(text)) => V::String(text.clone()),
                Some(AttrRuntime::Unknown(reason)) => V::unknown(reason.clone()),
                Some(AttrRuntime::Absent) | None => V::String(String::new()),
            },
            "tabIndex" => match self.attr(index, "tabindex") {
                Some(AttrRuntime::Present(text)) => text
                    .trim()
                    .parse::<i64>()
                    .map(|value| V::Number(value as f64))
                    .unwrap_or_else(|_| V::unknown("non-numeric tabindex attribute")),
                Some(AttrRuntime::Unknown(reason)) => V::unknown(reason.clone()),
                Some(AttrRuntime::Absent) | None => {
                    V::unknown("default tabIndex depends on element focusability")
                }
            },
            "value" => self.element_value(index),
            "hash" => match self.attr(index, "href") {
                Some(AttrRuntime::Present(href)) => V::String(
                    href.split_once('#')
                        .map(|(_, hash)| format!("#{hash}"))
                        .unwrap_or_default(),
                ),
                Some(AttrRuntime::Unknown(reason)) => V::unknown(reason.clone()),
                Some(AttrRuntime::Absent) | None => V::String(String::new()),
            },
            "open" => V::Bool(matches!(
                self.attr(index, "open"),
                Some(AttrRuntime::Present(_))
            )),
            _ => V::unknown(format!("unsupported element property {property}")),
        }
    }

    fn element_value(&self, index: usize) -> V<'a> {
        if let Some(value) = self.attr(index, "value").and_then(|value| value.text()) {
            return V::String(value.to_owned());
        }
        if self.dom.nodes[index].tag.as_deref() == Some("select") {
            for child in &self.dom.nodes[index].children {
                if self.dom.nodes[*child].tag.as_deref() == Some("option")
                    && matches!(self.attr(*child, "selected"), Some(AttrRuntime::Present(_)))
                {
                    return self
                        .attr(*child, "value")
                        .and_then(|value| value.text().map(str::to_owned))
                        .map(V::String)
                        .unwrap_or_else(|| V::String(self.element_text(*child)));
                }
            }
            for child in &self.dom.nodes[index].children {
                if self.dom.nodes[*child].tag.as_deref() == Some("option") {
                    return self
                        .attr(*child, "value")
                        .and_then(|value| value.text().map(str::to_owned))
                        .map(V::String)
                        .unwrap_or_else(|| V::String(self.element_text(*child)));
                }
            }
        }
        V::String(String::new())
    }

    fn set_property(&mut self, object: V<'a>, property: &str, value: V<'a>) -> bool {
        match object {
            V::Object(fields) => {
                fields.borrow_mut().insert(property.into(), value);
                true
            }
            V::Array(items) => {
                if let Ok(index) = property.parse::<usize>() {
                    let mut items = items.borrow_mut();
                    if index >= items.len() {
                        items.resize(index + 1, V::Undefined);
                    }
                    items[index] = value;
                }
                true
            }
            V::Element(index) => self.set_element_property(index, property, value),
            V::Host(Host::Dataset(index)) => {
                let name = dataset_name(property);
                self.assign_reflected_attr(index, &name, value);
                true
            }
            V::Host(Host::Window) if property == "onload" => {
                self.load.push(value);
                true
            }
            V::Host(Host::Document) if property == "onload" => {
                self.load.push(value);
                true
            }
            V::Host(Host::Location) if property == "href" => {
                self.global_unknown_effect(
                    "load-time navigation makes the first document unproven",
                );
                true
            }
            _ => false,
        }
    }

    fn class_tokens(&self, index: usize) -> Option<Vec<String>> {
        match self.attr(index, "class") {
            Some(AttrRuntime::Present(text)) => {
                let mut out = Vec::new();
                for token in text.split_ascii_whitespace() {
                    if !out.iter().any(|existing| existing == token) {
                        out.push(token.to_owned());
                    }
                }
                Some(out)
            }
            Some(AttrRuntime::Absent) | None => Some(vec![]),
            Some(AttrRuntime::Unknown(_)) => None,
        }
    }

    fn write_class_tokens(&mut self, index: usize, tokens: Vec<String>) {
        self.set_attr(index, "class", AttrRuntime::Present(tokens.join(" ")));
    }

    fn class_list_method(&mut self, index: usize, method: &str, args: &[V<'a>]) -> V<'a> {
        let token = args.first().and_then(js_string_value);
        let Some(token) = token else {
            return V::unknown("unproven class token");
        };
        if token.is_empty() || token.chars().any(char::is_whitespace) {
            return V::unknown("invalid class token");
        }
        match method {
            "contains" => self
                .class_tokens(index)
                .map(|tokens| V::Bool(tokens.contains(&token)))
                .unwrap_or_else(|| V::unknown("element class list is unproven")),
            "add" | "remove" | "toggle" => {
                let Some(mut tokens) = self.class_tokens(index) else {
                    return V::unknown("element class list is unproven");
                };
                let present = tokens.iter().position(|existing| *existing == token);
                let result = match method {
                    "add" => {
                        if present.is_none() {
                            tokens.push(token);
                        }
                        V::Undefined
                    }
                    "remove" => {
                        if let Some(position) = present {
                            tokens.remove(position);
                        }
                        V::Undefined
                    }
                    _ => {
                        let force = args.get(1).and_then(truthiness);
                        let add = match force {
                            Some(force) => force,
                            None => present.is_none(),
                        };
                        if add && present.is_none() {
                            tokens.push(token);
                        } else if !add && let Some(position) = present {
                            tokens.remove(position);
                        }
                        V::Bool(add)
                    }
                };
                self.write_class_tokens(index, tokens);
                result
            }
            _ => V::unknown(format!("unsupported classList method {method}")),
        }
    }

    fn invalidate_assignment_target(&mut self, object: V<'a>, property: &str) {
        match object {
            V::Element(index) => {
                if property == "textContent" {
                    self.state.text.insert(
                        index,
                        TextFact::Unknown(format!("unproven assignment to `{property}`")),
                    );
                } else {
                    self.set_attr(
                        index,
                        &property.to_ascii_lowercase(),
                        AttrRuntime::Unknown(format!("unproven assignment to `{property}`")),
                    );
                }
            }
            V::Host(Host::Dataset(index)) => {
                let name = dataset_name(property);
                self.set_attr(
                    index,
                    &name,
                    AttrRuntime::Unknown(format!("unproven assignment to `dataset.{property}`")),
                );
            }
            V::Object(_) | V::Array(_) => {}
            _ => self.global_unknown_effect(format!(
                "unsupported assignment target property `{property}`"
            )),
        }
    }

    fn assign_reflected_attr(&mut self, index: usize, name: &str, value: V<'a>) {
        let runtime = match js_string_value(&value) {
            Some(text) if !value.is_unknown() => AttrRuntime::Present(text),
            _ => AttrRuntime::Unknown(format!("unproven value assigned to `{name}`")),
        };
        self.set_attr(index, name, runtime);
    }

    fn set_element_property(&mut self, index: usize, property: &str, value: V<'a>) -> bool {
        match property {
            "textContent" => {
                self.set_text(
                    index,
                    value,
                    "unproven value assigned to textContent".into(),
                );
                true
            }
            "className" => {
                self.assign_reflected_attr(index, "class", value);
                true
            }
            "tabIndex" => {
                self.assign_reflected_attr(index, "tabindex", value);
                true
            }
            "lang" | "href" | "alt" | "src" | "id" | "title" | "type" | "value" => {
                self.assign_reflected_attr(index, property, value);
                true
            }
            "innerHTML" | "outerHTML" => {
                self.state.text.insert(
                    index,
                    TextFact::Unknown(format!("unparsed HTML assigned to {property}")),
                );
                true
            }
            _ => false,
        }
    }

    fn eval_member(&mut self, node: Ast<'a>, env: &EnvRef<'a>, src: &'a str) -> V<'a> {
        let Some(object_node) = field(node, "object") else {
            return self.unknown(node, src);
        };
        let Some(property_node) = field(node, "property") else {
            return self.unknown(node, src);
        };
        let object = self.eval(object_node, env, src);
        if matches!(object, V::Null | V::Undefined) && field(node, "optional_chain").is_some() {
            return V::Undefined;
        }
        self.get_property(&object, node_text(src, property_node), src, node)
    }

    fn eval_subscript(&mut self, node: Ast<'a>, env: &EnvRef<'a>, src: &'a str) -> V<'a> {
        let Some(object_node) = field(node, "object") else {
            return self.unknown(node, src);
        };
        let Some(index_node) = field(node, "index") else {
            return self.unknown(node, src);
        };
        let object = self.eval(object_node, env, src);
        let key_value = self.eval(index_node, env, src);
        match object {
            V::Object(fields) => {
                let Some(key) = self.object_key(key_value) else {
                    return V::unknown("unproven object key");
                };
                fields.borrow().get(&key).cloned().unwrap_or(V::Undefined)
            }
            V::Array(items) => match key_value {
                V::Number(index) if index >= 0.0 => items
                    .borrow()
                    .get(index as usize)
                    .cloned()
                    .unwrap_or(V::Undefined),
                _ => V::unknown("unproven array index"),
            },
            V::String(text) => match key_value {
                V::Number(index) if index >= 0.0 => text
                    .chars()
                    .nth(index as usize)
                    .map(|c| V::String(c.to_string()))
                    .unwrap_or(V::Undefined),
                _ => V::unknown("unproven string index"),
            },
            V::ElementList(items) => match key_value {
                V::Number(index) if index >= 0.0 => items
                    .get(index as usize)
                    .copied()
                    .map(V::Element)
                    .unwrap_or(V::Undefined),
                _ => V::unknown("unproven element-list index"),
            },
            V::Unknown(reason) => V::unknown(reason),
            _ => V::unknown("unsupported indexed access"),
        }
    }

    fn eval_object(&mut self, node: Ast<'a>, env: &EnvRef<'a>, src: &'a str) -> V<'a> {
        let mut fields = BTreeMap::new();
        for child in named_children(node) {
            match child.kind() {
                "pair" => {
                    let Some(key_node) = field(child, "key") else {
                        return self.unknown(node, src);
                    };
                    let key = match key_node.kind() {
                        "string" => js_string(node_text(src, key_node)),
                        "number" | "property_identifier" | "identifier" => {
                            node_text(src, key_node).to_owned()
                        }
                        _ => return self.unknown(node, src),
                    };
                    let Some(value_node) = field(child, "value") else {
                        return self.unknown(node, src);
                    };
                    let value = self.eval(value_node, env, src);
                    fields.insert(key, value);
                }
                "shorthand_property_identifier" => {
                    let name = node_text(src, child).to_owned();
                    let value = self.eval(child, env, src);
                    fields.insert(name, value);
                }
                "method_definition" | "spread_element" => return self.unknown(node, src),
                _ => {}
            }
        }
        V::Object(Rc::new(RefCell::new(fields)))
    }

    fn eval_array(&mut self, node: Ast<'a>, env: &EnvRef<'a>, src: &'a str) -> V<'a> {
        let mut items = Vec::new();
        for child in named_children(node) {
            if child.kind() == "spread_element" {
                let Some(value_node) = first_named(child) else {
                    return self.unknown(node, src);
                };
                match self.eval(value_node, env, src) {
                    V::Array(values) => items.extend(values.borrow().iter().cloned()),
                    V::ElementList(values) => items.extend(values.into_iter().map(V::Element)),
                    _ => return self.unknown(node, src),
                }
            } else {
                items.push(self.eval(child, env, src));
            }
        }
        V::Array(Rc::new(RefCell::new(items)))
    }

    fn function_value(&mut self, node: Ast<'a>, env: &EnvRef<'a>, src: &'a str) -> V<'a> {
        let mut parameters = Vec::new();
        if let Some(parameter) = field(node, "parameter")
            && parameter.kind() == "identifier"
        {
            parameters.push(node_text(src, parameter).to_owned());
        }
        if let Some(list) = field(node, "parameters") {
            for child in named_children(list) {
                if child.kind() == "identifier" {
                    parameters.push(node_text(src, child).to_owned());
                } else if child.kind() == "assignment_pattern"
                    && let Some(left) = field(child, "left")
                    && left.kind() == "identifier"
                {
                    parameters.push(node_text(src, left).to_owned());
                } else {
                    parameters.push(format!("$unsupported{}", parameters.len()));
                }
            }
        }
        let Some(body) = field(node, "body") else {
            return self.unknown(node, src);
        };
        let expression_body = body.kind() != "statement_block";
        let is_async = children(node).iter().any(|child| child.kind() == "async");
        V::Function(Rc::new(Function {
            parameters,
            body,
            expression_body,
            env: env.clone(),
            is_async,
            source: src,
        }))
    }

    fn eval_binary(&mut self, node: Ast<'a>, env: &EnvRef<'a>, src: &'a str) -> V<'a> {
        let Some(left_node) = field(node, "left") else {
            return self.unknown(node, src);
        };
        let Some(right_node) = field(node, "right") else {
            return self.unknown(node, src);
        };
        let operator = field(node, "operator")
            .map(|op| node_text(src, op).to_owned())
            .or_else(|| node.child(1).map(|op| node_text(src, op).to_owned()))
            .unwrap_or_default();
        if operator == "&&" || operator == "||" {
            let left = self.eval(left_node, env, src);
            let Some(truth) = truthiness(&left) else {
                return V::unknown(format!("unproven condition in {operator}"));
            };
            return if (operator == "&&" && !truth) || (operator == "||" && truth) {
                left
            } else {
                self.eval(right_node, env, src)
            };
        }
        if operator == "??" {
            let left = self.eval(left_node, env, src);
            if left.is_unknown() {
                return left;
            }
            return if matches!(left, V::Null | V::Undefined) {
                self.eval(right_node, env, src)
            } else {
                left
            };
        }
        let left = self.eval(left_node, env, src);
        let right = self.eval(right_node, env, src);
        if left.is_unknown() || right.is_unknown() {
            return V::unknown(format!("unproven operand in {operator}"));
        }
        match operator.as_str() {
            "+" => {
                if matches!(left, V::String(_)) || matches!(right, V::String(_)) {
                    match (js_string_value(&left), js_string_value(&right)) {
                        (Some(a), Some(b)) => V::String(format!("{a}{b}")),
                        _ => V::unknown("unproven string concatenation"),
                    }
                } else if let (V::Number(a), V::Number(b)) = (&left, &right) {
                    V::Number(a + b)
                } else {
                    V::unknown("unsupported + operands")
                }
            }
            "-" | "*" | "/" | "%" => {
                let a = numeric(&left);
                let b = numeric(&right);
                match (a, b) {
                    (Some(a), Some(b)) => V::Number(match operator.as_str() {
                        "-" => a - b,
                        "*" => a * b,
                        "/" => a / b,
                        _ => a % b,
                    }),
                    _ => V::unknown("unsupported numeric operands"),
                }
            }
            "===" => strict_equal(&left, &right)
                .map(V::Bool)
                .unwrap_or_else(|| V::unknown("unproven strict equality")),
            "!==" => strict_equal(&left, &right)
                .map(|equal| V::Bool(!equal))
                .unwrap_or_else(|| V::unknown("unproven strict equality")),
            "==" => loose_equal(&left, &right)
                .map(V::Bool)
                .unwrap_or_else(|| V::unknown("unproven equality")),
            "!=" => loose_equal(&left, &right)
                .map(|equal| V::Bool(!equal))
                .unwrap_or_else(|| V::unknown("unproven equality")),
            "<" | "<=" | ">" | ">=" => {
                let ordering = match (&left, &right) {
                    (V::Number(a), V::Number(b)) => a.partial_cmp(b),
                    (V::String(a), V::String(b)) => Some(a.cmp(b)),
                    _ => None,
                };
                match ordering {
                    Some(ordering) => V::Bool(match operator.as_str() {
                        "<" => ordering.is_lt(),
                        "<=" => ordering.is_lt() || ordering.is_eq(),
                        ">" => ordering.is_gt(),
                        _ => ordering.is_gt() || ordering.is_eq(),
                    }),
                    None => V::unknown("unsupported comparison operands"),
                }
            }
            "in" => match (&left, &right) {
                (V::String(key), V::Object(fields)) => V::Bool(fields.borrow().contains_key(key)),
                _ => V::unknown("unsupported `in` operands"),
            },
            "instanceof" => V::unknown("prototype-chain checks are host type evidence"),
            _ => V::unknown(format!("unsupported operator {operator}")),
        }
    }

    fn eval_assignment(&mut self, node: Ast<'a>, env: &EnvRef<'a>, src: &'a str) -> V<'a> {
        let Some(left) = field(node, "left") else {
            return self.unknown(node, src);
        };
        let Some(right) = field(node, "right") else {
            return self.unknown(node, src);
        };
        let operator = node
            .child(1)
            .map(|operator| node_text(src, operator).to_owned())
            .unwrap_or_else(|| "=".into());
        let right_value = self.eval(right, env, src);
        let mut assign = true;
        let value = if operator == "=" {
            right_value
        } else {
            let current = self.eval(left, env, src);
            match operator.as_str() {
                "+=" => {
                    if matches!(current, V::String(_)) || matches!(right_value, V::String(_)) {
                        match (js_string_value(&current), js_string_value(&right_value)) {
                            (Some(left), Some(right)) => V::String(format!("{left}{right}")),
                            _ => V::unknown("unproven compound string assignment"),
                        }
                    } else if let (V::Number(left), V::Number(right)) = (&current, &right_value) {
                        V::Number(left + right)
                    } else {
                        V::unknown("unsupported compound assignment operands")
                    }
                }
                "-=" | "*=" | "/=" | "%=" => match (numeric(&current), numeric(&right_value)) {
                    (Some(left), Some(right)) => V::Number(match operator.as_str() {
                        "-=" => left - right,
                        "*=" => left * right,
                        "/=" => left / right,
                        _ => left % right,
                    }),
                    _ => V::unknown("unsupported compound numeric assignment"),
                },
                "??=" => match current {
                    V::Null | V::Undefined => right_value,
                    V::Unknown(_) => V::unknown("unproven nullish assignment condition"),
                    _ => {
                        assign = false;
                        current
                    }
                },
                "||=" => match truthiness(&current) {
                    Some(false) => right_value,
                    Some(true) => {
                        assign = false;
                        current
                    }
                    None => V::unknown("unproven logical assignment condition"),
                },
                "&&=" => match truthiness(&current) {
                    Some(true) => right_value,
                    Some(false) => {
                        assign = false;
                        current
                    }
                    None => V::unknown("unproven logical assignment condition"),
                },
                _ => V::unknown(format!("unsupported assignment operator {operator}")),
            }
        };
        if !assign {
            return value;
        }
        match left.kind() {
            "identifier" => {
                let name = node_text(src, left);
                if !Env::assign(env, name, value.clone()) {
                    Env::define(env, name, value.clone());
                }
                value
            }
            "member_expression" => {
                let Some(object_node) = field(left, "object") else {
                    return self.unknown(node, src);
                };
                let Some(property_node) = field(left, "property") else {
                    return self.unknown(node, src);
                };
                let object = self.eval(object_node, env, src);
                let property = node_text(src, property_node).to_owned();
                if self.set_property(object.clone(), &property, value.clone()) {
                    value
                } else {
                    self.invalidate_assignment_target(object, &property);
                    self.unknown(node, src)
                }
            }
            "subscript_expression" => {
                let Some(object_node) = field(left, "object") else {
                    return self.unknown(node, src);
                };
                let Some(index_node) = field(left, "index") else {
                    return self.unknown(node, src);
                };
                let object = self.eval(object_node, env, src);
                let key_value = self.eval(index_node, env, src);
                match object {
                    V::Object(fields) => {
                        if let Some(key) = self.object_key(key_value) {
                            fields.borrow_mut().insert(key, value.clone());
                            value
                        } else {
                            self.unknown(node, src)
                        }
                    }
                    V::Array(items) => {
                        if let V::Number(index) = key_value
                            && index >= 0.0
                        {
                            let mut items = items.borrow_mut();
                            let index = index as usize;
                            if index >= items.len() {
                                items.resize(index + 1, V::Undefined);
                            }
                            items[index] = value.clone();
                            value
                        } else {
                            self.unknown(node, src)
                        }
                    }
                    _ => self.unknown(node, src),
                }
            }
            _ => self.unknown(node, src),
        }
    }

    fn arguments(&mut self, node: Option<Ast<'a>>, env: &EnvRef<'a>, src: &'a str) -> Vec<V<'a>> {
        let Some(node) = node else {
            return vec![];
        };
        named_children(node)
            .into_iter()
            .map(|child| self.eval(child, env, src))
            .collect()
    }

    fn construct_url_search_params(&self, arg: Option<&V<'a>>) -> V<'a> {
        let data = match arg {
            None | Some(V::Undefined | V::Null) => SearchParamsData::Known(Vec::new()),
            Some(V::String(text)) => {
                let query = text.strip_prefix('?').unwrap_or(text);
                let pairs = url::form_urlencoded::parse(query.as_bytes())
                    .map(|(k, v)| (k.into_owned(), v.into_owned()))
                    .collect();
                SearchParamsData::Known(pairs)
            }
            Some(V::Object(fields)) => {
                let mut pairs = Vec::new();
                let mut unknown = None;
                for (key, value) in fields.borrow().iter() {
                    match js_string_value(value) {
                        Some(text) => pairs.push((key.clone(), text)),
                        None => {
                            unknown = Some(format!("unproven URLSearchParams value for `{key}`"));
                            break;
                        }
                    }
                }
                match unknown {
                    Some(reason) => SearchParamsData::Unknown(reason),
                    None => SearchParamsData::Known(pairs),
                }
            }
            Some(V::Host(Host::UrlSearchParams(other))) => other.borrow().clone(),
            Some(V::Unknown(reason)) => SearchParamsData::Unknown(reason.clone()),
            Some(_) => SearchParamsData::Unknown("unsupported URLSearchParams input".into()),
        };
        V::Host(Host::UrlSearchParams(Rc::new(RefCell::new(data))))
    }

    fn construct_url(&self, args: &[V<'a>]) -> V<'a> {
        let Some(first) = args.first() else {
            return V::unknown("URL constructor missing its input");
        };
        let second = args.get(1);
        match (first, second) {
            (V::Host(Host::DocumentResolvedUrl(raw)), None) => {
                if let Ok(parsed) = url::Url::parse(raw) {
                    return V::Host(Host::Url(Rc::new(RefCell::new(UrlData::from_absolute(
                        parsed,
                    )))));
                }
                UrlData::from_relative_to_document_base(raw, true)
                    .map(|data| V::Host(Host::Url(Rc::new(RefCell::new(data)))))
                    .unwrap_or_else(|| V::unknown("invalid relative URL input"))
            }
            (input, base) => {
                let Some(raw) = js_string_value(input) else {
                    return V::unknown("unproven URL input");
                };
                if let Ok(parsed) = url::Url::parse(&raw) {
                    return V::Host(Host::Url(Rc::new(RefCell::new(UrlData::from_absolute(
                        parsed,
                    )))));
                }
                match base {
                    None => V::unknown("relative URL requires a base URL"),
                    Some(V::Host(Host::DocumentBaseUri)) => {
                        UrlData::from_relative_to_document_base(&raw, true)
                            .map(|data| V::Host(Host::Url(Rc::new(RefCell::new(data)))))
                            .unwrap_or_else(|| V::unknown("invalid URL relative to document base"))
                    }
                    Some(V::Host(Host::DocumentResolvedUrl(_))) => {
                        UrlData::from_relative_to_document_base(&raw, false)
                            .map(|data| V::Host(Host::Url(Rc::new(RefCell::new(data)))))
                            .unwrap_or_else(|| {
                                V::unknown("invalid URL relative to document-resolved base")
                            })
                    }
                    Some(base_val) => {
                        if let Some(base_str) = js_string_value(base_val)
                            && let Ok(parsed) =
                                url::Url::parse(&base_str).and_then(|base_url| base_url.join(&raw))
                        {
                            V::Host(Host::Url(Rc::new(RefCell::new(UrlData::from_absolute(
                                parsed,
                            )))))
                        } else {
                            V::unknown("unproven URL base")
                        }
                    }
                }
            }
        }
    }

    fn eval_new(&mut self, node: Ast<'a>, env: &EnvRef<'a>, src: &'a str) -> V<'a> {
        let Some(constructor) = field(node, "constructor") else {
            return self.unknown(node, src);
        };
        let name = node_text(src, constructor);
        let args = self.arguments(field(node, "arguments"), env, src);
        match name {
            "URLSearchParams" | "window.URLSearchParams" => {
                self.construct_url_search_params(args.first())
            }
            "URL" | "window.URL" => self.construct_url(&args),
            "Object" => V::Object(Rc::new(RefCell::new(BTreeMap::new()))),
            "Array" => V::Array(Rc::new(RefCell::new(vec![]))),
            _ => V::unknown(format!("unsupported constructor {name}")),
        }
    }

    fn call_function(&mut self, function: V<'a>, args: Vec<V<'a>>) -> V<'a> {
        match function {
            V::Function(function) => {
                if function.is_async || self.call_depth >= 32 || !self.spend() {
                    self.global_unknown_effect("unbounded or asynchronous function call");
                    return V::unknown("unbounded or asynchronous function call");
                }
                self.call_depth += 1;
                let local = Env::new(Some(function.env.clone()));
                for (index, name) in function.parameters.iter().enumerate() {
                    if name.starts_with("$unsupported") {
                        continue;
                    }
                    Env::define(
                        &local,
                        name.clone(),
                        args.get(index).cloned().unwrap_or(V::Undefined),
                    );
                }
                let result = if function.expression_body {
                    self.eval(function.body, &local, function.source)
                } else {
                    match self.exec_statements(
                        named_children(function.body),
                        &local,
                        function.source,
                    ) {
                        Flow::Return(value) => value,
                        _ => V::Undefined,
                    }
                };
                self.call_depth -= 1;
                result
            }
            V::Host(Host::StringConstructor) => args
                .first()
                .and_then(js_string_value)
                .map(V::String)
                .unwrap_or_else(|| V::unknown("unproven String conversion")),
            V::Host(Host::NumberConstructor) => args
                .first()
                .and_then(numeric)
                .map(V::Number)
                .unwrap_or_else(|| V::unknown("unproven Number conversion")),
            V::Host(Host::BooleanConstructor) => args
                .first()
                .and_then(truthiness)
                .map(V::Bool)
                .unwrap_or_else(|| V::unknown("unproven Boolean conversion")),
            V::Host(Host::MatchMedia) => V::Host(Host::MediaQueryList(
                args.first().and_then(js_string_value).unwrap_or_default(),
            )),
            V::Host(Host::EncodeUriComponent) => args
                .first()
                .and_then(js_string_value)
                .map(|text| V::String(encode_uri_component(&text)))
                .unwrap_or_else(|| V::unknown("unproven encodeURIComponent input")),
            V::Host(Host::DecodeUriComponent) => args
                .first()
                .and_then(js_string_value)
                .and_then(|text| decode_uri_component(&text))
                .map(V::String)
                .unwrap_or_else(|| V::unknown("unproven decodeURIComponent input")),
            V::Unknown(reason) => {
                self.global_unknown_effect(format!(
                    "unproven callable may mutate the document: {reason}"
                ));
                V::unknown(reason)
            }
            _ => {
                self.global_unknown_effect("unsupported callable may mutate the document");
                V::unknown("unsupported callable")
            }
        }
    }

    fn element_list_values(&mut self, value: V<'a>) -> Option<Vec<V<'a>>> {
        match value {
            V::Array(items) => Some(items.borrow().iter().cloned().collect()),
            V::ElementList(items) => Some(items.into_iter().map(V::Element).collect()),
            V::String(text) => Some(text.chars().map(|c| V::String(c.to_string())).collect()),
            _ => None,
        }
    }

    fn eval_method_call(
        &mut self,
        member: Ast<'a>,
        node: Ast<'a>,
        env: &EnvRef<'a>,
        src: &'a str,
    ) -> Option<V<'a>> {
        let object_node = field(member, "object")?;
        let property_node = field(member, "property")?;
        let method = node_text(src, property_node);
        let object = self.eval(object_node, env, src);
        let args = self.arguments(field(node, "arguments"), env, src);
        let string_arg =
            |index: usize| -> Option<String> { args.get(index).and_then(js_string_value) };
        let search_filter = || {
            let key = string_arg(0)?;
            let value = match args.get(1) {
                None | Some(V::Undefined) => None,
                Some(value) => Some(js_string_value(value)?),
            };
            Some(move |(name, item): &(String, String)| {
                name == &key && value.as_ref().is_none_or(|expected| item == expected)
            })
        };
        let value = match (&object, method) {
            (V::Host(Host::Document), "querySelector") => self.query_one(&string_arg(0)?, None),
            (V::Host(Host::Document), "querySelectorAll") => self.query_all(&string_arg(0)?, None),
            (V::Host(Host::Document), "getElementById") => self.get_element_by_id(&string_arg(0)?),
            (V::Host(Host::Document), "addEventListener") => {
                if let (Some(event), Some(callback)) = (string_arg(0), args.get(1).cloned()) {
                    if event == "DOMContentLoaded" {
                        self.dom_content_loaded.push(callback);
                    } else if event == "load" {
                        self.load.push(callback);
                    }
                }
                V::Undefined
            }
            (V::Host(Host::Window), "addEventListener") => {
                if let (Some(event), Some(callback)) = (string_arg(0), args.get(1).cloned()) {
                    if event == "DOMContentLoaded" {
                        self.dom_content_loaded.push(callback);
                    } else if event == "load" {
                        self.load.push(callback);
                    }
                }
                V::Undefined
            }
            (V::Host(Host::Window), "matchMedia") => V::Host(Host::MediaQueryList(
                args.first().and_then(js_string_value).unwrap_or_default(),
            )),
            (V::Host(Host::Window), "encodeURIComponent") => args
                .first()
                .and_then(js_string_value)
                .map(|text| V::String(encode_uri_component(&text)))
                .unwrap_or_else(|| V::unknown("unproven encodeURIComponent input")),
            (V::Host(Host::Window), "decodeURIComponent") => args
                .first()
                .and_then(js_string_value)
                .and_then(|text| decode_uri_component(&text))
                .map(V::String)
                .unwrap_or_else(|| V::unknown("unproven decodeURIComponent input")),
            (
                V::Host(Host::MediaQueryList(_)),
                "addEventListener" | "removeEventListener" | "addListener" | "removeListener",
            ) => V::Undefined,
            (V::Host(Host::ClassList(index)), method) => {
                self.class_list_method(*index, method, &args)
            }
            (V::Host(Host::LocalStorage), "getItem") => V::Null,
            (V::Host(Host::LocalStorage), "setItem" | "removeItem" | "clear") => V::Undefined,
            (V::Host(Host::Url(url)), "toString") => url.borrow().href(),
            (V::Host(Host::UrlSearchParams(params)), "get") => match string_arg(0) {
                Some(key) => match &*params.borrow() {
                    SearchParamsData::Known(pairs) => pairs
                        .iter()
                        .find(|(name, _)| *name == key)
                        .map(|(_, value)| V::String(value.clone()))
                        .unwrap_or(V::Null),
                    SearchParamsData::Unknown(reason) => V::unknown(reason.clone()),
                },
                None => V::unknown("unproven URLSearchParams.get key"),
            },
            (V::Host(Host::UrlSearchParams(params)), "has") => match search_filter() {
                Some(matches_pair) => match &*params.borrow() {
                    SearchParamsData::Known(pairs) => V::Bool(pairs.iter().any(matches_pair)),
                    SearchParamsData::Unknown(reason) => V::unknown(reason.clone()),
                },
                None => V::unknown("unproven URLSearchParams.has input"),
            },
            (V::Host(Host::UrlSearchParams(params)), "set") => {
                match (string_arg(0), string_arg(1)) {
                    (Some(key), Some(val)) => {
                        if let SearchParamsData::Known(pairs) = &mut *params.borrow_mut() {
                            let mut replaced = false;
                            pairs.retain_mut(|(name, existing)| {
                                if *name == key {
                                    if !replaced {
                                        *existing = val.clone();
                                        replaced = true;
                                        true
                                    } else {
                                        false
                                    }
                                } else {
                                    true
                                }
                            });
                            if !replaced {
                                pairs.push((key, val));
                            }
                        }
                    }
                    _ => {
                        *params.borrow_mut() =
                            SearchParamsData::Unknown("unproven URLSearchParams.set input".into());
                    }
                }
                V::Undefined
            }
            (V::Host(Host::UrlSearchParams(params)), "append") => {
                match (string_arg(0), string_arg(1)) {
                    (Some(key), Some(val)) => {
                        if let SearchParamsData::Known(pairs) = &mut *params.borrow_mut() {
                            pairs.push((key, val));
                        }
                    }
                    _ => {
                        *params.borrow_mut() = SearchParamsData::Unknown(
                            "unproven URLSearchParams.append input".into(),
                        );
                    }
                }
                V::Undefined
            }
            (V::Host(Host::UrlSearchParams(params)), "delete") => {
                match search_filter() {
                    Some(matches_pair) => {
                        if let SearchParamsData::Known(pairs) = &mut *params.borrow_mut() {
                            pairs.retain(|pair| !matches_pair(pair));
                        }
                    }
                    None => {
                        *params.borrow_mut() = SearchParamsData::Unknown(
                            "unproven URLSearchParams.delete input".into(),
                        );
                    }
                }
                V::Undefined
            }
            (V::Host(Host::UrlSearchParams(params)), "toString") => match &*params.borrow() {
                SearchParamsData::Known(pairs) => {
                    let mut serializer = url::form_urlencoded::Serializer::new(String::new());
                    serializer.extend_pairs(pairs.iter());
                    V::String(serializer.finish())
                }
                SearchParamsData::Unknown(reason) => V::unknown(reason.clone()),
            },
            (V::Host(Host::ArrayConstructor), "from") => match args.first().cloned() {
                Some(value) => self
                    .element_list_values(value)
                    .map(|items| V::Array(Rc::new(RefCell::new(items))))
                    .unwrap_or_else(|| V::unknown("unsupported Array.from input")),
                None => V::Array(Rc::new(RefCell::new(vec![]))),
            },
            (V::Host(Host::ArrayConstructor), "isArray") => {
                V::Bool(matches!(args.first(), Some(V::Array(_))))
            }
            (V::Host(Host::ObjectConstructor), "keys") => match args.first() {
                Some(V::Object(fields)) => V::Array(Rc::new(RefCell::new(
                    fields.borrow().keys().cloned().map(V::String).collect(),
                ))),
                _ => V::unknown("unsupported Object.keys input"),
            },
            (V::Element(index), "getAttribute") => self
                .attr(*index, &string_arg(0)?.to_ascii_lowercase())
                .and_then(|value| match value {
                    AttrRuntime::Present(text) => Some(V::String(text.clone())),
                    AttrRuntime::Unknown(reason) => Some(V::unknown(reason.clone())),
                    AttrRuntime::Absent => None,
                })
                .unwrap_or(V::Null),
            (V::Element(index), "setAttribute") => {
                let name = string_arg(0)?.to_ascii_lowercase();
                let value = args.get(1).cloned().unwrap_or(V::Undefined);
                self.assign_reflected_attr(*index, &name, value);
                V::Undefined
            }
            (V::Element(index), "removeAttribute") => {
                let name = string_arg(0)?.to_ascii_lowercase();
                self.set_attr(*index, &name, AttrRuntime::Absent);
                V::Undefined
            }
            (V::Element(_), "addEventListener") => V::Undefined,
            (V::Element(index), "querySelector") => self.query_one(&string_arg(0)?, Some(*index)),
            (V::Element(index), "querySelectorAll") => {
                self.query_all(&string_arg(0)?, Some(*index))
            }
            (V::Element(index), "closest") => {
                let selector = string_arg(0)?;
                let mut current = Some(*index);
                let mut answer = V::Null;
                while let Some(index) = current {
                    match self.selector_match(index, &selector) {
                        Tri::Yes => {
                            answer = V::Element(index);
                            break;
                        }
                        Tri::Maybe => {
                            answer = V::unknown("closest selector depends on unproven DOM state");
                            break;
                        }
                        Tri::No => current = self.parents.get(&index).copied(),
                    }
                }
                answer
            }
            (V::Array(items), "entries") => {
                let entries = items
                    .borrow()
                    .iter()
                    .enumerate()
                    .map(|(index, item)| {
                        V::Array(Rc::new(RefCell::new(vec![
                            V::Number(index as f64),
                            item.clone(),
                        ])))
                    })
                    .collect();
                V::Array(Rc::new(RefCell::new(entries)))
            }
            (V::Array(items), "keys") => {
                let keys = (0..items.borrow().len())
                    .map(|index| V::Number(index as f64))
                    .collect();
                V::Array(Rc::new(RefCell::new(keys)))
            }
            (V::Array(items), "values") => V::Array(Rc::new(RefCell::new(items.borrow().clone()))),
            (V::ElementList(items), "entries") => {
                let entries = items
                    .iter()
                    .enumerate()
                    .map(|(index, element)| {
                        V::Array(Rc::new(RefCell::new(vec![
                            V::Number(index as f64),
                            V::Element(*element),
                        ])))
                    })
                    .collect();
                V::Array(Rc::new(RefCell::new(entries)))
            }
            (V::ElementList(items), "keys") => {
                let keys = (0..items.len())
                    .map(|index| V::Number(index as f64))
                    .collect();
                V::Array(Rc::new(RefCell::new(keys)))
            }
            (V::ElementList(items), "values") => V::Array(Rc::new(RefCell::new(
                items.iter().copied().map(V::Element).collect(),
            ))),
            (V::Array(items), "push") => {
                items.borrow_mut().extend(args);
                V::Number(items.borrow().len() as f64)
            }
            (V::Array(items), "join") => {
                let separator = string_arg(0).unwrap_or_else(|| ",".into());
                let mut parts = Vec::new();
                for item in items.borrow().iter() {
                    let Some(text) = js_string_value(item) else {
                        return Some(V::unknown("unproven array join item"));
                    };
                    parts.push(text);
                }
                V::String(parts.join(&separator))
            }
            (V::Array(items), "find" | "forEach" | "map" | "filter" | "some" | "every") => {
                let Some(callback) = args.first().cloned() else {
                    return Some(V::unknown("array callback missing"));
                };
                let snapshot: Vec<_> = items.borrow().iter().cloned().collect();
                let mut mapped = Vec::new();
                let mut filtered = Vec::new();
                for (index, item) in snapshot.iter().enumerate() {
                    let result = self.call_function(
                        callback.clone(),
                        vec![
                            item.clone(),
                            V::Number(index as f64),
                            V::Array(items.clone()),
                        ],
                    );
                    match method {
                        "find" => match truthiness(&result) {
                            Some(true) => return Some(item.clone()),
                            Some(false) => {}
                            None => return Some(V::unknown("unproven array find predicate")),
                        },
                        "forEach" => {}
                        "map" => mapped.push(result),
                        "filter" => match truthiness(&result) {
                            Some(true) => filtered.push(item.clone()),
                            Some(false) => {}
                            None => return Some(V::unknown("unproven array filter predicate")),
                        },
                        "some" => match truthiness(&result) {
                            Some(true) => return Some(V::Bool(true)),
                            Some(false) => {}
                            None => return Some(V::unknown("unproven array some predicate")),
                        },
                        "every" => match truthiness(&result) {
                            Some(false) => return Some(V::Bool(false)),
                            Some(true) => {}
                            None => return Some(V::unknown("unproven array every predicate")),
                        },
                        _ => {}
                    }
                }
                match method {
                    "find" => V::Undefined,
                    "forEach" => V::Undefined,
                    "map" => V::Array(Rc::new(RefCell::new(mapped))),
                    "filter" => V::Array(Rc::new(RefCell::new(filtered))),
                    "some" => V::Bool(false),
                    "every" => V::Bool(true),
                    _ => V::Undefined,
                }
            }
            (V::String(text), "split") => {
                let separator = string_arg(0)?;
                V::Array(Rc::new(RefCell::new(
                    text.split(&separator)
                        .map(|part| V::String(part.into()))
                        .collect(),
                )))
            }
            (V::String(text), "trim") => V::String(text.trim().into()),
            (V::String(text), "toLowerCase") => V::String(text.to_lowercase()),
            (V::String(text), "toUpperCase") => V::String(text.to_uppercase()),
            (V::String(text), "startsWith") => {
                string_arg(0).map(|prefix| V::Bool(text.starts_with(&prefix)))?
            }
            (V::String(text), "endsWith") => {
                string_arg(0).map(|suffix| V::Bool(text.ends_with(&suffix)))?
            }
            (V::String(text), "includes") => {
                string_arg(0).map(|piece| V::Bool(text.contains(&piece)))?
            }
            (V::String(text), "slice") => {
                let start = args.first().and_then(numeric).unwrap_or(0.0) as isize;
                let chars: Vec<char> = text.chars().collect();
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
                V::String(
                    chars[start.min(end)..end.max(start.min(end))]
                        .iter()
                        .collect(),
                )
            }
            _ => return None,
        };
        Some(value)
    }

    fn eval_call(&mut self, node: Ast<'a>, env: &EnvRef<'a>, src: &'a str) -> V<'a> {
        let Some(function_node) = field(node, "function") else {
            return self.unknown(node, src);
        };
        if function_node.kind() == "member_expression"
            && let Some(value) = self.eval_method_call(function_node, node, env, src)
        {
            return value;
        }
        let function = self.eval(function_node, env, src);
        let args = self.arguments(field(node, "arguments"), env, src);
        self.call_function(function, args)
    }

    fn eval_template(&mut self, node: Ast<'a>, env: &EnvRef<'a>, src: &'a str) -> V<'a> {
        let mut out = String::new();
        for child in children(node) {
            match child.kind() {
                "string_fragment" | "escape_sequence" => {
                    out.push_str(&js_string(node_text(src, child)))
                }
                "template_substitution" => {
                    let Some(expr) = first_named(child) else {
                        return self.unknown(node, src);
                    };
                    let value = self.eval(expr, env, src);
                    let Some(text) = js_string_value(&value) else {
                        return V::unknown("unproven template substitution");
                    };
                    out.push_str(&text);
                }
                "`" | "${" | "}" => {}
                _ => {}
            }
        }
        V::String(out)
    }

    fn eval(&mut self, node: Ast<'a>, env: &EnvRef<'a>, src: &'a str) -> V<'a> {
        if !self.spend() {
            return V::unknown("script analysis work budget exceeded");
        }
        let node = if node.kind() == "parenthesized_expression" {
            first_named(node).unwrap_or(node)
        } else {
            node
        };
        match node.kind() {
            "number" => node_text(src, node)
                .replace('_', "")
                .parse::<f64>()
                .map(V::Number)
                .unwrap_or_else(|_| V::unknown("unsupported number literal")),
            "string" => V::String(js_string(node_text(src, node))),
            "true" => V::Bool(true),
            "false" => V::Bool(false),
            "null" => V::Null,
            "undefined" => V::Undefined,
            "identifier" | "shorthand_property_identifier" => Env::get(env, node_text(src, node))
                .unwrap_or_else(|| self.env_value(node_text(src, node))),
            "array" => self.eval_array(node, env, src),
            "object" => self.eval_object(node, env, src),
            "arrow_function" | "function_expression" => self.function_value(node, env, src),
            "member_expression" => self.eval_member(node, env, src),
            "subscript_expression" => self.eval_subscript(node, env, src),
            "binary_expression" => self.eval_binary(node, env, src),
            "assignment_expression" => self.eval_assignment(node, env, src),
            "call_expression" => self.eval_call(node, env, src),
            "new_expression" => self.eval_new(node, env, src),
            "template_string" => self.eval_template(node, env, src),
            "ternary_expression" => {
                let Some(condition_node) = field(node, "condition") else {
                    return self.unknown(node, src);
                };
                let condition = self.eval(condition_node, env, src);
                match truthiness(&condition) {
                    Some(true) => field(node, "consequence")
                        .map(|arm| self.eval(arm, env, src))
                        .unwrap_or(V::Undefined),
                    Some(false) => field(node, "alternative")
                        .map(|arm| self.eval(arm, env, src))
                        .unwrap_or(V::Undefined),
                    None => V::unknown("unproven conditional expression"),
                }
            }
            "unary_expression" => {
                let Some(argument) = field(node, "argument") else {
                    return self.unknown(node, src);
                };
                let operator = field(node, "operator")
                    .map(|op| node_text(src, op).to_owned())
                    .unwrap_or_default();
                let value = self.eval(argument, env, src);
                match operator.as_str() {
                    "!" => truthiness(&value)
                        .map(|truth| V::Bool(!truth))
                        .unwrap_or_else(|| V::unknown("unproven ! operand")),
                    "-" => numeric(&value)
                        .map(|number| V::Number(-number))
                        .unwrap_or_else(|| V::unknown("unproven unary - operand")),
                    "+" => numeric(&value)
                        .map(V::Number)
                        .unwrap_or_else(|| V::unknown("unproven unary + operand")),
                    "typeof" => V::String(value.type_name().into()),
                    "void" => V::Undefined,
                    _ => V::unknown(format!("unsupported unary operator {operator}")),
                }
            }
            "sequence_expression" => {
                let mut result = V::Undefined;
                for child in named_children(node) {
                    result = self.eval(child, env, src);
                }
                result
            }
            "update_expression" => {
                let Some(argument) = field(node, "argument") else {
                    return self.unknown(node, src);
                };
                if argument.kind() != "identifier" {
                    return self.unknown(node, src);
                }
                let name = node_text(src, argument);
                let old = self.env_value(name);
                let Some(number) = numeric(&old) else {
                    return V::unknown("unproven update operand");
                };
                let operator = field(node, "operator")
                    .map(|op| node_text(src, op).to_owned())
                    .unwrap_or_default();
                let delta = if operator == "++" { 1.0 } else { -1.0 };
                let new = V::Number(number + delta);
                if !Env::assign(env, name, new.clone()) {
                    Env::define(env, name, new.clone());
                }
                new
            }
            "regex" | "regex_pattern" => V::unknown("regular expressions are opaque"),
            "await_expression" => {
                V::unknown("async continuations are outside the first-visit model")
            }
            _ => self.unknown(node, src),
        }
    }

    fn bind_pattern(
        &mut self,
        pattern: Ast<'a>,
        value: V<'a>,
        env: &EnvRef<'a>,
        src: &'a str,
        assign_existing: bool,
    ) -> bool {
        let bind_name = |name: &str, bound: V<'a>| {
            if !assign_existing || !Env::assign(env, name, bound.clone()) {
                Env::define(env, name, bound);
            }
        };
        match pattern.kind() {
            "identifier" => {
                bind_name(node_text(src, pattern), value);
                true
            }
            "array_pattern" => {
                let items = match &value {
                    V::Unknown(reason) => Err(reason.clone()),
                    _ => match self.element_list_values(value) {
                        Some(items) => Ok(items),
                        None => return false,
                    },
                };
                let mut slot = 0usize;
                for child in children(pattern) {
                    match child.kind() {
                        "[" | "]" | "comment" => {}
                        "," => slot += 1,
                        "identifier" => {
                            let bound = match &items {
                                Ok(values) => values.get(slot).cloned().unwrap_or(V::Undefined),
                                Err(reason) => V::unknown(reason.clone()),
                            };
                            bind_name(node_text(src, child), bound);
                        }
                        _ => return false,
                    }
                }
                true
            }
            _ => false,
        }
    }

    fn declare(&mut self, node: Ast<'a>, env: &EnvRef<'a>, src: &'a str) {
        for declarator in named_children(node) {
            if declarator.kind() != "variable_declarator" {
                continue;
            }
            let Some(name_node) = field(declarator, "name") else {
                continue;
            };
            let value = field(declarator, "value")
                .map(|value| self.eval(value, env, src))
                .unwrap_or(V::Undefined);
            if !self.bind_pattern(name_node, value, env, src, false) {
                self.global_unknown_effect(
                    "destructuring declaration is outside bounded first-visit analysis",
                );
            }
        }
    }

    fn hoist_functions(&mut self, statements: &[Ast<'a>], env: &EnvRef<'a>, src: &'a str) {
        for statement in statements {
            if statement.kind() != "function_declaration" {
                continue;
            }
            let Some(name) = field(*statement, "name") else {
                continue;
            };
            let value = self.function_value(*statement, env, src);
            Env::define(env, node_text(src, name), value);
        }
    }

    fn exec_if(&mut self, node: Ast<'a>, env: &EnvRef<'a>, src: &'a str) -> Flow<'a> {
        let Some(condition_node) = field(node, "condition") else {
            self.global_unknown_effect("malformed if statement");
            return Flow::Normal;
        };
        let condition_node = first_named(condition_node).unwrap_or(condition_node);
        let condition = self.eval(condition_node, env, src);
        match truthiness(&condition) {
            Some(true) => {
                if let Some(consequence) = field(node, "consequence") {
                    return self.exec_statement(consequence, env, src);
                }
            }
            Some(false) => {
                if let Some(alternative) = field(node, "alternative")
                    && let Some(statement) = first_named(alternative)
                {
                    return self.exec_statement(statement, env, src);
                }
            }
            None => {
                self.global_unknown_effect(format!(
                    "unproven script branch condition `{}`",
                    node_text(src, condition_node)
                ));
                return Flow::Normal;
            }
        }
        Flow::Normal
    }

    fn iteration_values(&mut self, value: V<'a>) -> Option<Vec<V<'a>>> {
        self.element_list_values(value)
    }

    fn exec_for_in(&mut self, node: Ast<'a>, env: &EnvRef<'a>, src: &'a str) -> Flow<'a> {
        let operator = field(node, "operator")
            .map(|op| node_text(src, op).to_owned())
            .unwrap_or_else(|| "in".into());
        if operator != "of" {
            self.global_unknown_effect("for-in enumeration is unbounded object evidence");
            return Flow::Normal;
        }
        let Some(right) = field(node, "right") else {
            self.global_unknown_effect("malformed for-of statement");
            return Flow::Normal;
        };
        let Some(left) = field(node, "left") else {
            self.global_unknown_effect("malformed for-of statement");
            return Flow::Normal;
        };
        if !matches!(left.kind(), "identifier" | "array_pattern") {
            self.global_unknown_effect(
                "destructuring for-of is outside bounded first-visit analysis",
            );
            return Flow::Normal;
        }
        let iterable = self.eval(right, env, src);
        let Some(values) = self.iteration_values(iterable) else {
            self.global_unknown_effect("unproven for-of iterable");
            return Flow::Normal;
        };
        if values.len() > 256 {
            self.global_unknown_effect("for-of iteration exceeds the bounded analysis limit");
            return Flow::Normal;
        }
        let lexical_binding = children(node)
            .iter()
            .any(|child| matches!(child.kind(), "const" | "let"));
        for value in values {
            let iter_env = if lexical_binding {
                Env::new(Some(env.clone()))
            } else {
                env.clone()
            };
            if !self.bind_pattern(left, value, &iter_env, src, !lexical_binding) {
                self.global_unknown_effect(
                    "destructuring for-of is outside bounded first-visit analysis",
                );
                return Flow::Normal;
            }
            if let Some(body) = field(node, "body") {
                match self.exec_statement(body, &iter_env, src) {
                    Flow::Normal => {}
                    Flow::Break => break,
                    Flow::Continue => continue,
                    flow @ Flow::Return(_) => return flow,
                }
            }
        }
        Flow::Normal
    }

    fn exec_statement(&mut self, node: Ast<'a>, env: &EnvRef<'a>, src: &'a str) -> Flow<'a> {
        if !self.spend() {
            return Flow::Normal;
        }
        match node.kind() {
            "expression_statement" => {
                if let Some(expression) = first_named(node) {
                    self.eval(expression, env, src);
                }
                Flow::Normal
            }
            "lexical_declaration" | "variable_declaration" => {
                self.declare(node, env, src);
                Flow::Normal
            }
            "function_declaration" => Flow::Normal,
            "statement_block" => self.exec_statements(named_children(node), env, src),
            "if_statement" => self.exec_if(node, env, src),
            "for_in_statement" => self.exec_for_in(node, env, src),
            "for_statement" => {
                if let Some(init) = field(node, "initializer") {
                    if matches!(init.kind(), "lexical_declaration" | "variable_declaration") {
                        self.declare(init, env, src);
                    } else if init.kind() != "empty_statement" {
                        self.eval(init, env, src);
                    }
                }
                let mut completed = true;
                for _ in 0..256 {
                    let condition = field(node, "condition").and_then(|condition| {
                        let mut cursor = condition.walk();
                        condition
                            .named_children(&mut cursor)
                            .find(|child| child.kind() != "empty_statement")
                    });
                    if let Some(condition) = condition {
                        let value = self.eval(condition, env, src);
                        match truthiness(&value) {
                            Some(true) => {}
                            Some(false) => {
                                completed = true;
                                break;
                            }
                            None => {
                                self.global_unknown_effect("unproven for-loop condition");
                                return Flow::Normal;
                            }
                        }
                    }
                    if let Some(body) = field(node, "body") {
                        match self.exec_statement(body, env, src) {
                            Flow::Normal => {}
                            Flow::Break => {
                                completed = true;
                                break;
                            }
                            Flow::Continue => {}
                            flow @ Flow::Return(_) => return flow,
                        }
                    }
                    if let Some(update) = field(node, "increment") {
                        self.eval(update, env, src);
                    }
                    completed = false;
                }
                if !completed {
                    self.global_unknown_effect(
                        "for-loop iteration exceeds the bounded analysis limit",
                    );
                }
                Flow::Normal
            }
            "while_statement" => {
                let mut completed = true;
                for _ in 0..256 {
                    let Some(condition) = field(node, "condition").and_then(|c| first_named(c))
                    else {
                        return Flow::Normal;
                    };
                    let value = self.eval(condition, env, src);
                    match truthiness(&value) {
                        Some(true) => {}
                        Some(false) => {
                            completed = true;
                            break;
                        }
                        None => {
                            self.global_unknown_effect("unproven while-loop condition");
                            return Flow::Normal;
                        }
                    }
                    if let Some(body) = field(node, "body") {
                        match self.exec_statement(body, env, src) {
                            Flow::Normal => {}
                            Flow::Break => {
                                completed = true;
                                break;
                            }
                            Flow::Continue => continue,
                            flow @ Flow::Return(_) => return flow,
                        }
                    }
                    completed = false;
                }
                if !completed {
                    self.global_unknown_effect(
                        "while-loop iteration exceeds the bounded analysis limit",
                    );
                }
                Flow::Normal
            }
            "return_statement" => first_named(node)
                .map(|value| Flow::Return(self.eval(value, env, src)))
                .unwrap_or(Flow::Return(V::Undefined)),
            "break_statement" => Flow::Break,
            "continue_statement" => Flow::Continue,
            "try_statement" => field(node, "body")
                .map(|body| self.exec_statement(body, env, src))
                .unwrap_or(Flow::Normal),
            "empty_statement" | "comment" => Flow::Normal,
            "throw_statement" => {
                self.global_unknown_effect(
                    "thrown script error leaves first-visit behavior unproven",
                );
                Flow::Normal
            }
            _ => {
                self.global_unknown_effect(format!(
                    "unsupported script statement `{}`",
                    node_text(src, node)
                ));
                Flow::Normal
            }
        }
    }

    fn exec_statements(
        &mut self,
        statements: Vec<Ast<'a>>,
        env: &EnvRef<'a>,
        src: &'a str,
    ) -> Flow<'a> {
        self.hoist_functions(&statements, env, src);
        for statement in statements {
            match self.exec_statement(statement, env, src) {
                Flow::Normal => {}
                flow => return flow,
            }
        }
        Flow::Normal
    }

    fn run_script(&mut self, tree: &'a Tree, src: &'a str, cutoff: usize) {
        self.cutoff = cutoff;
        let root = tree.root_node();
        self.exec_statements(named_children(root), &self.global.clone(), src);
    }

    fn finish_events(&mut self) {
        self.cutoff = usize::MAX;
        let dom_content_loaded = self.dom_content_loaded.clone();
        for callback in dom_content_loaded {
            self.call_function(callback, vec![V::Undefined]);
        }
        let load = self.load.clone();
        for callback in load {
            self.call_function(callback, vec![V::Undefined]);
        }
    }

    fn facts(self) -> ScriptFacts {
        let mut attrs: BTreeMap<usize, BTreeMap<String, AttrFact>> = BTreeMap::new();
        let mut changed_sources = BTreeSet::new();
        let unknown_all = !self.unproven_effects.is_empty();
        let unknown_reason = self
            .unproven_effects
            .first()
            .cloned()
            .unwrap_or_else(|| "unproven script effect".into());
        for (index, runtime) in self.state.attrs {
            if self.dom.nodes[index].tag.is_none() {
                continue;
            }
            let initial = initial_attrs(self.dom, index);
            let mut facts = BTreeMap::new();
            let names: BTreeSet<String> = initial.keys().chain(runtime.keys()).cloned().collect();
            for name in names {
                let before = initial.get(&name).cloned().unwrap_or(AttrRuntime::Absent);
                let after = runtime.get(&name).cloned().unwrap_or(AttrRuntime::Absent);
                if name == "src" && before != after {
                    changed_sources.insert(index);
                }
                if before == after && !unknown_all {
                    continue;
                }
                let fact = if unknown_all {
                    AttrFact::Unknown(unknown_reason.clone())
                } else {
                    match after {
                        AttrRuntime::Present(text) => AttrFact::Value(Value::String(text)),
                        AttrRuntime::Unknown(reason) => AttrFact::Unknown(reason),
                        AttrRuntime::Absent => AttrFact::Removed,
                    }
                };
                facts.insert(name, fact);
            }
            if !facts.is_empty() {
                attrs.insert(index, facts);
            }
        }
        if unknown_all {
            for (index, node) in self.dom.nodes.iter().enumerate() {
                if node.tag.is_none() {
                    continue;
                }
                let entry = attrs.entry(index).or_default();
                for name in node.attrs.keys() {
                    entry
                        .entry(name.clone())
                        .or_insert_with(|| AttrFact::Unknown(unknown_reason.clone()));
                }
            }
        }
        // Attribute proof is deliberately separate from child-list proof. Unsupported scripts can
        // make arbitrary attribute state unproven, but this analyzer does not infer child removal
        // or insertion from that fact alone; recognized `textContent` writes remain the only text
        // replacements recorded here.
        let text = self.state.text;
        ScriptFacts {
            attrs,
            text,
            changed_sources,
            has_unproven_effects: unknown_all,
        }
    }
}

enum Flow<'a> {
    Normal,
    Break,
    Continue,
    Return(V<'a>),
}

fn numeric(value: &V<'_>) -> Option<f64> {
    match value {
        V::Number(value) => Some(*value),
        V::Bool(value) => Some(if *value { 1.0 } else { 0.0 }),
        V::String(value) => value.trim().parse().ok(),
        V::Null => Some(0.0),
        _ => None,
    }
}

fn dataset_name(property: &str) -> String {
    let mut out = String::from("data-");
    for c in property.chars() {
        if c.is_ascii_uppercase() {
            out.push('-');
            out.push(c.to_ascii_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

fn encode_uri_component(text: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut out = String::with_capacity(text.len());
    for byte in text.as_bytes() {
        let unescaped = byte.is_ascii_alphanumeric()
            || matches!(
                byte,
                b'-' | b'_' | b'.' | b'!' | b'~' | b'*' | b'\'' | b'(' | b')'
            );
        if unescaped {
            out.push(*byte as char);
        } else {
            out.push('%');
            out.push(HEX[(byte >> 4) as usize] as char);
            out.push(HEX[(byte & 0x0f) as usize] as char);
        }
    }
    out
}

fn decode_uri_component(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            if i + 2 >= bytes.len() {
                return None;
            }
            let hi = (bytes[i + 1] as char).to_digit(16)?;
            let lo = (bytes[i + 2] as char).to_digit(16)?;
            out.push(((hi << 4) | lo) as u8);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

fn script_type(attrs: &BTreeMap<String, Value>) -> bool {
    let Some(ty) = attrs.get("type").and_then(Value::as_str) else {
        return true;
    };
    let ty = ty.trim().to_ascii_lowercase();
    matches!(
        ty.as_str(),
        "" | "text/javascript"
            | "application/javascript"
            | "module"
            | "text/ecmascript"
            | "application/ecmascript"
    )
}

fn collect_scripts(
    site_root: &Path,
    site_prefix: &str,
    dom: &Dom,
    diagnostics: &mut Vec<m::Diagnostic>,
) -> CollectedScripts {
    let mut out = Vec::new();
    let mut unproven = None;
    for node in &dom.nodes {
        if node.tag.as_deref() != Some("script") || !script_type(&node.attrs) {
            continue;
        }
        let defer = node.attrs.contains_key("defer")
            || node
                .attrs
                .get("type")
                .and_then(Value::as_str)
                .is_some_and(|ty| ty.trim().eq_ignore_ascii_case("module"));
        let async_script = node.attrs.contains_key("async");
        let mut source = None;
        let mut script_path = dom.path.clone();
        if let Some(src) = node.attrs.get("src").and_then(Value::as_str) {
            if let Some(relative) = normalize_relative(&dom.site_path, src) {
                script_path = project_relative(site_prefix, &relative);
                match safe_project_path(site_root, &relative)
                    .and_then(|path| fs::read_to_string(path).ok())
                {
                    Some(text) => source = Some(text),
                    None => {
                        unproven = Some(format!(
                            "local script `{src}` could not be resolved inside the project"
                        ));
                        diagnostics.push(m::Diagnostic {
                            code: "missing-script".into(),
                            message: format!(
                                "local script `{src}` could not be resolved inside the project"
                            ),
                            location: Some(node.location.clone()),
                        });
                    }
                }
            }
        } else if let Some((start, end)) = node.raw_text_range {
            source = Some(dom.src[start..end].to_owned());
        }
        let Some(source) = source else {
            continue;
        };
        if async_script {
            diagnostics.push(m::Diagnostic {
                code: "unbounded-async-script".into(),
                message: "async script execution order is not deterministic; its DOM effects stay unproven".into(),
                location: Some(node.location.clone()),
            });
        }
        out.push(ScriptInput {
            project_path: script_path,
            source,
            defer: defer || async_script,
            async_script,
            cutoff: if defer || async_script {
                usize::MAX
            } else {
                node.location.start as usize
            },
            location: node.location.clone(),
        });
    }
    out.sort_by_key(|script| script.location.start);
    CollectedScripts {
        inputs: out,
        unproven,
    }
}

pub(crate) fn analyze_first_visit_scripts(
    site_root: &Path,
    site_prefix: &str,
    dom: &Dom,
    diagnostics: &mut Vec<m::Diagnostic>,
) -> ScriptFacts {
    let collected = collect_scripts(site_root, site_prefix, dom, diagnostics);
    if collected.inputs.is_empty() && collected.unproven.is_none() {
        return ScriptFacts::default();
    }
    let mut parser = Parser::new();
    if parser
        .set_language(&tree_sitter_javascript::LANGUAGE.into())
        .is_err()
    {
        return ScriptFacts::default();
    }
    let mut parsed = Vec::new();
    let mut unparsed = false;
    for input in collected.inputs {
        match parser.parse(&input.source, None) {
            Some(tree) if !tree.root_node().has_error() => parsed.push((input, tree)),
            _ => {
                unparsed = true;
                diagnostics.push(m::Diagnostic {
                    code: "unparsed-script".into(),
                    message: format!(
                        "{}: script did not parse completely; its DOM effects stay unproven",
                        input.project_path
                    ),
                    location: Some(input.location.clone()),
                });
            }
        }
    }
    if parsed.is_empty() && !unparsed && collected.unproven.is_none() {
        return ScriptFacts::default();
    }
    let mut interpreter = Interpreter::new(dom);
    for (input, tree) in &parsed {
        if !input.defer {
            interpreter.run_script(tree, input.source.as_str(), input.cutoff);
        }
    }
    for (input, tree) in &parsed {
        if input.defer {
            interpreter.run_script(tree, input.source.as_str(), input.cutoff);
        }
    }
    if let Some(reason) = collected.unproven {
        interpreter.global_unknown_effect(reason);
    }
    if unparsed {
        interpreter.global_unknown_effect("a document script did not parse completely");
    }
    if parsed.iter().any(|(input, _)| input.async_script) {
        interpreter.global_unknown_effect("async script execution order is unproven");
    }
    // Event callbacks registered for parsing completion run after deferred scripts; ordinary
    // interaction listeners are never called by this first-visit interpreter.
    interpreter.finish_events();
    interpreter.facts()
}
