//! Reads one built HTML page into source-model nodes.
//!
//! The reader keeps the nesting the file has written: it adds no implied element and moves
//! none. `dui_core::html_parser` builds the document a browser would, which has other nodes
//! and other ids, so it cannot stand in for this one.

use super::text::{Decoded, decode_entities, space};
use dui_core::{
    html_parser::{HtmlNamespace, svg_attribute_name, svg_tag_name},
    source_model::{Element, Expr, Fragment, Location, Node, Text},
};
use regex::Regex;
use serde_json::Value;
use std::{collections::BTreeMap, sync::LazyLock};

enum Kind {
    Text(Decoded),
    Element {
        tag: String,
        namespace: HtmlNamespace,
        attrs: Vec<(String, Option<Decoded>)>,
        children: Vec<usize>,
    },
}

struct PageNode {
    kind: Kind,
    start: usize,
    end: usize,
}

/// The nodes of a page in document order, addressed by index.
struct Page {
    nodes: Vec<PageNode>,
    roots: Vec<usize>,
}

static CLOSE_TAG: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        "^</[",
        space!(),
        "]*([a-zA-Z][^",
        space!(),
        ">]*)[",
        space!(),
        "]*>"
    ))
    .expect("valid end tag pattern")
});
static OPEN_TAG: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        "^<[",
        space!(),
        "]*([a-zA-Z][^",
        space!(),
        "/>]*)((?:\"[^\"]*\"|'[^']*'|[^",
        space!(),
        "'\">=]+|=[",
        space!(),
        "]*(?:\"[^\"]*\"|'[^']*'|[^",
        space!(),
        ">]+)|[",
        space!(),
        "])*?)(/?)>"
    ))
    .expect("valid start tag pattern")
});
static ATTRIBUTE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        "([^",
        space!(),
        "=/>]+)(?:[",
        space!(),
        "]*=[",
        space!(),
        "]*(?:\"([^\"]*)\"|'([^']*)'|([^",
        space!(),
        ">]+)))?"
    ))
    .expect("valid attribute pattern")
});
static RAW_TEXT_END: LazyLock<[(&str, Regex); 3]> = LazyLock::new(|| {
    ["script", "style", "template"].map(|tag| {
        let pattern = format!("</[{0}]*(?i-u:{tag})[{0}]*>", space!());
        (tag, Regex::new(&pattern).expect("valid raw text end"))
    })
});

fn is_void(tag: &str) -> bool {
    matches!(
        tag,
        "area"
            | "base"
            | "br"
            | "col"
            | "embed"
            | "hr"
            | "img"
            | "input"
            | "link"
            | "meta"
            | "param"
            | "source"
            | "track"
            | "wbr"
    )
}

fn is_invisible(tag: &str) -> bool {
    matches!(tag, "script" | "style" | "template" | "head" | "noscript")
}

fn attributes(
    raw: &str,
    namespace: HtmlNamespace,
) -> Result<Vec<(String, Option<Decoded>)>, String> {
    let mut attrs = Vec::new();
    for found in ATTRIBUTE.captures_iter(raw) {
        let mut name = found[1].to_lowercase();
        match namespace {
            HtmlNamespace::Svg => {
                if let Some(adjusted) = svg_attribute_name(&name) {
                    name = adjusted.to_owned();
                }
            }
            HtmlNamespace::MathMl if name == "definitionurl" => name = "definitionURL".to_owned(),
            HtmlNamespace::MathMl | HtmlNamespace::Html => {}
        }
        let value = found
            .get(2)
            .or_else(|| found.get(3))
            .or_else(|| found.get(4))
            .map(|value| decode_entities(value.as_str()))
            .transpose()?;
        attrs.push((name, value));
    }
    Ok(attrs)
}

/// The namespace of a new element, from the one it opens in.
fn child_namespace(parent: Option<(&str, HtmlNamespace)>, tag: &str) -> HtmlNamespace {
    let namespace = match parent {
        Some(("foreignObject" | "desc" | "title", HtmlNamespace::Svg)) | None => {
            HtmlNamespace::Html
        }
        Some((_, namespace)) => namespace,
    };
    match (namespace, tag) {
        (HtmlNamespace::Html, "svg") => HtmlNamespace::Svg,
        (HtmlNamespace::Html, "math") => HtmlNamespace::MathMl,
        _ => namespace,
    }
}

fn after(html: &str, from: usize, end: &str) -> usize {
    html.get(from..)
        .and_then(|rest| rest.find(end))
        .map_or(html.len(), |found| from + found + end.len())
}

