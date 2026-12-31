//! Shadow trees and slots (DOM standard, sections 4.2.2 and 4.8).
//!
//! `parent` and the walks in `tree.rs` stay inside of one tree. The functions here go through the
//! root of a shadow tree to its host.
use super::lists::What;
use super::members::{Kind::*, Member};
use super::tree::{Kind, Shadow};
use super::value::{Answer, Value};
use super::{Dom, dom, host, markup, missing};
use std::collections::{BTreeMap, BTreeSet};
use std::iter::successors;

/// The slots of each shadow tree that can show something, by their names.
pub type Slots = BTreeMap<u32, BTreeMap<String, u32>>;

/// The elements without a hyphen in their name that can be a host.
const HOSTS: [&str; 18] = [
    "article",
    "aside",
    "blockquote",
    "body",
    "div",
    "footer",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "header",
    "main",
    "nav",
    "p",
    "section",
    "span",
];

impl Dom {
    /// The root of the shadow tree of an element, also of a closed one.
    pub fn shadow(&self, id: u32) -> Option<u32> {
        self.element(id).ok()?.shadow
    }
    /// The host of a shadow root.
    pub fn host(&self, id: u32) -> Option<u32> {
        if let Kind::Shadow(shadow) = &self.node(id).ok()?.kind {
            Some(shadow.host)
        } else {
            None
        }
    }
    /// The node and what is around it, through every host.
    pub fn outside(&self, id: u32) -> impl Iterator<Item = u32> + '_ {
        successors(Some(id), |id| self.parent(*id).or_else(|| self.host(*id)))
    }
    /// The root outside of all shadow trees.
    pub fn top(&self, id: u32) -> u32 {
        self.outside(id).last().unwrap_or(id)
    }
    /// A node and everything below it, with the shadow tree of an element before its children.
    pub fn whole(&self, node: u32) -> Vec<u32> {
        let mut all = Vec::new();
        let mut next = vec![node];
        while let Some(id) = next.pop() {
            all.push(id);
            next.extend(successors(self.last(id), |id| self.previous(*id)));
            next.extend(self.shadow(id));
        }
        all
    }
    /// The element that a node is shown in. A node that no slot shows keeps its parent.
    pub fn around(&self, id: u32) -> Option<u32> {
        let parent = self.parent(id)?;
        let slot = self.assigned_slot(id);
        Some(slot.or_else(|| self.host(parent)).unwrap_or(parent))
    }
    /// Whether an element is the host of the tree that `scope` is in.
    pub fn is_host_of(&self, id: u32, scope: Option<u32>) -> bool {
        let shadow = self.shadow(id);
        shadow.is_some() && shadow == scope.map(|scope| self.root(scope))
    }

    fn slot_name(&self, id: u32) -> Option<&str> {
        match &self.node(id).ok()?.kind {
            Kind::Text(_) => Some(""),
            Kind::Element(_) => Some(self.attribute(id, "slot").ok()?.unwrap_or_default()),
            Kind::Document(_)
            | Kind::Doctype(_)
            | Kind::Comment(_)
            | Kind::Fragment
            | Kind::Shadow(_) => None,
        }
    }
    /// The first slot of a tree with this name.
    fn slot(&self, root: u32, name: &str) -> Option<u32> {
        let mut all = self.elements_below(root).filter(|id| self.is(*id, "slot"));
        all.find(|id| {
            self.attribute(*id, "name")
                .is_ok_and(|own| own.unwrap_or_default() == name)
        })
    }
    pub fn assigned_slot(&self, id: u32) -> Option<u32> {
        let root = self.shadow(self.parent(id)?)?;
        self.slot(root, self.slot_name(id)?)
    }
    /// Children of `parent` came or went. DOM standard, "insert" and "remove": which slots show
    /// something else now.
    pub fn children_changed<'a>(
        &mut self,
        parent: u32,
        nodes: impl Iterator<Item = &'a u32> + Clone,
    ) -> Answer<()> {
        if !self.has_shadows || nodes.clone().next().is_none() {
            return Ok(());
        }
        if let Some(root) = self.shadow(parent) {
            let names = nodes.clone().filter_map(|id| self.slot_name(*id));
            let names: BTreeSet<_> = names.collect();
            let slots = names.into_iter().filter_map(|name| self.slot(root, name));
            for slot in slots.collect::<Vec<_>>() {
                self.signal_slot(slot)?;
            }
        }
        let root = self.root(parent);
        if self.host(root).is_none() {
            return Ok(());
        }
        // Its own content shows while nothing is assigned.
        if self.is(parent, "slot") && self.assigned(parent).is_empty() {
            self.signal_slot(parent)?;
        }
        let mut below = nodes.flat_map(|id| std::iter::once(*id).chain(self.elements_below(*id)));
        let has_slot = below.any(|id| self.is(id, "slot"));
        drop(below);
        if has_slot {
            self.slots_changed(root)?;
        }
        Ok(())
    }
    /// The same for the attributes that connect a node with a slot.
    pub fn slots_renamed(&mut self, id: u32, name: &str, old: Option<&str>) -> Answer<()> {
        if !self.has_shadows {
            return Ok(());
        }
        if name == "name" && self.is(id, "slot") && self.host(self.root(id)).is_some() {
            return self.slots_changed(self.root(id));
        }
        let host = self.parent(id).filter(|_| name == "slot");
        let Some(root) = host.and_then(|host| self.shadow(host)) else {
            return Ok(());
        };
        let new = self.attribute(id, name)?.unwrap_or_default();
        let old = old.unwrap_or_default();
        if new != old {
            let slots = [self.slot(root, old), self.slot(root, new)];
            for slot in slots.into_iter().flatten() {
                self.signal_slot(slot)?;
            }
        }
        Ok(())
    }
    /// A slot came, went or got another name.
    fn slots_changed(&mut self, root: u32) -> Answer<()> {
        let mut new = BTreeMap::new();
        for id in self.elements_below(root).filter(|id| self.is(*id, "slot")) {
            let name = self.attribute(id, "name")?.unwrap_or_default().to_owned();
            new.entry(name).or_insert(id);
        }
        let old = self.slots.insert(root, new.clone()).unwrap_or_default();
        let host = self.host(root);
        let names: BTreeSet<_> = old.keys().chain(new.keys()).collect();
        for name in names {
            let slots = [old.get(name), new.get(name)];
            let mut shown = host.into_iter().flat_map(|host| self.children(host));
            let is_shown = shown.any(|id| self.slot_name(id) == Some(name));
            drop(shown);
            if slots[0] == slots[1] || !is_shown {
                continue;
            }
            for slot in slots.into_iter().flatten() {
                self.signal_slot(*slot)?;
            }
        }
        Ok(())
    }
    /// The nodes of the host that a slot shows.
    fn assigned(&self, slot: u32) -> Vec<u32> {
        let root = self.root(slot);
        let name = self.attribute(slot, "name").ok().flatten();
        let name = name.unwrap_or_default();
        let Some(host) = self
            .host(root)
            .filter(|_| self.slot(root, name) == Some(slot))
        else {
            return Vec::new();
        };
        let own = |id: &u32| self.slot_name(*id) == Some(name);
        self.children(host).filter(own).collect()
    }
    /// The same with its own content if nothing is assigned, and without slots in slots.
    fn flattened(&self, slot: u32) -> Vec<u32> {
        let mut all = Vec::new();
        let mut next = vec![slot];
        while let Some(id) = next.pop() {
            let is_slot = self.is(id, "slot") && self.host(self.root(id)).is_some();
            if !is_slot {
                if id != slot {
                    all.push(id);
                }
                continue;
            }
            let mut nodes = self.assigned(id);
            if nodes.is_empty() {
                nodes = self.children(id).collect();
                nodes.retain(|id| self.slot_name(*id).is_some());
            }
            next.extend(nodes.into_iter().rev());
        }
        all
    }

    /// What a listener at `other` may see of a node: the node, or the host around it (DOM
    /// standard, "retarget").
    pub fn seen_from(&self, node: u32, other: u32) -> u32 {
        let mut node = node;
        loop {
            let root = self.root(node);
            let Some(host) = self.host(root) else {
                return node;
            };
            if self.outside(other).any(|id| id == root) {
                return node;
            }
            node = host;
        }
    }
    /// Whether no closed tree hides a node from `other`.
    pub fn is_open_to(&self, node: u32, other: u32) -> bool {
        let mut hidden = self.outside(node).filter(|root| self.is_closed(*root));
        hidden.all(|root| self.outside(other).any(|id| id == root))
    }
    fn is_closed(&self, root: u32) -> bool {
        let node = self.node(root);
        node.is_ok_and(|node| matches!(&node.kind, Kind::Shadow(own) if own.is_closed))
    }
}

