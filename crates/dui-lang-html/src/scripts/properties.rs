//! Owns reading and writing properties of script values.

use super::{
    facts::TextFact,
    interpreter::Interpreter,
    live_dom::{AttrRuntime, dataset_name},
    syntax::node_text,
    url_values::UrlData,
    value::{Host, V, set_item},
};
use tree_sitter::Node as Ast;

impl<'a> Interpreter<'a> {
    pub(super) fn get_property(
        &self,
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
            V::Element(index) => self.page.element_property(*index, property),
            V::ElementList(items) if property == "length" => V::Number(items.len() as f64),
            V::Host(Host::Document) => match property {
                "documentElement" => self.page.first_tag("html"),
                "body" => self.page.first_tag("body"),
                "hidden" => V::Bool(false),
                "baseURI" => V::Host(Host::DocumentBaseUri),
                _ => V::unknown(format!("unsupported document property {property}")),
            },
            V::Host(Host::Window) => window_property(property),
            V::Host(Host::Location) => match property {
                "search" | "hash" => V::String(String::new()),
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
                self.page
                    .attr_value(*index, &dataset_name(property), V::Undefined)
            }
            V::Host(Host::Url(url)) => url_property(&url.borrow(), property),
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
                    set_item(&mut items.borrow_mut(), index, value);
                }
                true
            }
            V::Element(index) => self.page.set_element_property(index, property, value),
            V::Host(Host::Dataset(index)) => {
                let name = dataset_name(property);
                self.page.assign_reflected_attr(index, &name, value);
                true
            }
            V::Host(Host::Window | Host::Document) if property == "onload" => {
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
                    self.page.text.insert(
                        index,
                        TextFact::Unknown(format!("unproven assignment to `{property}`")),
                    );
                } else {
                    self.page.set_attr(
                        index,
                        &property.to_ascii_lowercase(),
                        AttrRuntime::Unknown(format!("unproven assignment to `{property}`")),
                    );
                }
            }
            V::Host(Host::Dataset(index)) => {
                let name = dataset_name(property);
                self.page.set_attr(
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

fn window_property<'a>(property: &str) -> V<'a> {
    V::Host(match property {
        "document" => Host::Document,
        "localStorage" => Host::LocalStorage,
        "navigator" => Host::Navigator,
        "location" => Host::Location,
        "matchMedia" => Host::MatchMedia,
        "encodeURIComponent" => Host::EncodeUriComponent,
        "decodeURIComponent" => Host::DecodeUriComponent,
        _ => return V::unknown(format!("unsupported window property {property}")),
    })
}

fn url_property<'a>(url: &UrlData, property: &str) -> V<'a> {
    if property == "searchParams" {
        return V::Host(Host::UrlSearchParams(url.params.clone()));
    }
    url.text_property(property).map_or_else(
        || V::unknown(format!("unsupported URL property {property}")),
        V::from,
    )
}
