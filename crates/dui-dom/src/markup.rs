//! HTML text to nodes and back. The parser is the one that reads the built documents.
use super::attributes::Attribute;
use super::members::{Kind::*, Member};
use super::value::{Answer, Value};
use super::{DOCUMENT, Dom, dom, missing};
use super::{
    document::interface,
    tree::{self, Element, Kind},
};
use dui_core::html_parser::{self as parser, HtmlDocument, HtmlNamespace, HtmlNodeKind};

const VOID: [&str; 18] = [
    "area", "base", "basefont", "bgsound", "br", "col", "embed", "frame", "hr", "img", "input",
    "keygen", "link", "meta", "param", "source", "track", "wbr",
];
/// Their text is read and written as it is. Scripts run here, so that goes for `noscript` too.
const RAW: [&str; 8] = [
    "style",
    "script",
    "xmp",
    "iframe",
    "noembed",
    "noframes",
    "noscript",
    "plaintext",
];
fn is_raw(name: &str) -> bool {
    RAW.contains(&name)
}

fn uri(namespace: HtmlNamespace) -> &'static str {
    match namespace {
        HtmlNamespace::Html => tree::HTML,
        HtmlNamespace::Svg => tree::SVG,
        HtmlNamespace::MathMl => tree::MATHML,
    }
}

struct Source<'a> {
    text: &'a str,
    html: HtmlDocument,
    owner: u32,
}

impl Dom {
    /// Fills an empty document.
    pub fn parse(&mut self, document: u32, text: &str) -> Answer<()> {
        let source = Source {
            text,
            html: parser::parse(text),
            owner: document,
        };
        if let Some(parts) = source.html.doctype.clone() {
            let doctype = self.make(Kind::Doctype(parts), document);
            self.append_parsed(document, doctype)?;
        }
        self.set_mode(document, source.html.document_mode.as_str());
        self.build(&source, 0, document)?;
        self.version += 1;
        Ok(())
    }
    /// The nodes of markup below an element with the name `context`, in a new fragment.
    pub fn fragment(&mut self, text: &str, context: &str, owner: u32) -> Answer<u32> {
        let fragment = self.make(Kind::Fragment, owner);
        // Nothing in such an element is markup, and the parser gives its text to no node.
        if is_raw(context) {
            if !text.is_empty() {
                let text = text.replace("\r\n", "\n").replace('\r', "\n");
                let text = self.make(Kind::Text(text), owner);
                self.append_parsed(fragment, text)?;
            }
            return Ok(fragment);
        }
        let (html, root) = parser::parse_fragment(text, context);
        let source = Source { text, html, owner };
        self.build(&source, root, fragment)?;
        Ok(fragment)
    }
    fn build(&mut self, source: &Source, at: usize, parent: u32) -> Answer<()> {
        // A `style` or a `script` has its text apart, also as the context of a fragment.
        let raw = source.html.nodes[at].raw_text_range();
        if let Some((from, to)) = raw.filter(|(from, to)| from < to) {
            let text = source.text[from..to]
                .replace("\r\n", "\n")
                .replace('\r', "\n");
            let text = self.make(Kind::Text(text), source.owner);
            self.append_parsed(parent, text)?;
        }
        let mut comments = source
            .html
            .comments
            .iter()
            .filter(|c| c.parent == at)
            .peekable();
        let children = &source.html.nodes[at].children;
        for (position, &child) in children.iter().enumerate() {
            while let Some(comment) = comments.next_if(|c| c.position <= position) {
                let comment = self.make(Kind::Comment(comment.text.clone()), source.owner);
                self.append_parsed(parent, comment)?;
            }
            let node = &source.html.nodes[child];
            let kind = match &node.kind {
                HtmlNodeKind::Document => continue,
                HtmlNodeKind::Text { text } => Kind::Text(text.clone()),
                HtmlNodeKind::Element {
                    namespace,
                    tag,
                    attrs,
                    start_tag_start,
                    start_tag_end,
                    ..
                } => {
                    let mut element = Element::new(uri(*namespace), None, tag);
                    if start_tag_start < start_tag_end {
                        let end = node.raw_text_range().map_or(node.end, |(_, end)| end);
                        element.place = Some([*start_tag_start, *start_tag_end, end]);
                    }
                    for own in attrs {
                        element.attributes.push(Attribute {
                            prefix: own.prefix.map(str::to_owned),
                            namespace: own.namespace.map(|n| n.as_str().to_owned()),
                            ..Attribute::new(
                                own.qualified_name(),
                                own.value.clone().unwrap_or_default(),
                            )
                        });
                    }
                    if element.is("video") || element.is("audio") {
                        let muted = |own: &Attribute| own.name == "muted";
                        element.muted = element.attributes.iter().any(muted).then_some(true);
                    }
                    let named = element.attributes.iter().filter(|own| own.names_element());
                    self.called.extend(named.map(|own| own.value.clone()));
                    Kind::Element(Box::new(element))
                }
            };
            let id = self.make(kind, source.owner);
            self.append_parsed(parent, id)?;
            let content = self.element(id).ok().and_then(|element| element.content);
            self.build(source, child, content.unwrap_or(id))?;
        }
        for comment in comments {
            let comment = self.make(Kind::Comment(comment.text.clone()), source.owner);
            self.append_parsed(parent, comment)?;
        }
        Ok(())
    }

