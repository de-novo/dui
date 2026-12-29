//! Elements, texts and their tree.
use super::{DOCUMENT, Dom, Object, host, missing};
use dui_core::html_parser::{self, HtmlNamespace, HtmlNodeKind};

pub const HTML: &str = "http://www.w3.org/1999/xhtml";
pub const SVG: &str = "http://www.w3.org/2000/svg";

/// Elements that have no end tag.
const VOID: &[&str] = &[
    "area", "base", "basefont", "bgsound", "br", "col", "embed", "frame", "hr", "img", "input",
    "keygen", "link", "meta", "param", "source", "track", "wbr",
];
/// Elements whose text is written as it is.
const RAW: &[&str] = &[
    "style",
    "script",
    "xmp",
    "iframe",
    "noembed",
    "noframes",
    "plaintext",
];
fn escaped(text: &str) -> String {
    text.replace('&', "&amp;").replace('\u{a0}', "&nbsp;")
}

/// Where a script was when it created an element.
#[derive(Clone, PartialEq)]
pub struct Place {
    pub file: String,
    pub line: u32,
    pub column: u32,
}

pub struct Element {
    pub namespace: &'static str,
    pub name: String,
    pub interface: &'static str,
    pub attributes: Vec<(String, String)>,
    pub children: Vec<u32>,
    pub parent: Option<u32>,
    pub style: Option<u32>,
    /// The declarations of the `style` attribute.
    pub styles: Vec<(String, String)>,
    /// What the page or a person did to a control. The attributes keep the defaults.
    pub value: Option<String>,
    pub checked: Option<bool>,
    /// The layout reads that had no answer.
    pub reads: Vec<&'static str>,
    /// Its place in `Dom::places`. None for an element of the shipped document.
    pub created: Option<usize>,
}
pub struct Text {
    pub data: String,
    pub parent: Option<u32>,
}

impl Element {
    pub fn attribute(&self, name: &str) -> Option<&str> {
        let mut own = self.attributes.iter().filter(|(other, _)| other == name);
        own.next().map(|(_, value)| value.as_str())
    }
    pub fn set(&mut self, name: &str, value: String) {
        match self.attributes.iter_mut().find(|(other, _)| other == name) {
            Some((_, old)) => *old = value,
            None => self.attributes.push((name.to_owned(), value)),
        }
    }
}

/// The interface of each element that the screen has. Others are not built.
fn interface(namespace: &str, name: &str) -> Result<&'static str, String> {
    Ok(match (namespace, name) {
        (HTML, "html") => "HTMLHtmlElement",
        (HTML, "head") => "HTMLHeadElement",
        (HTML, "title") => "HTMLTitleElement",
        (HTML, "meta") => "HTMLMetaElement",
        (HTML, "link") => "HTMLLinkElement",
        (HTML, "script") => "HTMLScriptElement",
        (HTML, "style") => "HTMLStyleElement",
        (HTML, "body") => "HTMLBodyElement",
        (HTML, "div") => "HTMLDivElement",
        (HTML, "span") => "HTMLSpanElement",
        (HTML, "p") => "HTMLParagraphElement",
        (HTML, "a") => "HTMLAnchorElement",
        (HTML, "img") => "HTMLImageElement",
        (HTML, "h1" | "h2") => "HTMLHeadingElement",
        (HTML, "ul") => "HTMLUListElement",
        (HTML, "li") => "HTMLLIElement",
        (HTML, "button") => "HTMLButtonElement",
        (HTML, "input") => "HTMLInputElement",
        (HTML, "select") => "HTMLSelectElement",
        (HTML, "option") => "HTMLOptionElement",
        (HTML, "table") => "HTMLTableElement",
        (HTML, "thead" | "tbody") => "HTMLTableSectionElement",
        (HTML, "tr") => "HTMLTableRowElement",
        (HTML, "td" | "th") => "HTMLTableCellElement",
        (HTML, "header" | "nav" | "aside" | "main" | "section" | "kbd") => "HTMLElement",
        (SVG, "svg") => "SVGSVGElement",
        (SVG, "g") => "SVGGElement",
        (SVG, "title") => "SVGTitleElement",
        (SVG, "path") => "SVGPathElement",
        (SVG, "rect") => "SVGRectElement",
        (SVG, "circle") => "SVGCircleElement",
        (SVG, "polyline") => "SVGPolylineElement",
        (SVG, "line") => "SVGLineElement",
        _ => return missing(&format!("<{name}> element in {namespace}")),
    })
}

/// The place of the first frame of a stack that is a script of the page.
fn place(stack: &str) -> Option<Place> {
    stack.lines().find_map(|line| {
        let line = line.trim().trim_end_matches(')');
        let (rest, column) = line.rsplit_once(':')?;
        let (rest, line) = rest.rsplit_once(':')?;
        let file = rest.rsplit_once(['(', ' ']).map_or(rest, |(_, file)| file);
        file.ends_with(".js").then_some(())?;
        Some(Place {
            file: file.to_owned(),
            line: line.parse().ok()?,
            column: column.parse().ok()?,
        })
    })
}

