//! The nodes and the tree that they form (DOM standard, section 4).
use super::attributes::Attribute;
use super::free::Names;
use super::value::Answer;
use super::window::Task;
use super::{DOCUMENT, Dom, Object, illegal, missing, observers::Change};
use std::iter::successors;

pub const HTML: &str = "http://www.w3.org/1999/xhtml";
pub const SVG: &str = "http://www.w3.org/2000/svg";
pub const MATHML: &str = "http://www.w3.org/1998/Math/MathML";

pub struct Node {
    pub kind: Kind,
    /// The document that the node belongs to.
    pub owner: u32,
    pub template_contents: bool,
    pub parent: Option<u32>,
    pub first: Option<u32>,
    pub last: Option<u32>,
    pub previous: Option<u32>,
    pub next: Option<u32>,
}
pub enum Kind {
    Document(Document),
    /// The name, the public and the system identifier.
    Doctype([String; 3]),
    Element(Box<Element>),
    Text(String),
    Comment(String),
    Fragment,
    /// The root of a shadow tree. It has no parent.
    Shadow(Shadow),
}
pub struct Shadow {
    pub host: u32,
    /// A page does not find it through its host.
    pub is_closed: bool,
}
#[derive(Default)]
pub struct Document {
    /// The name of the parsing mode.
    pub mode: &'static str,
}

#[derive(Clone, Copy)]
pub struct Sheet {
    pub id: u32,
    pub disabled: bool,
    pub media: Option<u32>,
}
pub struct Element {
    pub namespace: String,
    pub prefix: Option<String>,
    pub name: String,
    pub interface: &'static str,
    pub attributes: Vec<Attribute>,
    /// Its inline style, once a page asked for it.
    pub style: Option<u32>,
    pub sheet: Option<Sheet>,
    /// Where the parser found it: where its start tag starts and ends and where its end tag starts.
    pub place: Option<[usize; 3]>,
    pub control: super::controls::Control,
    /// Element-local offsets. Geometry and the viewport belong to the worker.
    pub scroll: [f64; 2],
    /// Whether a media element is silent, once the parser or the page decided it.
    pub muted: Option<bool>,
    /// The content of a `template`.
    pub content: Option<u32>,
    pub custom: super::custom::State,
    /// What its class got from `attachInternals`.
    pub internals: Option<u32>,
    /// The root of its shadow tree.
    pub shadow: Option<u32>,
}

impl Node {
    pub fn names(&self, names: &mut Names) {
        let Self {
            kind,
            owner,
            template_contents: _,
            parent,
            first,
            last,
            previous,
            next,
        } = self;
        names.objects.push(*owner);
        let near = [parent, first, last, previous, next];
        names.objects.extend(near.into_iter().flatten());
        if let Kind::Shadow(Shadow { host, is_closed: _ }) = kind {
            names.objects.push(*host);
        }
        let Kind::Element(element) = kind else {
            return;
        };
        let Element {
            attributes,
            style,
            sheet,
            content,
            shadow,
            namespace: _,
            prefix: _,
            name: _,
            interface: _,
            place: _,
            control,
            custom: _,
            internals,
            scroll: _,
            muted: _,
        } = &**element;
        names.objects.extend(internals);
        names
            .objects
            .extend(attributes.iter().filter_map(|a| a.node));
        names.objects.extend(control.validity);
        names.objects.extend(style);
        names.objects.extend(content);
        names.objects.extend(shadow);
        if let Some(Sheet {
            id,
            media,
            disabled: _,
        }) = sheet
        {
            names.objects.push(*id);
            names.objects.extend(media);
        }
    }
    pub fn new(kind: Kind, owner: u32) -> Self {
        Self {
            kind,
            owner,
            template_contents: false,
            parent: None,
            first: None,
            last: None,
            previous: None,
            next: None,
        }
    }
    /// The number that `Node.nodeType` answers.
    pub fn number(&self) -> usize {
        match self.kind {
            Kind::Element(_) => 1,
            Kind::Text(_) => 3,
            Kind::Comment(_) => 8,
            Kind::Document(_) => 9,
            Kind::Doctype(_) => 10,
            Kind::Fragment | Kind::Shadow(_) => 11,
        }
    }
}
impl Element {
    pub fn is_html(&self) -> bool {
        self.namespace == HTML
    }
    /// Whether it is the HTML element with this name.
    pub fn is(&self, name: &str) -> bool {
        self.is_html() && self.name == name
    }
}

