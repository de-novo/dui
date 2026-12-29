//! The document as evidence, in the form of the document worker.
use super::{DOCUMENT, Dom, Object, dom};
use std::fmt::Write;

fn quote(out: &mut String, text: &str) {
    out.push('"');
    for c in text.chars() {
        match c {
            '"' | '\\' => out.extend(['\\', c]),
            c if c < ' ' => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}
fn field(out: &mut String, name: &str, value: &str) {
    quote(out, name);
    out.push(':');
    quote(out, value);
}

impl Dom {
    /// One element, with its position among elements of its name in `path`.
    fn write(&self, out: &mut String, id: u32, path: &str, index: Option<usize>) {
        let position = |out: &mut String| {
            if let Some(index) = index {
                let _ = write!(out, ",\"childIndex\":{index}");
            }
        };
        match &self.objects[id as usize] {
            Object::Text(text) => {
                out.push_str("{\"kind\":\"text\",");
                field(out, "value", &text.data);
                position(out);
            }
            Object::Element(element) => {
                out.push_str("{\"kind\":\"element\",");
                field(out, "tag", &element.name);
                out.push_str(",\"attributes\":{");
                for (at, (name, value)) in element.attributes.iter().enumerate() {
                    out.push_str(if at == 0 { "" } else { "," });
                    field(out, name, value);
                }
                out.push_str("},");
                field(out, "xpath", path);
                match element.created.map(|at| &self.places[at]) {
                    None => out.push_str(",\"provenance\":{\"label\":\"html-shell\"}"),
                    Some(place) => {
                        out.push_str(",\"provenance\":{\"label\":\"generated-module\",\"confidence\":\"medium\",\"generated\":{");
                        field(out, "file", &place.file);
                        let _ = write!(
                            out,
                            ",\"line\":{},\"column\":{}}}}}",
                            place.line, place.column
                        );
                    }
                }
                if !element.reads.is_empty() {
                    let reads = element.reads.join("\",\"");
                    let _ = write!(
                        out,
                        ",\"measurement\":{{\"status\":\"unresolved\",\"reads\":[\"{reads}\"]}}"
                    );
                }
                out.push_str(",\"children\":[");
                for (at, child) in element.children.iter().enumerate() {
                    out.push_str(if at == 0 { "" } else { "," });
                    self.write(
                        out,
                        *child,
                        &self.path(path, &element.children, at),
                        Some(at),
                    );
                }
                out.push(']');
                position(out);
            }
            // No other object is ever a child.
            Object::Window
            | Object::Document(_)
            | Object::Location
            | Object::History
            | Object::Session
            | Object::Performance
            | Object::Navigator
            | Object::Fragment(_)
            | Object::Style(_)
            | Object::Computed(_)
            | Object::Classes(_)
            | Object::Collection(..)
            | Object::Media(_)
            | Object::Css
            | Object::Box
            | Object::Observer
            | Object::Relations
            | Object::Event(_)
            | Object::Channel(_)
            | Object::Port(_) => {}
        }
        out.push('}');
    }
    fn path(&self, parent: &str, siblings: &[u32], at: usize) -> String {
        let name = |id: &u32| self.get(*id).map(|element| element.name.as_str()).ok();
        let own = name(&siblings[at]);
        let place = siblings[..=at].iter().filter(|id| name(id) == own).count();
        format!("{parent}/{}[{place}]", own.unwrap_or_default())
    }
}

/// `modules` has the address of each module that the page loaded, one in each line.
pub fn report(modules: &str) -> String {
    dom(|dom| {
        let mut out = String::from("{\"location\":{");
        let address = dom.address.clone();
        field(&mut out, "href", &address.href());
        for (name, value) in [
            ("pathname", &address.path),
            ("search", &address.search),
            ("hash", &address.hash),
        ] {
            out.push(',');
            field(&mut out, name, value);
        }
        let names = modules.lines().map(|name| {
            let mut out = String::new();
            quote(&mut out, name);
            out
        });
        let names: Vec<_> = names.collect();
        let _ = write!(
            out,
            "}},\"modules\":[{}],\"historyLength\":{},\"crossings\":{{\"in\":{},\"out\":{}}},\"tree\":",
            names.join(","),
            dom.entries,
            dom.calls_in,
            dom.calls_out.get()
        );
        match dom.children(DOCUMENT) {
            [root] => {
                let path = dom.path("", &[*root], 0);
                dom.write(&mut out, *root, &path, None);
            }
            _ => out.push_str("null"),
        }
        out.push('}');
        out
    })
}