pub fn create(namespace: &str, name: &str) -> Result<u32, String> {
    let namespace = match namespace {
        HTML => HTML,
        SVG => SVG,
        other => return missing(&format!("namespace {other}")),
    };
    let interface = interface(namespace, name)?;
    let place = place(&host(|host| host.stack())?);
    super::dom(|dom| {
        let created = place.map(|place| {
            let known = dom.places.iter().position(|other| *other == place);
            known.unwrap_or_else(|| {
                dom.places.push(place);
                dom.places.len() - 1
            })
        });
        let created = Some(created.ok_or("an element was created outside the page's scripts")?);
        Ok(dom.element(namespace, name, interface, created))
    })
}

impl Dom {
    fn element(
        &mut self,
        namespace: &'static str,
        name: &str,
        interface: &'static str,
        created: Option<usize>,
    ) -> u32 {
        self.add(Object::Element(Element {
            namespace,
            name: name.to_owned(),
            interface,
            attributes: Vec::new(),
            children: Vec::new(),
            parent: None,
            style: None,
            styles: Vec::new(),
            value: None,
            checked: None,
            reads: Vec::new(),
            created,
        }))
    }
    pub fn text(&mut self, data: String) -> u32 {
        self.add(Object::Text(Text { data, parent: None }))
    }
    pub fn get(&self, id: u32) -> Result<&Element, String> {
        match self.objects.get(id as usize) {
            Some(Object::Element(element)) => Ok(element),
            _ => Err("Illegal invocation: an element expected".into()),
        }
    }
    pub fn get_mut(&mut self, id: u32) -> Result<&mut Element, String> {
        match self.objects.get_mut(id as usize) {
            Some(Object::Element(element)) => Ok(element),
            _ => Err("Illegal invocation: an element expected".into()),
        }
    }
    pub fn children(&self, id: u32) -> &[u32] {
        match self.objects.get(id as usize) {
            Some(Object::Element(element)) => &element.children,
            Some(Object::Document(children) | Object::Fragment(children)) => children,
            _ => &[],
        }
    }
    fn children_mut(&mut self, id: u32) -> Result<&mut Vec<u32>, String> {
        match self.objects.get_mut(id as usize) {
            Some(Object::Element(element)) => Ok(&mut element.children),
            Some(Object::Document(children) | Object::Fragment(children)) => Ok(children),
            _ => Err("HierarchyRequestError: this node cannot have children".into()),
        }
    }
    pub fn parent(&self, id: u32) -> Option<u32> {
        match self.objects.get(id as usize) {
            Some(Object::Element(element)) => element.parent,
            Some(Object::Text(text)) => text.parent,
            _ => None,
        }
    }
    fn set_parent(&mut self, id: u32, parent: Option<u32>) -> Result<(), String> {
        match self.objects.get_mut(id as usize) {
            Some(Object::Element(element)) => element.parent = parent,
            Some(Object::Text(text)) => text.parent = parent,
            _ => return Err("HierarchyRequestError: this node cannot be a child".into()),
        }
        Ok(())
    }
    /// The node and its ancestors, from the inside out.
    pub fn ancestors(&self, id: u32) -> Vec<u32> {
        std::iter::successors(Some(id), |id| self.parent(*id)).collect()
    }
    pub fn append(&mut self, parent: u32, child: u32) -> Result<(), String> {
        if let Some(Object::Fragment(children)) = self.objects.get_mut(child as usize) {
            for child in std::mem::take(children) {
                self.set_parent(child, None)?;
                self.append(parent, child)?;
            }
            return Ok(());
        }
        if self.ancestors(parent).contains(&child) {
            return Err("HierarchyRequestError: a node cannot contain itself".into());
        }
        if parent == DOCUMENT && !self.children(DOCUMENT).is_empty() {
            return Err("HierarchyRequestError: the document has its root element".into());
        }
        if let Some(old) = self.parent(child) {
            self.children_mut(old)?.retain(|id| *id != child);
        }
        self.children_mut(parent)?.push(child);
        self.set_parent(child, Some(parent))
    }
    pub fn remove(&mut self, parent: u32, child: u32) -> Result<(), String> {
        if self.parent(child) != Some(parent) {
            return Err("NotFoundError: the node to remove is not a child of this node".into());
        }
        self.children_mut(parent)?.retain(|id| *id != child);
        self.set_parent(child, None)
    }
    pub fn replace_children(&mut self, parent: u32, text: String) -> Result<(), String> {
        for child in std::mem::take(self.children_mut(parent)?) {
            self.set_parent(child, None)?;
        }
        if !text.is_empty() {
            let text = self.text(text);
            self.append(parent, text)?;
        }
        Ok(())
    }
    /// The first element, in tree order, that `found` accepts.
    pub fn find(&self, found: impl Fn(&Element) -> bool) -> Option<u32> {
        let mut open: Vec<_> = self.children(DOCUMENT).to_vec();
        while let Some(id) = open.pop() {
            if self.get(id).is_ok_and(&found) {
                return Some(id);
            }
            open.extend(self.children(id).iter().rev());
        }
        None
    }
    /// Every element below a node, in tree order.
    pub fn below(&self, id: u32) -> Vec<u32> {
        let mut found = Vec::new();
        let mut open: Vec<_> = self.children(id).iter().rev().copied().collect();
        while let Some(id) = open.pop() {
            if self.get(id).is_ok() {
                found.push(id);
            }
            open.extend(self.children(id).iter().rev());
        }
        found
    }
    pub fn text_content(&self, id: u32) -> String {
        match self.objects.get(id as usize) {
            Some(Object::Text(text)) => text.data.clone(),
            _ => self
                .children(id)
                .iter()
                .map(|id| self.text_content(*id))
                .collect(),
        }
    }
    /// The children of a node as HTML (HTML standard, "serialising HTML fragments").
    pub fn markup(&self, id: u32) -> String {
        let children = self.children(id).iter();
        children.map(|child| self.outer_markup(*child)).collect()
    }
    pub fn outer_markup(&self, id: u32) -> String {
        let element = match self.objects.get(id as usize) {
            Some(Object::Element(element)) => element,
            Some(Object::Text(text)) => {
                let parent = text.parent.and_then(|parent| self.get(parent).ok());
                let raw = parent.is_some_and(|p| p.namespace == HTML && RAW.contains(&&*p.name));
                return if raw {
                    text.data.clone()
                } else {
                    escaped(&text.data)
                        .replace('<', "&lt;")
                        .replace('>', "&gt;")
                };
            }
            _ => return self.markup(id),
        };
        let mut out = format!("<{}", element.name);
        for (name, value) in &element.attributes {
            let value = escaped(value).replace('"', "&quot;");
            let value = value.replace('<', "&lt;").replace('>', "&gt;");
            out += &format!(" {name}=\"{value}\"");
        }
        out.push('>');
        if element.namespace != HTML || !VOID.contains(&&*element.name) {
            out += &format!("{}</{}>", self.markup(id), element.name);
        }
        out
    }
    /// The addresses of the sheets of this origin that the document links.
    pub fn linked_sheets(&self) -> Vec<String> {
        let all = self
            .below(DOCUMENT)
            .into_iter()
            .filter_map(|id| self.get(id).ok());
        let all = all.filter(|e| e.name == "link" && e.attribute("rel") == Some("stylesheet"));
        // The run has no network, so a sheet of another origin has no rules, as in the worker.
        all.filter_map(|e| e.attribute("href"))
            .filter(|href| href.starts_with('/') && !href.starts_with("//"))
            .map(str::to_owned)
            .collect()
    }
    /// The texts of the `<style>` elements.
    pub fn written_sheets(&self) -> Vec<String> {
        let all = self.below(DOCUMENT).into_iter();
        let all = all.filter(|id| self.get(*id).is_ok_and(|element| element.name == "style"));
        all.map(|id| self.text_content(id)).collect()
    }
    /// The element at `@1.2.1`: element positions from the root element down.
    pub fn at(&self, address: &str) -> Result<u32, String> {
        let lost = || format!("no element at {address}");
        let mut at = DOCUMENT;
        for step in address.strip_prefix('@').ok_or_else(lost)?.split('.') {
            let step: usize = step.parse().map_err(|_| lost())?;
            let elements = self.children(at).iter().filter(|id| self.get(**id).is_ok());
            at = *elements
                .clone()
                .nth(step.wrapping_sub(1))
                .ok_or_else(lost)?;
        }
        Ok(at)
    }