    pub fn markup_of_children(&self, id: u32) -> Answer<String> {
        let mut out = String::new();
        let content = self.element(id).ok().and_then(|e| e.content);
        for child in self.children(content.unwrap_or(id)) {
            self.write(child, &mut out)?;
        }
        Ok(out)
    }
    fn write(&self, id: u32, out: &mut String) -> Answer<()> {
        match &self.node(id)?.kind {
            Kind::Document(_) | Kind::Fragment | Kind::Shadow(_) => {
                out.push_str(&self.markup_of_children(id)?)
            }
            Kind::Doctype([name, ..]) => *out += &format!("<!DOCTYPE {name}>"),
            Kind::Comment(text) => *out += &format!("<!--{text}-->"),
            Kind::Text(text) => {
                let raw = |id| {
                    let parent = self.element(id);
                    parent.is_ok_and(|e| e.is_html() && is_raw(&e.name))
                };
                if self.parent(id).is_some_and(raw) {
                    out.push_str(text);
                } else {
                    let text = text.replace('&', "&amp;").replace('\u{a0}', "&nbsp;");
                    *out += &text.replace('<', "&lt;").replace('>', "&gt;");
                }
            }
            Kind::Element(element) => {
                let name = element.qualified();
                *out += &format!("<{name}");
                for own in &element.attributes {
                    let value = own.value.replace('&', "&amp;").replace('\u{a0}', "&nbsp;");
                    let value = value.replace('"', "&quot;");
                    let value = value.replace('<', "&lt;").replace('>', "&gt;");
                    *out += &format!(" {}=\"{value}\"", own.name);
                }
                out.push('>');
                if !(element.is_html() && VOID.contains(&element.name.as_str())) {
                    out.push_str(&self.markup_of_children(id)?);
                    *out += &format!("</{name}>");
                }
            }
        }
        Ok(())
    }
    /// The name of the element that markup for the children of a node is parsed in.
    fn context(&self, id: u32) -> Answer<String> {
        match self.element(id) {
            Ok(element) if element.is("html") => missing("markup inside <html>"),
            Ok(element) if element.is_html() => Ok(element.name.clone()),
            Ok(element) => missing(&format!("markup inside <{}>", element.name)),
            Err(_) => Ok("body".into()),
        }
    }
}
impl Element {
    pub fn new(namespace: &str, prefix: Option<String>, name: &str) -> Self {
        Self {
            namespace: namespace.to_owned(),
            prefix,
            name: name.to_owned(),
            interface: interface(namespace, name),
            attributes: Vec::new(),
            style: None,
            sheet: None,
            place: None,
            control: super::controls::Control::default(),
            scroll: [0.0; 2],
            muted: None,
            content: None,
            custom: super::custom::State::default(),
            internals: None,
            shadow: None,
        }
    }
    pub fn qualified(&self) -> String {
        match &self.prefix {
            Some(prefix) => format!("{prefix}:{}", self.name),
            None => self.name.clone(),
        }
    }
}

