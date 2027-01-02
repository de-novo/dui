//! Elements one inline drawing uses from another drawing of the page.
//!
//! An id names the first element with it in the whole document (DOM §4.2.4), so a `use` may
//! draw a symbol, and a fill a gradient, that stands in another drawing. Each drawing is
//! rasterized on its own; it therefore carries copies of the elements it names elsewhere.

use serde_json::Value;
use std::{
    borrow::Cow,
    cell::OnceCell,
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

/// Copies of the elements that drawings use from others, by the model id of the drawing.
#[derive(Clone, Debug, Default)]
pub struct PageReferences(Arc<BTreeMap<String, Vec<Value>>>);

impl PageReferences {
    pub(crate) fn of(root: Option<&Value>) -> Self {
        let page = root.map(Page::of).unwrap_or_default();
        let mut found = BTreeMap::new();
        for (index, drawing) in page.drawings.iter().enumerate() {
            let used = page.used_elsewhere(index).copies;
            if let Some(id) = drawing["id"].as_str()
                && !used.is_empty()
            {
                found.insert(id.to_owned(), used.into_iter().map(moved).collect());
            }
        }
        Self(Arc::new(found))
    }

    /// The elements of other drawings that `drawing` needs.
    pub(crate) fn used_by(&self, drawing: &Value) -> &[Value] {
        drawing["id"]
            .as_str()
            .and_then(|id| self.0.get(id))
            .map(Vec::as_slice)
            .unwrap_or_default()
    }
}

/// The copy of an element for another drawing. What a `use` draws takes its inherited styles
/// from there; a paint server, clip path, mask, filter or marker keeps those of the place it
/// is defined at.
fn moved(element: &Value) -> Value {
    let mut copy = element.clone();
    if drawn_while_hidden(element) {
        leave_inherited(&mut copy);
    } else {
        for child in copy["children"].as_array_mut().into_iter().flatten() {
            leave_inherited(child);
        }
    }
    copy
}

fn leave_inherited(node: &mut Value) {
    if let Some(style) = node.get_mut("style").and_then(Value::as_array_mut) {
        *style = style
            .iter()
            .filter_map(crate::svg_files::inside_drawing)
            .map(Cow::into_owned)
            .collect();
    }
    let children = node.get_mut("children").and_then(Value::as_array_mut);
    for child in children.into_iter().flatten() {
        leave_inherited(child);
    }
}

/// The first element with an id.
#[derive(Clone, Copy)]
struct Target<'a> {
    element: &'a Value,
    /// The drawing it stands in, or `None` outside all drawings.
    drawing: Option<usize>,
    /// Whether it or an element around it is `display: none`.
    hidden: bool,
}

#[derive(Default)]
struct Page<'a> {
    root: Option<&'a Value>,
    drawings: Vec<&'a Value>,
    /// The first element with each id. Most pages have no drawing that asks for one, and it takes
    /// a look at every style of the page.
    first: OnceCell<BTreeMap<String, Target<'a>>>,
}

/// What a drawing names outside itself.
#[derive(Default)]
struct Elsewhere<'a> {
    copies: Vec<&'a Value>,
    /// Ids whose element is not brought in.
    missing: Vec<String>,
}

impl<'a> Page<'a> {
    fn of(root: &'a Value) -> Self {
        let mut drawings = Vec::new();
        drawings_in(root, &mut drawings);
        Self {
            root: Some(root),
            drawings,
            first: OnceCell::new(),
        }
    }

    fn target(&self, id: &str) -> Option<Target<'a>> {
        let first = self.first.get_or_init(|| {
            let mut index = Index::default();
            if let Some(root) = self.root {
                index.add(root, None, false);
            }
            index.first
        });
        first.get(id).copied()
    }

    /// Follows the references of one drawing, also those inside the elements it brings in.
    fn used_elsewhere(&self, index: usize) -> Elsewhere<'a> {
        let mut found = Elsewhere::default();
        let Some(drawing) = self.drawings.get(index) else {
            return found;
        };
        let mut open = BTreeSet::new();
        references_in(drawing, &mut open);
        if open.is_empty() {
            return found;
        }
        let mut own = BTreeSet::new();
        ids_in(drawing, &mut own);
        let mut seen = BTreeSet::new();
        while let Some(id) = open.pop_first() {
            let Some(target) = self.target(&id) else {
                continue;
            };
            if target.drawing == Some(index) || !seen.insert(id.clone()) {
                continue;
            }
            // The rasterizer would mix up two elements of one id.
            if target.drawing.is_none() || own.contains(&id) {
                found.missing.push(id);
            } else if !target.hidden || drawn_while_hidden(target.element) {
                found.copies.push(target.element);
                references_in(target.element, &mut open);
            }
        }
        found
    }
}