impl Page {
    fn parse(html: &str) -> Result<Self, String> {
        let mut page = Self {
            nodes: Vec::new(),
            roots: Vec::new(),
        };
        let mut open: Vec<usize> = Vec::new();
        let mut at = 0;
        while at < html.len() {
            let rest = &html[at..];
            if !rest.starts_with('<') {
                let end = rest.find('<').map_or(html.len(), |found| at + found);
                let text = decode_entities(&html[at..end])?;
                page.append(&open, Kind::Text(text), at, end);
                at = end;
            } else if rest.starts_with("<!--") {
                at = after(html, at + 4, "-->");
            } else if rest.starts_with("<!") || rest.starts_with("<?") {
                at = after(html, at + 2, ">");
            } else if let Some(close) = CLOSE_TAG.captures(rest) {
                at += close[0].len();
                page.close(&mut open, &close[1].to_lowercase(), at);
            } else if let Some(tag) = OPEN_TAG.captures(rest) {
                at = page.open(html, at, &tag, &mut open)?;
            } else {
                at += 1;
            }
        }
        Ok(page)
    }

    fn append(&mut self, open: &[usize], kind: Kind, start: usize, end: usize) -> usize {
        let index = self.nodes.len();
        self.nodes.push(PageNode { kind, start, end });
        let parent = open
            .last()
            .and_then(|parent| match &mut self.nodes[*parent].kind {
                Kind::Element { children, .. } => Some(children),
                Kind::Text(_) => None,
            });
        parent.unwrap_or(&mut self.roots).push(index);
        index
    }

    fn close(&mut self, open: &mut Vec<usize>, tag: &str, end: usize) {
        let found = open.iter().rposition(|index| {
            self.element(*index)
                .is_some_and(|(name, _)| name.to_lowercase() == tag)
        });
        if let Some(depth) = found {
            self.nodes[open[depth]].end = end;
            open.truncate(depth);
        }
    }

    /// Adds the element of a start tag and returns the offset after what it consumed.
    fn open(
        &mut self,
        html: &str,
        start: usize,
        found: &regex::Captures,
        open: &mut Vec<usize>,
    ) -> Result<usize, String> {
        let mut tag = found[1].to_lowercase();
        let parent = open.last().and_then(|index| self.element(*index));
        let namespace = child_namespace(parent, &tag);
        if namespace == HtmlNamespace::Svg
            && let Some(adjusted) = svg_tag_name(&tag)
        {
            tag = adjusted.to_owned();
        }
        let mut end = start + found[0].len();
        let closed = &found[3] == "/" || is_void(&tag);
        let raw_text_end = RAW_TEXT_END
            .iter()
            .find_map(|(name, pattern)| (*name == tag).then_some(pattern));
        if !closed && let Some(pattern) = raw_text_end {
            end = pattern
                .find(&html[end..])
                .map_or(html.len(), |close| end + close.end());
        }
        let kind = Kind::Element {
            attrs: attributes(&found[2], namespace)?,
            tag,
            namespace,
            children: Vec::new(),
        };
        let index = self.append(open, kind, start, end);
        if !closed && raw_text_end.is_none() {
            open.push(index);
        }
        Ok(end)
    }

    fn element(&self, index: usize) -> Option<(&str, HtmlNamespace)> {
        match &self.nodes[index].kind {
            Kind::Element { tag, namespace, .. } => Some((tag, *namespace)),
            Kind::Text(_) => None,
        }
    }

    fn children(&self, index: usize) -> &[usize] {
        match &self.nodes[index].kind {
            Kind::Element { children, .. } => children,
            Kind::Text(_) => &[],
        }
    }

    /// The children of the first `body`, or without one the visible roots.
    fn visible_roots(&self) -> Vec<usize> {
        // Indices follow document order, so the first match is the first in the file.
        let body = (0..self.nodes.len())
            .find(|index| self.element(*index).is_some_and(|(tag, _)| tag == "body"));
        if let Some(body) = body {
            return self.children(body).to_vec();
        }
        let mut out = Vec::new();
        self.collect_visible(&self.roots, &mut out);
        out
    }

    fn collect_visible(&self, nodes: &[usize], out: &mut Vec<usize>) {
        for index in nodes {
            match self.element(*index) {
                Some(("html", _)) => self.collect_visible(self.children(*index), out),
                Some((tag, _)) if is_invisible(tag) => {}
                Some(_) | None => out.push(*index),
            }
        }
    }
}

/// Turns byte offsets into locations. A production build often has the page on one line, so
/// the column of each node is counted from the node before it, not from the line start.
struct Locator<'a> {
    file: &'a str,
    text: &'a str,
    line_starts: Vec<usize>,
    /// The last offset counted, with the start of its line and the characters between them.
    last: (usize, usize, usize),
}