pub fn set_inner(this: u32, a: &[Value]) -> Answer {
    dom(|dom| {
        let owner = dom.node(this)?.owner;
        // Markup of a shadow tree is read as markup of its host.
        let element = dom.host(this).unwrap_or(this);
        let fragment = dom.fragment_inside(element, a[0].text(), owner)?;
        let own = dom.element(this).ok();
        let target = own.and_then(|own| own.content).unwrap_or(this);
        dom.replace_all(target, Some(fragment))?;
        Ok(Value::Undefined)
    })
}
/// HTML standard, "createContextualFragment": the element around the start decides how markup is
/// read. A script in it runs when the page inserts the fragment, as every inserted script here.
fn contextual_fragment(this: u32, a: &[Value]) -> Answer {
    dom(|dom| {
        let node = dom.range_start(this)?;
        let around = match dom.node(node)?.kind {
            Kind::Text(_) | Kind::Comment(_) => dom.parent(node),
            Kind::Element(_)
            | Kind::Document(_)
            | Kind::Doctype(_)
            | Kind::Fragment
            | Kind::Shadow(_) => Some(node),
        };
        let is_around = |id: &u32| dom.element(*id).is_ok_and(|element| !element.is("html"));
        let owner = dom.node(node)?.owner;
        let fragment = match around.filter(is_around) {
            Some(element) => dom.fragment_inside(element, a[0].text(), owner)?,
            None => dom.fragment(a[0].text(), "body", owner)?,
        };
        Ok(Value::Object(fragment))
    })
}
impl Dom {
    /// The nodes of markup that is read inside `element`, in a new fragment.
    fn fragment_inside(&mut self, element: u32, text: &str, owner: u32) -> Answer<u32> {
        if self.element(element)?.is_html() {
            let context = self.context(element)?;
            self.fragment(text, &context, owner)
        } else {
            self.foreign_fragment(element, text, owner)
        }
    }
    /// Markup inside an SVG or MathML element: the parser reads it inside the root of that kind.
    fn foreign_fragment(&mut self, id: u32, text: &str, owner: u32) -> Answer<u32> {
        let root = match self.element(id)?.namespace.as_str() {
            _ if self.is_integration_point(id)? => return self.fragment(text, "body", owner),
            tree::SVG => "svg",
            tree::MATHML => "math",
            _ => return missing("markup inside an element of another namespace"),
        };
        let outer = self.fragment(&format!("<{root}>{text}</{root}>"), "body", owner)?;
        let inner = self.first(outer).unwrap_or(outer);
        if self.next(inner).is_some() {
            return missing("HTML markup inside a foreign element");
        }
        let fragment = self.make(Kind::Fragment, owner);
        let children: Vec<_> = self.children(inner).collect();
        for child in children {
            self.insert(fragment, child, None)?;
        }
        Ok(fragment)
    }
    fn is_integration_point(&self, id: u32) -> Answer<bool> {
        let element = self.element(id)?;
        Ok(element.namespace == tree::SVG
            && ["foreignObject", "desc", "title"].contains(&element.name.as_str()))
    }
}
/// Where `insertAdjacent…` puts a node: the parent and the node after it.
pub fn beside(dom: &Dom, this: u32, place: &str) -> Answer<Option<(u32, Option<u32>)>> {
    Ok(match place.to_ascii_lowercase().as_str() {
        "beforebegin" => dom.parent(this).map(|parent| (parent, Some(this))),
        "afterbegin" => Some((this, dom.first(this))),
        "beforeend" => Some((this, None)),
        "afterend" => dom.parent(this).map(|parent| (parent, dom.next(this))),
        _ => {
            return Err(format!(
                "SyntaxError: '{place}' is no place beside an element."
            ));
        }
    })
}
fn insert_html(this: u32, a: &[Value]) -> Answer {
    dom(|dom| {
        let Some((parent, before)) = beside(dom, this, a[0].text())? else {
            return Err("NoModificationAllowedError: The element has no parent.".into());
        };
        if parent == DOCUMENT {
            return Err("NoModificationAllowedError: The parent is the document.".into());
        }
        let context = dom.context(parent)?;
        let context = if context == "html" { "body" } else { &context };
        let owner = dom.node(this)?.owner;
        let fragment = dom.fragment(a[1].text(), context, owner)?;
        dom.insert(parent, fragment, before)?;
        Ok(Value::Undefined)
    })
}
fn set_outer(this: u32, a: &[Value]) -> Answer {
    dom(|dom| {
        let Some(parent) = dom.parent(this) else {
            return Ok(Value::Undefined);
        };
        if parent == DOCUMENT {
            return Err("NoModificationAllowedError: The parent is the document.".into());
        }
        let context = dom.context(parent)?;
        let owner = dom.node(this)?.owner;
        let fragment = dom.fragment(a[0].text(), &context, owner)?;
        dom.replace_child(parent, fragment, this)?;
        Ok(Value::Undefined)
    })
}

#[rustfmt::skip]
pub const MEMBERS: &[Member] = &[
    Member("Element", "innerHTML", "", Get, |this, _| dom(|dom| Ok(dom.markup_of_children(this)?.into()))),
    Member("Element", "innerHTML", "z", Set, set_inner),
    Member("Element", "outerHTML", "", Get, |this, _| dom(|dom| { let mut out = String::new(); dom.write(this, &mut out)?; Ok(out.into()) })),
    Member("Element", "outerHTML", "z", Set, set_outer),
    Member("Element", "insertAdjacentHTML", "ss", Call, insert_html),
    Member("Range", "createContextualFragment", "s", Call, contextual_fragment),
];