/// Finds the first element with each id.
#[derive(Default)]
struct Index<'a> {
    first: BTreeMap<String, Target<'a>>,
    /// How many drawings there were so far, in the order of [`drawings_in`].
    drawings: usize,
}

impl<'a> Index<'a> {
    fn add(&mut self, node: &'a Value, drawing: Option<usize>, hidden: bool) {
        let drawing = match drawing {
            None if is_drawing(node) => {
                self.drawings += 1;
                Some(self.drawings - 1)
            }
            other => other,
        };
        let hidden = hidden || not_displayed(node);
        if let Some(id) = dom_id(node) {
            self.first.entry(id).or_insert(Target {
                element: node,
                drawing,
                hidden,
            });
        }
        for child in crate::drawn_children(node) {
            self.add(child, drawing, hidden);
        }
    }
}

fn is_drawing(node: &Value) -> bool {
    node["kind"] == "element" && node["tag"] == "svg"
}

/// The drawings of the page. One inside another belongs to that.
fn drawings_in<'a>(node: &'a Value, out: &mut Vec<&'a Value>) {
    if is_drawing(node) {
        out.push(node);
        return;
    }
    for child in crate::drawn_children(node) {
        drawings_in(child, out);
    }
}

/// Reports the references of a drawing that stay without their element.
pub(crate) fn report(root: &Value, report: &mut crate::RenderReport) {
    let page = Page::of(root);
    for index in 0..page.drawings.len() {
        // The same reason for each: a page has many names, and nobody can act on one.
        for _ in page.used_elsewhere(index).missing {
            report.push(crate::unsupported(
                "svg",
                "a reference to an element outside its drawing is not drawn",
            ));
        }
    }
}

fn dom_id(node: &Value) -> Option<String> {
    crate::literal_prop(node, "id")?
        .as_str()
        .filter(|id| !id.is_empty())
        .map(str::to_owned)
}

fn ids_in(node: &Value, out: &mut BTreeSet<String>) {
    out.extend(dom_id(node));
    for child in crate::drawn_children(node) {
        ids_in(child, out);
    }
}

fn not_displayed(node: &Value) -> bool {
    node["style"]
        .as_array()
        .into_iter()
        .flatten()
        .rfind(|declaration| {
            declaration["property"] == "display" && declaration.get("when").is_none()
        })
        .is_some_and(|declaration| declaration["value"]["value"] == "none")
}

/// Chrome draws a `use` of an element in a drawing that is not displayed, while a paint
/// server, clip path, mask, filter or marker there counts as missing.
fn drawn_while_hidden(element: &Value) -> bool {
    !matches!(
        element["tag"].as_str(),
        Some(
            "linearGradient"
                | "radialGradient"
                | "pattern"
                | "clipPath"
                | "mask"
                | "filter"
                | "marker"
        )
    )
}

/// The ids that `node` and its descendants refer to with `href` or `url(#…)`.
fn references_in(node: &Value, out: &mut BTreeSet<String>) {
    references_on(node, out, true);
    for child in crate::drawn_children(node) {
        references_in(child, out);
    }
}

fn references_on(node: &Value, out: &mut BTreeSet<String>, include_href: bool) {
    // A bare fragment is a reference only in `href` and the typed marker properties;
    // elsewhere `#` starts a color.
    let mut text = |value: &str, bare: bool| {
        let value = value.trim();
        if bare && let Some(id) = value.strip_prefix('#') {
            out.insert(id.to_owned());
        }
        let mut rest = value;
        while let Some(start) = rest.find("url(") {
            rest = &rest[start + 4..];
            let inner = rest.split(')').next().unwrap_or_default();
            let inner = inner.trim().trim_matches(['"', '\'']);
            if let Some(id) = inner.strip_prefix('#') {
                out.insert(id.to_owned());
            }
        }
    };
    if let Some(props) = node["props"].as_object() {
        for (name, _) in props {
            match crate::literal_prop(node, name) {
                Some(Value::String(value)) if name != "id" => text(
                    &value,
                    include_href && matches!(name.as_str(), "href" | "xlink:href" | "xlinkHref"),
                ),
                Some(Value::Object(style)) => {
                    for value in style.values().filter_map(Value::as_str) {
                        text(value, false);
                    }
                }
                Some(_) | None => {}
            }
        }
    }
    for declaration in node["style"].as_array().into_iter().flatten() {
        let marker = declaration["property"]
            .as_str()
            .is_some_and(|property| property.starts_with("pathMarker"));
        if marker && let Some(value) = declaration["value"]["value"].as_str() {
            text(value, true);
        }
        if let Some(value) = declaration["from"]["text"].as_str() {
            let value = value.split_once(':').map_or(value, |(_, value)| value);
            text(value, false);
        }
    }
}

mod marker_vertices;
mod visibility;
pub(super) use visibility::visible_references;

#[cfg(test)]
#[path = "page_references/tests.rs"]
mod tests;