impl<'a> Locator<'a> {
    fn new(file: &'a str, text: &'a str) -> Self {
        let line_starts = std::iter::once(0)
            .chain(text.match_indices('\n').map(|(at, _)| at + 1))
            .collect();
        Self {
            file,
            text,
            line_starts,
            last: (0, 0, 0),
        }
    }

    fn at(&mut self, start: usize, end: usize) -> Location {
        let line = self.line_starts.partition_point(|begin| *begin <= start);
        let begin = self.line_starts[line - 1];
        let (last, last_begin, count) = self.last;
        let column = if last_begin == begin && last <= start {
            count + self.text[last..start].chars().count()
        } else {
            self.text[begin..start].chars().count()
        };
        self.last = (start, begin, column);
        Location {
            file: self.file.to_owned(),
            line: offset(line),
            column: offset(column + 1),
            start: offset(start),
            end: offset(end.max(start + 1)),
        }
    }
}

fn offset(value: usize) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}

pub(super) struct PageLink {
    pub(super) node: String,
    pub(super) href: String,
    pub(super) location: Location,
}

struct Converter<'a> {
    page: &'a Page,
    locator: Locator<'a>,
    links: Vec<PageLink>,
}

impl Converter<'_> {
    fn shown(&self, text: &Decoded) -> Result<String, String> {
        text.clone().map_err(|_| {
            format!(
                "{}: a character reference is half of a surrogate pair",
                self.locator.file
            )
        })
    }

    fn convert(&mut self, index: usize, id: String) -> Result<Option<Node>, String> {
        let page = self.page;
        let node = &page.nodes[index];
        let location = self.locator.at(node.start, node.end);
        let (tag, attrs, inner) = match &node.kind {
            Kind::Text(text) => {
                return Ok(Some(text_node(id, self.shown(text)?, location)));
            }
            Kind::Element {
                tag,
                attrs,
                children,
                ..
            } => (tag, attrs, children),
        };
        if is_invisible(tag) {
            return Ok(None);
        }
        let mut props = BTreeMap::new();
        for (name, value) in attrs {
            let value = match value {
                Some(text) => Value::String(self.shown(text)?),
                None => Value::Bool(true),
            };
            props.insert(name.clone(), Expr::Literal { value });
        }
        let mut children = Vec::new();
        for (position, child) in inner.iter().enumerate() {
            children.extend(self.convert(*child, format!("{id}.{position}"))?);
        }
        if tag == "a"
            && let Some(Expr::Literal {
                value: Value::String(href),
            }) = props.get("href")
        {
            self.links.push(PageLink {
                node: id.clone(),
                href: href.clone(),
                location: location.clone(),
            });
        }
        Ok(Some(element(id, tag, props, children, location)))
    }
}

pub(super) fn text_node(id: String, value: String, location: Location) -> Node {
    Node::Text(Text {
        id,
        parts: vec![Expr::Literal {
            value: Value::String(value),
        }],
        location,
    })
}

pub(super) fn element(
    id: String,
    tag: &str,
    props: BTreeMap<String, Expr>,
    children: Vec<Node>,
    location: Location,
) -> Node {
    Node::Element(Element {
        prop_sources: Vec::new(),
        id,
        tag: tag.to_owned(),
        role: None,
        role_provenance: None,
        module: None,
        package: None,
        props,
        class_evidence: None,
        style: Vec::new(),
        unresolved_style: Vec::new(),
        unmodeled_style: Vec::new(),
        generated_text: None,
        generated_boxes: None,
        marker: None,
        omitted_component_ancestors: Vec::new(),
        drawing: None,
        control: None,
        symbol: None,
        particles: None,
        embedded_document: None,
        children,
        shadow_root: None,
        location,
    })
}

/// The visible nodes of a page and its links, each link after those inside it.
pub(super) fn read(
    html: &str,
    file: &str,
    component: &str,
) -> Result<(Vec<Node>, Vec<PageLink>), String> {
    let page = Page::parse(html)?;
    let mut converter = Converter {
        page: &page,
        locator: Locator::new(file, html),
        links: Vec::new(),
    };
    let mut nodes = Vec::new();
    for (position, index) in page.visible_roots().into_iter().enumerate() {
        nodes.extend(converter.convert(index, format!("{component}@0.{position}"))?);
    }
    Ok((nodes, converter.links))
}

/// The fragment around the nodes of a page. It stands at the first character of the file.
pub(super) fn root(component: &str, file: &str, html: &str, children: Vec<Node>) -> Node {
    // An offset inside a surrogate pair stood for the start of its character.
    let end = html
        .chars()
        .next()
        .filter(|c| c.len_utf16() == 1)
        .map_or(0, char::len_utf8);
    Node::Fragment(Fragment {
        provides: None,
        id: format!("{component}#root"),
        children,
        location: Locator::new(file, html).at(0, end),
    })
}
