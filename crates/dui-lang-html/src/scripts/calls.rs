//! Owns calling and constructing functions, host objects and their methods.

use super::{
    interpreter::Interpreter,
    live_dom::AttrRuntime,
    selectors::Tri,
    statements::Flow,
    syntax::{field, named_children, node_text},
    url_values::{SearchParamsData, UrlData, decode_uri_component, encode_uri_component},
    value::{Env, EnvRef, Host, V, js_string_value, numeric, truthiness},
};
use std::{cell::RefCell, collections::BTreeMap, rc::Rc};
use tree_sitter::Node as Ast;

impl<'a> Interpreter<'a> {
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

    pub(super) fn eval_new(&mut self, node: Ast<'a>, env: &EnvRef<'a>, src: &'a str) -> V<'a> {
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

    pub(super) fn call_function(&mut self, function: V<'a>, args: Vec<V<'a>>) -> V<'a> {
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

    pub(super) fn element_list_values(&mut self, value: V<'a>) -> Option<Vec<V<'a>>> {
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

    pub(super) fn eval_call(&mut self, node: Ast<'a>, env: &EnvRef<'a>, src: &'a str) -> V<'a> {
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
}
