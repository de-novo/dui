//! Owns the methods of host objects: the document, the window, elements and search parameters.

use super::{
    interpreter::Interpreter,
    live_dom::AttrRuntime,
    selectors::Tri,
    url_values::{SearchParamsData, decode_uri_component, encode_uri_component},
    value::{Host, V, iterated_values, js_string_value},
};
use std::cell::RefCell;

impl<'a> Interpreter<'a> {
    /// Calls a method of a host object. `None` means the model does not know the method.
    pub(super) fn host_method(
        &mut self,
        host: &Host,
        method: &str,
        args: &[V<'a>],
    ) -> Option<V<'a>> {
        Some(match (host, method) {
            (Host::Document | Host::Window, "addEventListener") => self.listen(args),
            (Host::Document, "querySelector") => self.page.query_one(&text_arg(args, 0)?, None),
            (Host::Document, "querySelectorAll") => self.page.query_all(&text_arg(args, 0)?, None),
            (Host::Document, "getElementById") => self.page.get_element_by_id(&text_arg(args, 0)?),
            (Host::Window, "matchMedia") => match_media(args),
            (Host::Window, "encodeURIComponent") => encoded_uri_component(args),
            (Host::Window, "decodeURIComponent") => decoded_uri_component(args),
            (
                Host::MediaQueryList(_),
                "addEventListener" | "removeEventListener" | "addListener" | "removeListener",
            ) => V::Undefined,
            (Host::ClassList(index), method) => self.page.class_list_method(*index, method, args),
            (Host::LocalStorage, "getItem") => V::Null,
            (Host::LocalStorage, "setItem" | "removeItem" | "clear") => V::Undefined,
            (Host::Url(url), "toString") => url.borrow().href().into(),
            (Host::UrlSearchParams(params), method) => search_params_method(params, method, args)?,
            (Host::ArrayConstructor, "from") => match args.first().cloned() {
                Some(value) => iterated_values(value)
                    .map(V::array)
                    .unwrap_or_else(|| V::unknown("unsupported Array.from input")),
                None => V::array(vec![]),
            },
            (Host::ArrayConstructor, "isArray") => {
                V::Bool(matches!(args.first(), Some(V::Array(_))))
            }
            (Host::ObjectConstructor, "keys") => match args.first() {
                Some(V::Object(fields)) => {
                    V::array(fields.borrow().keys().cloned().map(V::String).collect())
                }
                _ => V::unknown("unsupported Object.keys input"),
            },
            _ => return None,
        })
    }

    /// Keeps the callbacks of the events that end the first visit.
    fn listen(&mut self, args: &[V<'a>]) -> V<'a> {
        if let (Some(event), Some(callback)) = (text_arg(args, 0), args.get(1).cloned()) {
            match event.as_str() {
                "DOMContentLoaded" => self.dom_content_loaded.push(callback),
                "load" => self.load.push(callback),
                _ => {}
            }
        }
        V::Undefined
    }

    pub(super) fn element_method(
        &mut self,
        index: usize,
        method: &str,
        args: &[V<'a>],
    ) -> Option<V<'a>> {
        if method == "addEventListener" {
            return Some(V::Undefined);
        }
        let first = || text_arg(args, 0);
        Some(match method {
            "getAttribute" => self.page.attr_value(index, &first()?, V::Null),
            "setAttribute" => {
                let value = args.get(1).cloned().unwrap_or(V::Undefined);
                let name = first()?.to_ascii_lowercase();
                self.page.assign_reflected_attr(index, &name, value);
                V::Undefined
            }
            "removeAttribute" => {
                self.page.set_attr(index, &first()?, AttrRuntime::Absent);
                V::Undefined
            }
            "querySelector" => self.page.query_one(&first()?, Some(index)),
            "querySelectorAll" => self.page.query_all(&first()?, Some(index)),
            "closest" => self.closest(index, &first()?),
            _ => return None,
        })
    }

    fn closest(&self, index: usize, selector: &str) -> V<'a> {
        let mut current = Some(index);
        while let Some(index) = current {
            match self.page.selector_match(index, selector) {
                Tri::Yes => return V::Element(index),
                Tri::Maybe => {
                    return V::unknown("closest selector depends on unproven DOM state");
                }
                Tri::No => current = self.page.parent(index),
            }
        }
        V::Null
    }
}

pub(super) fn text_arg(args: &[V<'_>], index: usize) -> Option<String> {
    args.get(index).and_then(js_string_value)
}

pub(super) fn match_media<'a>(args: &[V<'a>]) -> V<'a> {
    V::Host(Host::MediaQueryList(text_arg(args, 0).unwrap_or_default()))
}

pub(super) fn encoded_uri_component<'a>(args: &[V<'a>]) -> V<'a> {
    text_arg(args, 0)
        .map(|text| V::String(encode_uri_component(&text)))
        .unwrap_or_else(|| V::unknown("unproven encodeURIComponent input"))
}

pub(super) fn decoded_uri_component<'a>(args: &[V<'a>]) -> V<'a> {
    text_arg(args, 0)
        .and_then(|text| decode_uri_component(&text))
        .map(V::String)
        .unwrap_or_else(|| V::unknown("unproven decodeURIComponent input"))
}

/// Arguments are read before the parameters are borrowed: a script can pass an object itself.
fn search_params_method<'a>(
    params: &RefCell<SearchParamsData>,
    method: &str,
    args: &[V<'a>],
) -> Option<V<'a>> {
    let unproven = || format!("unproven URLSearchParams.{method} input");
    let pair = || Some((text_arg(args, 0)?, text_arg(args, 1)?));
    match method {
        "get" => {
            return Some(match text_arg(args, 0) {
                Some(key) => match params.borrow().first(&key) {
                    Ok(value) => value.map_or(V::Null, V::String),
                    Err(reason) => V::Unknown(reason),
                },
                None => V::unknown("unproven URLSearchParams.get key"),
            });
        }
        "has" => {
            return Some(match pair_filter(args) {
                Some(matches_pair) => params
                    .borrow()
                    .any(matches_pair)
                    .map_or_else(V::Unknown, V::Bool),
                None => V::unknown(unproven()),
            });
        }
        "toString" => return Some(params.borrow().serialized().into()),
        "set" => match pair() {
            Some((key, value)) => params.borrow_mut().set(key, value),
            None => *params.borrow_mut() = SearchParamsData::Unknown(unproven()),
        },
        "append" => match pair() {
            Some((key, value)) => params.borrow_mut().append(key, value),
            None => *params.borrow_mut() = SearchParamsData::Unknown(unproven()),
        },
        "delete" => match pair_filter(args) {
            Some(matches_pair) => params.borrow_mut().delete(matches_pair),
            None => *params.borrow_mut() = SearchParamsData::Unknown(unproven()),
        },
        _ => return None,
    }
    Some(V::Undefined)
}

/// Matches pairs by key, and by value when the call passes one.
fn pair_filter(args: &[V<'_>]) -> Option<impl Fn(&(String, String)) -> bool> {
    let key = text_arg(args, 0)?;
    let value = match args.get(1) {
        None | Some(V::Undefined) => None,
        Some(value) => Some(js_string_value(value)?),
    };
    Some(move |(name, item): &(String, String)| {
        *name == key && value.as_ref().is_none_or(|expected| item == expected)
    })
}