fn attach(this: u32, a: &[Value]) -> Answer {
    let Value::Held(given) = a[0] else {
        return Err("TypeError: attachShadow needs a mode.".into());
    };
    let host = host()?;
    let mode = host.property(given, "mode", 's')?;
    let is_closed = match mode.text() {
        "open" => false,
        "closed" => true,
        other => return Err(format!("TypeError: '{other}' is no mode of a shadow root.")),
    };
    for name in ["clonable", "delegatesFocus", "serializable"] {
        if host.property(given, name, 'B')?.is_true() {
            return missing(&format!("attachShadow with {name}"));
        }
    }
    if host.property(given, "slotAssignment", 'S')?.text() == "manual" {
        return missing("attachShadow with manual slots");
    }
    dom(|dom| {
        let element = dom.element(this)?;
        let name = element.name.as_str();
        if !element.is_html() || !(name.contains('-') || HOSTS.contains(&name)) {
            return Err(format!(
                "NotSupportedError: <{name}> cannot have a shadow tree."
            ));
        }
        if dom.is_disabled_by_class(this, "shadow") {
            return Err(
                "NotSupportedError: The class of the element allows no shadow tree.".into(),
            );
        }
        if element.shadow.is_some() {
            return Err("NotSupportedError: The element has a shadow tree already.".into());
        }
        let owner = dom.node(this)?.owner;
        let kind = Kind::Shadow(Shadow {
            host: this,
            is_closed,
        });
        let root = dom.make(kind, owner);
        dom.element_mut(this)?.shadow = Some(root);
        dom.has_shadows = true;
        dom.version += 1;
        Ok(Value::Object(root))
    })
}
fn options(a: &Value) -> Answer<bool> {
    let Value::Held(given) = a else {
        return Ok(false);
    };
    Ok(host()?.property(*given, "flatten", 'B')?.is_true())
}
fn assigned(this: u32, a: &[Value], elements: bool) -> Answer {
    let flatten = options(&a[0])?;
    dom(|dom| {
        let mut all = if flatten {
            dom.flattened(this)
        } else {
            dom.assigned(this)
        };
        all.retain(|id| !elements || dom.is_element(*id));
        Ok(Value::Objects(all))
    })
}
/// What a page finds through an open root only.
fn open(id: Option<u32>, root: impl Fn(&Dom, u32) -> u32) -> Answer {
    dom(|dom| Ok(id.filter(|id| !dom.is_closed(root(dom, *id))).into()))
}

