//! Owns the question whether a page draws anything.

use super::model_queries::{element_style_value, literal_string};
use dui_core::source_model::{self as sm, SourceModel, StyleProperty as P, StyleValue};
use dui_expand::ExpandOptions;
use dui_layout::{BoxNode, DeterministicTextMeasurer, LayoutInput, layout_model};
use std::collections::{BTreeMap, BTreeSet};

/// The elements that the style sheet of the HTML standard hides (§15.3.1), and what a page has for
/// a browser without scripts.
const NEVER_DRAWN: [&str; 16] = [
    "area", "base", "basefont", "datalist", "head", "link", "meta", "noembed", "noframes",
    "noscript", "param", "rp", "script", "style", "template", "title",
];

/// The component that is the page, and the window it is laid out in.
pub(super) struct Page<'a> {
    pub(super) component: &'a str,
    pub(super) width: f64,
    pub(super) height: f64,
    pub(super) root_font_size: Option<f64>,
}

impl<'a> Page<'a> {
    pub(super) fn of(options: &'a ExpandOptions) -> Self {
        let viewport = options.viewport;
        let height = viewport.and_then(|viewport| viewport.height);
        Self {
            component: &options.component,
            width: viewport.map_or(1440.0, |viewport| viewport.width),
            height: height.unwrap_or(920.0),
            root_font_size: options.root_font_size,
        }
    }
}

/// Whether nothing can be seen in the body of a page: no text, no picture, no control and no painted
/// box. Styles that `model` does not hold yet are not looked at.
pub(super) fn draws_nothing(model: &SourceModel, page: &Page<'_>) -> bool {
    let mut components = model.components.iter();
    let Some(component) = components.find(|one| one.id == page.component) else {
        return false;
    };
    let input = LayoutInput {
        component: page.component.to_owned(),
        width: page.width,
        height: page.height,
        root_font_size: page.root_font_size,
        font_scale: None,
        zoom: None,
        color_scheme: None,
    };
    // The place of a text says nothing here, so that any measure of it does.
    let mut measurer = DeterministicTextMeasurer::default();
    let Ok(tree) = layout_model(model, &input, &mut measurer) else {
        return false;
    };
    let mut seen = Seen::default();
    seen.collect(&tree.root);
    let mut root = component.root.clone();
    root.attach_generated_boxes();
    !seen.shows(&root, &Around::default())
}

/// What the elements around a node decide about it.
#[derive(Clone, Default)]
struct Around<'m> {
    hidden: bool,
    /// The color behind the node, when an element painted one.
    behind: Option<&'m StyleValue>,
}

/// The boxes that take up room, those with a border, and the texts with letters in them.
#[derive(Default)]
struct Seen {
    sized: BTreeSet<String>,
    bordered: BTreeSet<String>,
    texts: BTreeMap<String, bool>,
}

impl Seen {
    fn collect(&mut self, node: &BoxNode) {
        if node.placement_hidden {
            return;
        }
        if node.width > 0.0 && node.height > 0.0 {
            self.sized.insert(node.id.clone());
            let border = &node.border;
            if border.top + border.right + border.bottom + border.left > 0.0 {
                self.bordered.insert(node.id.clone());
            }
        }
        for line in &node.text_lines {
            if let Some(id) = &line.node_id {
                let has_letters = line.width > 0.0 && !line.text.trim().is_empty();
                *self.texts.entry(id.clone()).or_default() |= has_letters;
            }
        }
        for child in &node.children {
            self.collect(child);
        }
    }

    fn shows(&self, node: &sm::Node, around: &Around<'_>) -> bool {
        if let sm::Node::Text(text) = node {
            return !around.hidden && self.texts.get(&text.id) == Some(&true);
        }
        let mut around = around.clone();
        if let sm::Node::Element(element) = node {
            if NEVER_DRAWN.contains(&element.tag.as_str()) {
                return false;
            }
            let value = |property| element_style_value(Some(element), property);
            if matches!(value(P::Opacity), Some(StyleValue::Number { value }) if *value <= 0.0) {
                return false;
            }
            if let Some(StyleValue::Keyword { value }) = value(P::Visibility) {
                around.hidden = value != "visible";
            }
            let paints = paints_over(element, &mut around)
                || has_own_picture(element)
                || self.bordered.contains(&element.id);
            let is_page = matches!(element.tag.as_str(), "html" | "body");
            if paints && !is_page && !around.hidden && self.sized.contains(&element.id) {
                return true;
            }
        }
        node.children()
            .into_iter()
            .any(|child| self.shows(child, &around))
    }
}