impl Dom {
    pub fn node(&self, id: u32) -> Answer<&Node> {
        match self.object(id) {
            Some(Object::Node(node)) => Ok(node),
            _ => illegal(),
        }
    }
    fn node_mut(&mut self, id: u32) -> Answer<&mut Node> {
        match self.objects.get_mut(id as usize) {
            Some(Object::Node(node)) => Ok(node),
            _ => illegal(),
        }
    }
    pub fn element(&self, id: u32) -> Answer<&Element> {
        match self.object(id) {
            Some(Object::Node(Node {
                kind: Kind::Element(element),
                ..
            })) => Ok(element),
            _ => illegal(),
        }
    }
    pub fn element_mut(&mut self, id: u32) -> Answer<&mut Element> {
        match self.objects.get_mut(id as usize) {
            Some(Object::Node(Node {
                kind: Kind::Element(element),
                ..
            })) => Ok(element),
            _ => illegal(),
        }
    }
    /// Whether the node is the HTML element with this name.
    pub fn is(&self, id: u32, name: &str) -> bool {
        self.element(id).is_ok_and(|element| element.is(name))
    }
    pub fn is_element(&self, id: u32) -> bool {
        self.element(id).is_ok()
    }

    pub fn parent(&self, id: u32) -> Option<u32> {
        self.node(id).ok()?.parent
    }
    pub fn first(&self, id: u32) -> Option<u32> {
        self.node(id).ok()?.first
    }
    pub fn last(&self, id: u32) -> Option<u32> {
        self.node(id).ok()?.last
    }
    pub fn next(&self, id: u32) -> Option<u32> {
        self.node(id).ok()?.next
    }
    pub fn previous(&self, id: u32) -> Option<u32> {
        self.node(id).ok()?.previous
    }
    pub fn children(&self, id: u32) -> impl Iterator<Item = u32> + '_ {
        successors(self.first(id), |id| self.next(*id))
    }
    pub fn elements(&self, id: u32) -> impl Iterator<Item = u32> + '_ {
        self.children(id).filter(|id| self.is_element(*id))
    }
    /// The node and its ancestors, from the inside out.
    pub fn ancestors(&self, id: u32) -> impl Iterator<Item = u32> + '_ {
        successors(Some(id), |id| self.parent(*id))
    }
    pub fn root(&self, id: u32) -> u32 {
        self.ancestors(id).last().unwrap_or(id)
    }
    pub fn is_connected(&self, id: u32) -> bool {
        matches!(
            self.node(self.top(id)),
            Ok(Node {
                kind: Kind::Document(_),
                ..
            })
        )
    }
    /// The node after `at` in tree order, below `root`.
    pub fn following(&self, root: u32, at: u32) -> Option<u32> {
        self.first(at).or_else(|| self.following_all(root, at))
    }
    /// The node after `at` and everything below it.
    pub fn following_all(&self, root: u32, at: u32) -> Option<u32> {
        self.ancestors(at)
            .take_while(|id| *id != root)
            .find_map(|id| self.next(id))
    }
    /// Everything below a node, in tree order.
    pub fn below(&self, root: u32) -> impl Iterator<Item = u32> + '_ {
        successors(self.first(root), move |at| self.following(root, *at))
    }
    pub fn elements_below(&self, root: u32) -> impl Iterator<Item = u32> + '_ {
        self.below(root).filter(|id| self.is_element(*id))
    }
    /// The root element of the document and one of its children.
    pub fn root_element(&self, document: u32) -> Option<u32> {
        self.elements(document).next()
    }
    pub fn text_of(&self, id: u32) -> String {
        match self.node(id).map(|node| &node.kind) {
            Ok(Kind::Text(data) | Kind::Comment(data)) => data.clone(),
            _ => self
                .below(id)
                .filter_map(|id| match &self.node(id).ok()?.kind {
                    Kind::Text(data) => Some(data.as_str()),
                    Kind::Document(_)
                    | Kind::Doctype(_)
                    | Kind::Element(_)
                    | Kind::Comment(_)
                    | Kind::Fragment
                    | Kind::Shadow(_) => None,
                })
                .collect(),
        }
    }

    /// The text of a node's own text children.
    pub fn own_text(&self, id: u32) -> String {
        let is_text = |id: &u32| self.node(*id).is_ok_and(|node| node.number() == 3);
        self.children(id)
            .filter(is_text)
            .map(|id| self.text_of(id))
            .collect()
    }

    pub fn make(&mut self, mut kind: Kind, owner: u32) -> u32 {
        if let Kind::Element(element) = &mut kind
            && element.is("template")
        {
            let mut fragment = Node::new(Kind::Fragment, owner);
            fragment.template_contents = true;
            element.content = Some(self.add(Object::Node(fragment)));
        }
        self.has_loads |=
            matches!(&kind, Kind::Element(own) if own.is("iframe") || own.is("style"));
        let inline = matches!(&kind, Kind::Element(element) if element.attributes.iter()
            .any(|a| a.namespace.is_none() && a.name == "onformdata"));
        let id = self.add(Object::Node(Node::new(kind, owner)));
        if inline {
            self.reserve_formdata_handler(id);
        }
        id
    }

    /// Puts `child` before `before`, or at the end (DOM standard, "pre-insert").
    pub fn insert(&mut self, parent: u32, child: u32, before: Option<u32>) -> Answer<()> {
        let hierarchy = |what: &str| Err(format!("HierarchyRequestError: {what}"));
        if !matches!(
            self.node(parent)?.kind,
            Kind::Document(_) | Kind::Element(_) | Kind::Fragment | Kind::Shadow(_)
        ) {
            return hierarchy("This node cannot have children.");
        }
        if self.outside(parent).any(|id| id == child) {
            return hierarchy("The new child contains the parent.");
        }
        if before.is_some_and(|before| self.parent(before) != Some(parent)) {
            return Err("NotFoundError: The node before which the new node is to be inserted is not a child of this node.".into());
        }
        let is_fragment = matches!(self.node(child)?.kind, Kind::Fragment);
        let nodes: Vec<_> = if is_fragment {
            self.children(child).collect()
        } else {
            vec![child]
        };
        self.accept(parent, &nodes, child)?;
        let before = if before == Some(child) {
            self.next(child)
        } else {
            before
        };
        if is_fragment {
            self.empty(child)?;
        } else {
            self.detach(child)?;
        }
        if nodes.is_empty() {
            return Ok(());
        }
        let previous = match before {
            Some(before) => self.previous(before),
            None => self.last(parent),
        };
        let owner = self.node(parent)?.owner;
        if let Some(before) = before {
            self.ranges_grow(parent, before, nodes.len());
        }
        for &node in &nodes {
            self.link(parent, node, before)?;
            self.own(node, owner)?;
        }
        for &node in &nodes {
            self.tell_connected(node);
            self.load_frames(node)?;
        }
        self.renew_sheet(parent);
        self.version += 1;
        self.record(Change::tree(parent, nodes, Vec::new(), previous, before))
    }
    /// A frame is a box without a document. It still says once that it loaded, as a frame does whose
    /// page nobody can read.
    fn load_frames(&mut self, node: u32) -> Answer<()> {
        if !self.has_loads || !self.is_connected(node) {
            return Ok(());
        }
        for id in self.whole(node) {
            if self.is(id, "iframe") {
                self.later(Task::Fire(id, "load", false))?;
            } else {
                self.load_style(id)?;
            }
        }
        Ok(())
    }
    /// HTML standard, "update a style block": the element says that its sheet is there, once for
    /// each text.
    pub fn load_style(&mut self, id: u32) -> Answer<()> {
        if !self.is(id, "style") || !self.is_connected(id) {
            return Ok(());
        }
        let kind = self.attribute(id, "type")?.unwrap_or_default();
        if kind.is_empty() || kind.eq_ignore_ascii_case("text/css") {
            self.later(Task::Fire(id, "load", false))?;
        }
        Ok(())
    }
    /// Moves a node and all below it to another document.
    pub fn own(&mut self, node: u32, owner: u32) -> Answer<()> {
        if self.node(node)?.owner == owner {
            return Ok(());
        }
        for node in self.whole(node) {
            self.node_mut(node)?.owner = owner;
        }
        Ok(())
    }
    /// Whether these nodes can be children of `parent`, which `child` may be already.
    fn accept(&self, parent: u32, nodes: &[u32], child: u32) -> Answer<()> {
        let hierarchy = |what: &str| Err(format!("HierarchyRequestError: {what}"));
        let in_document = matches!(self.node(parent)?.kind, Kind::Document(_));
        let mut elements = 0;
        for &node in nodes {
            match self.node(node)?.kind {
                Kind::Document(_) | Kind::Fragment | Kind::Shadow(_) => {
                    return hierarchy("This node cannot be a child.");
                }
                Kind::Doctype(_) if !in_document => {
                    return hierarchy("A document type belongs to a document.");
                }
                Kind::Text(_) if in_document => {
                    return hierarchy("A document cannot have text.");
                }
                Kind::Element(_) => elements += 1,
                Kind::Doctype(_) | Kind::Text(_) | Kind::Comment(_) => {}
            }
        }
        if in_document && elements + self.elements(parent).filter(|id| *id != child).count() > 1 {
            return hierarchy("A document has one root element.");
        }
        if elements > 0 && self.top(parent) == DOCUMENT {
            for &node in nodes {
                let frame = self.whole(node).into_iter().find(|id| {
                    ["frame", "object", "embed"]
                        .iter()
                        .any(|name| self.is(*id, name))
                });
                if let Some(frame) = frame {
                    let name = &self.element(frame)?.name;
                    return missing(&format!("<{name}> in the document"));
                }
            }
        }
        Ok(())
    }
    fn link(&mut self, parent: u32, node: u32, before: Option<u32>) -> Answer<()> {
        let previous = match before {
            Some(before) => self.node_mut(before)?.previous.replace(node),
            None => self.node_mut(parent)?.last.replace(node),
        };
        match previous {
            Some(previous) => self.node_mut(previous)?.next = Some(node),
            None => self.node_mut(parent)?.first = Some(node),
        }
        let node = self.node_mut(node)?;
        (node.parent, node.previous, node.next) = (Some(parent), previous, before);
        Ok(())
    }
    /// The focus goes back to the body with a removed element, without an event. A removed dialog
    /// is modal no more.
    fn lose_focus(&mut self, node: u32) {
        let inside = |id: u32| self.outside(id).any(|id| id == node);
        let [focused, modal] = [self.focused, self.modal].map(|id| id.is_some_and(inside));
        if focused {
            self.focused = None;
        }
        if modal {
            self.modal = None;
        }
    }
    fn unlink(&mut self, node: u32) -> Answer<()> {
        let own = self.node_mut(node)?;
        let (parent, previous, next) = (own.parent.take(), own.previous.take(), own.next.take());
        let Some(parent) = parent else {
            return Ok(());
        };
        match previous {
            Some(previous) => self.node_mut(previous)?.next = next,
            None => self.node_mut(parent)?.first = next,
        }
        match next {
            Some(next) => self.node_mut(next)?.previous = previous,
            None => self.node_mut(parent)?.last = previous,
        }
        Ok(())
    }
    /// Takes a node out of its parent, if it has one.
    pub fn detach(&mut self, node: u32) -> Answer<()> {
        let own = self.node(node)?;
        let (Some(parent), previous, next) = (own.parent, own.previous, own.next) else {
            return Ok(());
        };
        self.leave(node);
        self.renew_sheets(node);
        self.renew_sheet(parent);
        self.lose_focus(node);
        self.hide_removed(node);
        self.tell_disconnected(node);
        self.unlink(node)?;
        self.version += 1;
        self.record(Change::tree(parent, Vec::new(), vec![node], previous, next))
    }
    /// Takes all children out at once.
    pub fn empty(&mut self, parent: u32) -> Answer<()> {
        let removed = self.take_children(parent)?;
        if removed.is_empty() {
            return Ok(());
        }
        self.record(Change::tree(parent, Vec::new(), removed, None, None))
    }
    fn take_children(&mut self, parent: u32) -> Answer<Vec<u32>> {
        self.renew_sheet(parent);
        let removed: Vec<_> = self.children(parent).collect();
        for &child in &removed {
            self.leave(child);
            self.renew_sheets(child);
            self.lose_focus(child);
            self.hide_removed(child);
            self.tell_disconnected(child);
            self.unlink(child)?;
        }
        self.version += 1;
        Ok(removed)
    }
    /// Gives a node other children, in one step for its observers.
    pub fn replace_all(&mut self, parent: u32, node: Option<u32>) -> Answer<()> {
        if let Some(node) = node {
            let nodes: Vec<_> = match self.node(node)?.kind {
                Kind::Fragment => self.children(node).collect(),
                _ => vec![node],
            };
            if self.outside(parent).any(|id| nodes.contains(&id)) {
                return Err("HierarchyRequestError: The new child contains the parent.".into());
            }
            self.detach(node)?;
        }
        self.silent(|dom| {
            let removed = dom.take_children(parent)?;
            if let Some(node) = node {
                dom.insert(parent, node, None)?;
            }
            let added: Vec<_> = dom.children(parent).collect();
            Ok(Change::tree(parent, added, removed, None, None))
        })
    }
    pub fn remove_child(&mut self, parent: u32, child: u32) -> Answer<()> {
        if self.node(child)?.parent != Some(parent) {
            return Err(
                "NotFoundError: The node to be removed is not a child of this node.".into(),
            );
        }
        self.detach(child)
    }
    pub fn replace_child(&mut self, parent: u32, new: u32, old: u32) -> Answer<()> {
        if self.node(old)?.parent != Some(parent) {
            return Err(
                "NotFoundError: The node to be replaced is not a child of this node.".into(),
            );
        }
        if new == old {
            return Ok(());
        }
        let mut before = self.next(old);
        if before == Some(new) {
            before = self.next(new);
        }
        let previous = self.previous(old).filter(|id| *id != new);
        if self.node(new)?.parent.is_some() {
            self.detach(new)?;
        }
        self.silent(|dom| {
            let added: Vec<_> = match dom.node(new)?.kind {
                Kind::Fragment => dom.children(new).collect(),
                _ => vec![new],
            };
            dom.detach(old)?;
            if let Err(error) = dom.insert(parent, new, before) {
                dom.insert(parent, old, before)?;
                return Err(error);
            }
            Ok(Change::tree(parent, added, vec![old], previous, before))
        })
    }

    pub fn clone_node(&mut self, id: u32, deep: bool, owner: u32) -> Answer<u32> {
        let node = self.node(id)?;
        let kind = match &node.kind {
            Kind::Document(_) => return missing("Node.cloneNode of a document"),
            Kind::Shadow(_) => {
                return Err("NotSupportedError: A shadow root cannot be copied.".into());
            }
            Kind::Doctype(parts) => Kind::Doctype(parts.clone()),
            Kind::Text(data) => Kind::Text(data.clone()),
            Kind::Comment(data) => Kind::Comment(data.clone()),
            Kind::Fragment => Kind::Fragment,
            Kind::Element(element) => Kind::Element(Box::new(Element {
                namespace: element.namespace.clone(),
                prefix: element.prefix.clone(),
                name: element.name.clone(),
                interface: element.interface,
                attributes: element.attributes.iter().map(Attribute::copy).collect(),
                style: None,
                sheet: None,
                place: None,
                control: element.control.clone(),
                scroll: [0.0; 2],
                muted: None,
                content: None,
                custom: super::custom::State::default(),
                internals: None,
                shadow: None,
            })),
        };
        let content = self.element(id).ok().and_then(|element| element.content);
        let template_contents = node.template_contents;
        let copy = self.make(kind, owner);
        if template_contents {
            self.node_mut(copy)?.template_contents = true;
        }
        self.upgrade(copy);
        if let Some(content) = content {
            let content = self.clone_node(content, deep, owner)?;
            self.element_mut(copy)?.content = Some(content);
        }
        if deep {
            let children: Vec<_> = self.children(id).collect();
            for child in children {
                let child = self.clone_node(child, true, owner)?;
                self.link(copy, child, None)?;
            }
        }
        Ok(copy)
    }
    /// Adds a child that no observer and no rule has to see, as a parser does.
    pub fn append_parsed(&mut self, parent: u32, child: u32) -> Answer<()> {
        self.link(parent, child, None)
    }
    pub fn set_data(&mut self, id: u32, new: String) -> Answer<()> {
        let old = match &mut self.node_mut(id)?.kind {
            Kind::Text(data) | Kind::Comment(data) => std::mem::replace(data, new),
            Kind::Document(_)
            | Kind::Doctype(_)
            | Kind::Element(_)
            | Kind::Fragment
            | Kind::Shadow(_) => return illegal(),
        };
        if let Some(parent) = self.parent(id) {
            self.renew_sheet(parent);
        }
        self.version += 1;
        self.texts += 1;
        self.record(Change::data(id, old))
    }
    pub fn data(&self, id: u32) -> Answer<&str> {
        match &self.node(id)?.kind {
            Kind::Text(data) | Kind::Comment(data) => Ok(data),
            Kind::Document(_)
            | Kind::Doctype(_)
            | Kind::Element(_)
            | Kind::Fragment
            | Kind::Shadow(_) => illegal(),
        }
    }
}