#[rustfmt::skip]
pub const MEMBERS: &[Member] = &[
    Member("Element", "attachShadow", "D", Call, attach),
    Member("Element", "shadowRoot", "", Get, |this, _| open(dom(|dom| dom.shadow(this)), |_, id| id)),
    Member("Element|Text", "assignedSlot", "", Get, |this, _| open(dom(|dom| dom.assigned_slot(this)), Dom::root)),
    Member("HTMLSlotElement", "assignedNodes", "D", Call, |this, a| assigned(this, a, false)),
    Member("HTMLSlotElement", "assignedElements", "D", Call, |this, a| assigned(this, a, true)),
    Member("ShadowRoot", "host", "", Get, |this, _| dom(|dom| Ok(dom.host(this).into()))),
    Member("ShadowRoot", "mode", "", Get, |this, _| dom(|dom| Ok(if dom.is_closed(this) { "closed" } else { "open" }.into()))),
    Member("ShadowRoot", "innerHTML", "", Get, |this, _| dom(|dom| Ok(dom.markup_of_children(this)?.into()))),
    Member("ShadowRoot", "innerHTML", "z", Set, markup::set_inner),
    Member("ShadowRoot", "activeElement", "", Get, |this, _| dom(|dom| {
        let own = dom.focused.map(|own| dom.seen_from(own, this));
        Ok(own.filter(|own| dom.root(*own) == this).into())
    })),
    Member("ShadowRoot", "styleSheets", "", Get, |this, _| dom(|dom| Ok(Value::Object(dom.live(this, What::Sheets))))),
    Member("ShadowRoot", "adoptedStyleSheets", "", Get, super::rules::adopted),
    Member("ShadowRoot", "adoptedStyleSheets", "l", Set, super::rules::adopt),
];
