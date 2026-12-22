//! Owns reading and writing properties of script values.

use super::{
    facts::TextFact,
    interpreter::Interpreter,
    live_dom::{AttrRuntime, dataset_name},
    syntax::node_text,
    value::{Host, V, js_string_value},
};
use tree_sitter::Node as Ast;

impl<'a> Interpreter<'a> {
    pub(super) fn object_key(&mut self, key: V<'a>) -> Option<String> {
        match key {
            V::String(text) => Some(text),
            V::Number(number) => js_string_value(&V::Number(number)),
            V::Bool(value) => Some(value.to_string()),
            _ => None,
        }
    }

    pub(super) fn get_property(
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

    pub(super) fn set_property(&mut self, object: V<'a>, property: &str, value: V<'a>) -> bool {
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

    pub(super) fn invalidate_assignment_target(&mut self, object: V<'a>, property: &str) {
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
}