/// Whether the element is drawn from something else than its style and its children.
fn has_own_picture(element: &sm::Element) -> bool {
    let is_hidden_field = || {
        let kind = element.props.get("type").and_then(literal_string);
        kind.is_some_and(|kind| kind.eq_ignore_ascii_case("hidden"))
    };
    match element.tag.as_str() {
        "input" => !is_hidden_field(),
        "audio" | "button" | "canvas" | "embed" | "hr" | "iframe" | "img" | "math" | "meter"
        | "object" | "progress" | "select" | "svg" | "textarea" | "video" => true,
        _ => false,
    }
}

/// Whether the box of the element differs from what is behind it, which it becomes for its
/// children. A wrapper in the color of the page is nothing to see.
fn paints_over<'m>(element: &'m sm::Element, around: &mut Around<'m>) -> bool {
    let background = element_style_value(Some(element), P::Background);
    let Some(background) = background.filter(|paint| !is_transparent(paint)) else {
        return false;
    };
    let is_other = Some(background) != around.behind;
    around.behind = Some(background);
    is_other
}

fn is_transparent(color: &StyleValue) -> bool {
    match color {
        StyleValue::Color { value, .. } => value.len() == 9 && value.ends_with("00"),
        StyleValue::Keyword { value } => matches!(value.as_str(), "transparent" | "none"),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::{Page, draws_nothing};
    use dui_core::source_model::SourceModel;
    use serde_json::{Value, json};

    fn element(id: &str, tag: &str, style: Value, children: Value) -> Value {
        let mut style = style;
        for declaration in style.as_array_mut().expect("style") {
            declaration["from"] = json!({"syntax":"inline","text":"style","location":location()});
        }
        json!({"kind":"element","id":id,"tag":tag,"location":location(),
            "style":style,"children":children})
    }

    fn location() -> Value {
        json!({"file":"a.html","line":1,"column":1,"start":0,"end":1})
    }

    fn text(value: &str) -> Value {
        json!({"kind":"text","id":"text@0","location":location(),
            "parts":[{"kind":"literal","value":value}]})
    }

    fn color(value: &str) -> Value {
        json!({"property":"background","value":{"kind":"color","value":value}})
    }

    fn keyword(property: &str, value: &str) -> Value {
        json!({"property":property,"value":{"kind":"keyword","value":value}})
    }

    fn is_empty(children: Value) -> bool {
        let body = element("body@0", "body", json!([color("#ffffff")]), children);
        let model: SourceModel = serde_json::from_value(json!({
            "schemaVersion":1,
            "extractor":{"name":"test","version":"0"},
            "files":[],
            "components":[{"id":"page","name":"page","location":location(),"root":body}]
        }))
        .expect("model");
        let page = Page {
            component: "page",
            width: 390.0,
            height: 844.0,
            root_font_size: None,
        };
        draws_nothing(&model, &page)
    }

    #[test]
    fn a_page_draws_when_something_in_its_body_can_be_seen() {
        let height =
            json!({"property":"height","value":{"kind":"length","value":40.0,"unit":"px"}});
        let width = json!({"property":"width","value":{"kind":"length","value":90.0,"unit":"px"}});
        let div = |style: Value, children: Value| json!([element("div@0", "div", style, children)]);
        assert!(is_empty(json!([])));
        assert!(is_empty(div(json!([]), json!([text("  ")]))));
        assert!(is_empty(div(
            json!([keyword("display", "none")]),
            json!([text("a")])
        )));
        assert!(is_empty(div(
            json!([keyword("visibility", "hidden")]),
            json!([text("a")])
        )));
        // A wrapper in the color of the page, and one that shows no other color yet.
        assert!(is_empty(div(json!([color("#ffffff"), height]), json!([]))));
        assert!(is_empty(div(
            json!([color("#00000000"), height]),
            json!([])
        )));
        assert!(is_empty(div(json!([color("#eeeeee")]), json!([]))));
        for tag in ["noscript", "script", "title"] {
            let hidden = element("hidden@0", tag, json!([]), json!([text("a")]));
            assert!(is_empty(json!([hidden])), "{tag}");
        }

        assert!(!is_empty(div(json!([]), json!([text("a")]))));
        assert!(!is_empty(div(json!([color("#eeeeee"), height]), json!([]))));
        assert!(!is_empty(json!([element(
            "in@0",
            "input",
            json!([keyword("display", "block"), height, width]),
            json!([])
        )])));
    }
}