    /// Builds the tree with dui's own HTML parser. Answers the module scripts, one in each line.
    pub fn parse(&mut self, html: &str) -> Result<String, String> {
        let document = html_parser::parse(html);
        let mut scripts = Vec::new();
        let root = document.nodes.first().ok_or("an empty document")?;
        let mut open: Vec<_> = root.children.iter().rev().map(|n| (*n, DOCUMENT)).collect();
        while let Some((at, parent)) = open.pop() {
            let node = &document.nodes[at];
            match &node.kind {
                HtmlNodeKind::Document => return Err("a document inside the document".into()),
                HtmlNodeKind::Text { text } if parent == DOCUMENT => {
                    if !text.trim_ascii().is_empty() {
                        return Err("text outside the root element".into());
                    }
                }
                HtmlNodeKind::Text { text } => {
                    let text = self.text(text.clone());
                    self.append(parent, text)?;
                }
                HtmlNodeKind::Element { namespace, tag, .. } => {
                    if *namespace != HtmlNamespace::Html {
                        return missing("foreign content in the shipped document");
                    }
                    let id = self.element(HTML, tag, interface(HTML, tag)?, None);
                    for attribute in node.attrs() {
                        let value = attribute.value.clone().unwrap_or_default();
                        let name = attribute.qualified_name();
                        self.get_mut(id)?.attributes.push((name, value));
                    }
                    if tag == "script" {
                        match (node.attr("type").flatten(), node.attr("src").flatten()) {
                            (Some("module"), Some(src)) => scripts.push(src.to_owned()),
                            _ => return missing("script other than an external module"),
                        }
                    }
                    self.append(parent, id)?;
                    open.extend(node.children.iter().rev().map(|child| (*child, id)));
                }
            }
        }
        Ok(scripts.join("\n"))
    }
}
