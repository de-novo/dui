//! Owns the question whether a page draws anything.

use super::model_queries::{element_style_value, literal_string};
use dui_core::source_model::{self as sm, SourceModel, StyleProperty as P, StyleValue};
use dui_expand::ExpandOptions;
use dui_layout::{BoxNode, BoxTree, DeterministicTextMeasurer, LayoutInput, layout_model};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// The elements that the style sheet of the HTML standard hides (§15.3.1), and what a page has for
/// a browser without scripts.
const NEVER_DRAWN: [&str; 16] = [
    "area", "base", "basefont", "datalist", "head", "link", "meta", "noembed", "noframes",
    "noscript", "param", "rp", "script", "style", "template", "title",
];

/// Elements that lay out their text wherever they stand, with the names of attributes that say
/// nothing about their boxes.
const PLAIN_TAGS: [&str; 29] = [
    "a", "article", "aside", "b", "body", "button", "div", "em", "footer", "form", "h1", "h2",
    "h3", "h4", "h5", "h6", "header", "html", "i", "label", "li", "main", "nav", "ol", "p",
    "section", "span", "strong", "ul",
];
const PLAIN_ATTRIBUTES: [&str; 13] = [
    "class", "dir", "for", "href", "id", "lang", "name", "rel", "role", "tabindex", "target",
    "title", "type",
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

#[cfg(test)]
thread_local! {
    /// How many layouts this thread made only to answer the question.
    pub(super) static LAYOUTS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// How much of a page can be seen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Drawn {
    Nothing,
    /// Only boxes with `position: fixed` that leave the middle of the window free, such as a button
    /// in a corner. An application can put them beside a page that is still empty.
    EdgePieces,
    Page,
}

/// Whether nothing can be seen in the body of a page: no text, no picture, no control and no painted
/// box. Styles that `model` does not hold yet are not looked at.
pub(super) fn draws_nothing(model: &SourceModel, page: &Page<'_>) -> bool {
    drawn(model, page) == Drawn::Nothing
}

/// What can be seen of a page that has no layout yet.
pub(super) fn drawn(model: &SourceModel, page: &Page<'_>) -> Drawn {
    #[cfg(test)]
    LAYOUTS.set(LAYOUTS.get() + 1);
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
    layout_model(model, &input, &mut measurer)
        .map_or(Drawn::Page, |tree| layout_drawn(model, page, &tree))
}

/// The same for a page that has its layout already.
pub(super) fn layout_drawn(model: &SourceModel, page: &Page<'_>, tree: &BoxTree) -> Drawn {
    let mut components = model.components.iter();
    let Some(component) = components.find(|one| one.id == page.component) else {
        return Drawn::Page;
    };
    let mut seen = Seen {
        middle: (page.width / 2.0, page.height / 2.0),
        ..Seen::default()
    };
    seen.collect(&tree.root);
    let mut root = component.root.clone();
    root.attach_generated_boxes();
    if !seen.shows(&root, &Around::default()) {
        return Drawn::Nothing;
    }
    seen.leaves_out_edge_pieces = true;
    if seen.shows(&root, &Around::default()) {
        Drawn::Page
    } else {
        Drawn::EdgePieces
    }
}

/// The boxes of a page that has its layout, for questions about a part of it.
pub(super) struct Boxes(Seen);

impl Boxes {
    pub(super) fn of(tree: &BoxTree) -> Self {
        let mut seen = Seen::default();
        seen.collect(&tree.root);
        Self(seen)
    }

    /// Whether the element takes up room and nothing can be seen in it.
    pub(super) fn is_empty_room(&self, element: &sm::Element) -> bool {
        let mut part = sm::Node::Element(element.clone());
        part.attach_generated_boxes();
        self.0.sized.contains(&element.id) && !self.0.shows(&part, &Around::default())
    }
}

/// Whether the DOM tree of an execution has a text with letters that no layout is needed to find:
/// every element around it is a plain one, and nothing on it could hide the text or take its room.
/// `false` says nothing about the page.
pub(super) fn has_plain_text(tree: &Value) -> bool {
    if tree["kind"] == "text" {
        let text = tree["value"].as_str().unwrap_or_default();
        return text.contains(|letter: char| letter.is_ascii_alphanumeric());
    }
    let children = tree["children"].as_array();
    is_plain(tree) && children.is_some_and(|children| children.iter().any(has_plain_text))
}

fn is_plain(element: &Value) -> bool {
    let tag = element["tag"].as_str().unwrap_or_default();
    let mut attributes = element["attributes"].as_object().into_iter().flatten();
    // A field of the report that is not known here may say anything about the element.
    let fields = element.as_object();
    let is_known = |field: &str| {
        matches!(
            field,
            "kind" | "tag" | "attributes" | "xpath" | "provenance" | "childIndex" | "children"
        )
    };
    PLAIN_TAGS.contains(&tag)
        && fields.is_some_and(|fields| fields.keys().all(|field| is_known(field)))
        && attributes.all(|(name, value)| match name.as_str() {
            "style" => value.as_str().is_some_and(styles_no_box),
            name if name.starts_with("data-dui-") => false,
            name => {
                name.starts_with("data-")
                    || name.starts_with("aria-")
                    || PLAIN_ATTRIBUTES.contains(&name)
            }
        })
}

/// Whether an inline style sets nothing but custom properties and the color scheme.
fn styles_no_box(style: &str) -> bool {
    let mut declarations = dui_css::split_declarations(style).into_iter();
    declarations.all(|declaration| {
        let name = declaration.split(':').next().unwrap_or_default().trim();
        name.is_empty() || name.starts_with("--") || name.eq_ignore_ascii_case("color-scheme")
    })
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
    /// The middle of the window, and the boxes that cover it.
    middle: (f64, f64),
    at_middle: BTreeSet<String>,
    leaves_out_edge_pieces: bool,
}

impl Seen {
    fn collect(&mut self, node: &BoxNode) {
        if node.placement_hidden {
            return;
        }
        if node.width > 0.0 && node.height > 0.0 {
            self.sized.insert(node.id.clone());
            let (x, y) = self.middle;
            if (node.x..=node.x + node.width).contains(&x)
                && (node.y..=node.y + node.height).contains(&y)
            {
                self.at_middle.insert(node.id.clone());
            }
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

    /// Whether a box of the node or of anything in it covers the middle of the window. What is
    /// inside a picture has coordinates of its own.
    fn covers_middle(&self, node: &sm::Node) -> bool {
        if let sm::Node::Element(element) = node {
            if self.at_middle.contains(&element.id) {
                return true;
            }
            if has_own_picture(element) {
                return false;
            }
        }
        (node.children().into_iter()).any(|child| self.covers_middle(child))
    }

    fn shows(&self, node: &sm::Node, around: &Around<'_>) -> bool {
        if let sm::Node::Text(text) = node {
            return !around.hidden && self.texts.get(&text.id) == Some(&true);
        }
        let mut around = around.clone();
        if let sm::Node::Element(element) = node {
            let value = |property| element_style_value(Some(element), property);
            // A page can show such an element with a `display` of its own.
            let is_shown = matches!(
                value(P::Display),
                Some(StyleValue::Keyword { value }) if value != "none"
            );
            if NEVER_DRAWN.contains(&element.tag.as_str()) && !is_shown {
                return false;
            }
            let is_fixed = matches!(
                value(P::Position),
                Some(StyleValue::Keyword { value }) if value == "fixed"
            );
            if self.leaves_out_edge_pieces && is_fixed && !self.covers_middle(node) {
                return false;
            }
            if matches!(value(P::Opacity), Some(StyleValue::Number { value }) if *value <= 0.0) {
                return false;
            }
            if let Some(StyleValue::Keyword { value }) = value(P::Visibility) {
                around.hidden = value != "visible";
            }
            // The color of the page is nothing to see. A picture behind it is.
            let is_page = matches!(element.tag.as_str(), "html" | "body");
            let paints = paints_over(element, &mut around) && !is_page
                || has_own_picture(element)
                || has_other_paint(element)
                || self.bordered.contains(&element.id);
            if paints && !around.hidden && self.sized.contains(&element.id) {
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
    let is_drawn_by_model = element.drawing.is_some()
        || element.symbol.is_some()
        || element.particles.is_some()
        || (element.marker.as_ref())
            .is_some_and(|marker| !matches!(marker.content, sm::ListMarkerContent::None));
    if is_drawn_by_model {
        return true;
    }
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

/// Whether the element has a picture or a gradient, a shadow or an outline of its own.
fn has_other_paint(element: &sm::Element) -> bool {
    [
        P::FillLayers,
        P::ForegroundLayers,
        P::BoxShadow,
        P::ShadowColor,
        P::OutlineStyle,
    ]
    .into_iter()
    .filter_map(|property| element_style_value(Some(element), property))
    // A value that the model cannot express is drawn by nobody.
    .filter(|value| !matches!(value, StyleValue::Unresolved { .. }))
    .any(|value| !is_transparent(value))
}

fn is_transparent(color: &StyleValue) -> bool {
    match color {
        StyleValue::Color { value, .. } => value.len() == 9 && value.ends_with("00"),
        StyleValue::Keyword { value } => matches!(value.as_str(), "transparent" | "none"),
        StyleValue::FillLayers { layers } => layers.is_empty(),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::{
        super::{node_conversion::NodeConverter, placed_files::PlacedFiles},
        Drawn, Page, drawn, has_plain_text,
    };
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
        is_empty_page(&body)
    }

    fn is_empty_page(body: &Value) -> bool {
        drawn_page(body) == Drawn::Nothing
    }

    fn drawn_page(body: &Value) -> Drawn {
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
        drawn(&model, &page)
    }

    /// A painted box with `position` at this place of the window of 390 by 844 pixels.
    fn placed(position: &str, [left, top, width, height]: [f64; 4], children: Value) -> Value {
        let length = |property: &str, value: f64| json!({"property":property,"value":{"kind":"length","value":value,"unit":"px"}});
        let style = json!([
            keyword("position", position),
            color("#336699"),
            length("left", left),
            length("top", top),
            length("width", width),
            length("height", height)
        ]);
        element("placed@0", "div", style, children)
    }

    #[test]
    fn fixed_boxes_beside_the_middle_of_the_window_are_no_page() {
        let body = |children: Value| {
            drawn_page(&element(
                "body@0",
                "body",
                json!([color("#ffffff")]),
                children,
            ))
        };
        let corner = [338.0, 792.0, 40.0, 40.0];
        let none = || json!([]);
        assert_eq!(
            body(json!([placed("fixed", corner, none())])),
            Drawn::EdgePieces
        );
        // Tailwind CSS gives such a shadow without any extent to every element of some pages.
        let shadow = json!({"property":"shadowColor","value":{"kind":"unresolved",
            "reason":"unsupported evaluation","text":"0 0 0 calc(0px + 0px) currentcolor"}});
        let height =
            json!({"property":"height","value":{"kind":"length","value":40.0,"unit":"px"}});
        let around = element(
            "div@0",
            "div",
            json!([shadow, height]),
            json!([placed("fixed", corner, none())]),
        );
        assert_eq!(body(json!([around])), Drawn::EdgePieces);
        // A bar along the top, over the whole width.
        let bar = [0.0, 0.0, 390.0, 3.0];
        assert_eq!(
            body(json!([placed("fixed", bar, none())])),
            Drawn::EdgePieces
        );
        // A loading sign in the middle, and one that starts there and is moved back by a transform.
        for sign in [[175.0, 402.0, 40.0, 40.0], [195.0, 422.0, 40.0, 40.0]] {
            assert_eq!(body(json!([placed("fixed", sign, none())])), Drawn::Page);
        }
        let window = [0.0, 0.0, 390.0, 844.0];
        assert_eq!(body(json!([placed("fixed", window, none())])), Drawn::Page);
        // The same corner in the page itself, and a text beside the fixed one.
        assert_eq!(
            body(json!([placed("absolute", corner, none())])),
            Drawn::Page
        );
        let beside = json!([placed("fixed", corner, none()), text("Orders")]);
        assert_eq!(body(beside), Drawn::Page);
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
        let shown = json!([keyword("display", "block")]);
        let source = element("source@0", "style", shown, json!([text("a")]));
        assert!(!is_empty(json!([source])));
        for tag in ["noscript", "script", "title"] {
            let hidden = element("hidden@0", tag, json!([]), json!([text("a")]));
            assert!(is_empty(json!([hidden])), "{tag}");
        }

        assert!(!is_empty(div(json!([]), json!([text("a")]))));
        assert!(!is_empty(div(json!([color("#eeeeee"), height]), json!([]))));
        // A shadow or an outline of a box without a color of its own.
        for (property, value) in [
            ("shadowColor", json!({"kind":"color","value":"#000000"})),
            ("outlineStyle", json!({"kind":"keyword","value":"solid"})),
        ] {
            let paint = json!({"property":property,"value":value});
            assert!(
                !is_empty(div(json!([paint, height]), json!([]))),
                "{property}"
            );
        }
        assert!(!is_empty(json!([element(
            "in@0",
            "input",
            json!([keyword("display", "block"), height, width]),
            json!([])
        )])));
    }

    /// The page that an execution reports, with `inner` in its body.
    fn reported(inner: Value) -> Value {
        json!({"kind":"element","tag":"html","attributes":{"lang":"en"},"children":[
            {"kind":"element","tag":"head","attributes":{},"children":[
                {"kind":"element","tag":"title","attributes":{},"children":[
                    {"kind":"text","value":"Orders"}]}]},
            {"kind":"element","tag":"body","attributes":{},"children":[inner]}]})
    }

    fn reported_div(attributes: Value, value: &str) -> Value {
        reported(json!({"kind":"element","tag":"div","attributes":attributes,
            "children":[{"kind":"text","value":value}]}))
    }

    fn layout_finds_nothing(tree: &Value) -> bool {
        let files = PlacedFiles::new(None, &[]);
        let page = NodeConverter::new(&json!({}), "http://localhost/", files).convert(tree);
        is_empty_page(&page.expect("page"))
    }

    #[test]
    fn a_plain_text_in_the_report_is_one_that_the_layout_finds() {
        for attributes in [
            json!({}),
            json!({"class":"hidden","dir":"rtl","data-state":"open","aria-label":"x"}),
            json!({"style":"--width: 16rem; color-scheme: dark;"}),
        ] {
            let tree = reported_div(attributes, "Desk lamp");
            assert!(has_plain_text(&tree), "{tree}");
            assert!(!layout_finds_nothing(&tree), "{tree}");
        }
    }

    #[test]
    fn a_text_that_no_page_draws_is_none_in_the_report_either() {
        let blank = reported_div(json!({}), " \n ");
        let hidden = ["script", "style", "template", "noscript", "title"].map(|tag| {
            reported(json!({"kind":"element","tag":tag,"attributes":{},
                "children":[{"kind":"text","value":"Desk lamp"}]}))
        });
        for tree in [blank].into_iter().chain(hidden) {
            assert!(!has_plain_text(&tree), "{tree}");
            assert!(layout_finds_nothing(&tree), "{tree}");
        }
    }

    #[test]
    fn a_text_that_something_around_it_may_hide_is_left_to_the_layout() {
        for attributes in [
            json!({"hidden":""}),
            json!({"popover":""}),
            json!({"style":"display: none"}),
            json!({"style":"visibility: hidden"}),
            json!({"style":"opacity: 0"}),
            json!({"style":"--a: 1; width: 0; height: 0; overflow: hidden"}),
            json!({"style":"font-size: 0"}),
        ] {
            let tree = reported_div(attributes, "Desk lamp");
            assert!(!has_plain_text(&tree), "{tree}");
        }
        // Closed ones, with the text deeper inside, and elements that draw it in their own way.
        let text = json!([{"kind":"element","tag":"p","attributes":{},
            "children":[{"kind":"text","value":"Desk lamp"}]}]);
        for tag in ["details", "dialog", "select", "svg", "canvas", "x-card"] {
            let tree =
                reported(json!({"kind":"element","tag":tag,"attributes":{},"children":text}));
            assert!(!has_plain_text(&tree), "{tag}");
        }
        let with_shadow = json!({"kind":"element","tag":"div","attributes":{},"shadowRoot":{},
            "children":text});
        assert!(!has_plain_text(&reported(with_shadow)));
    }
}
