//! The attributes of elements, as texts and as nodes.
use super::members::{Kind::*, Member};
use super::value::{Answer, Value};
use super::{Dom, Object, dom, free::Names, illegal, lists::What, observers::Change};

/// Its name is written once, with the prefix.
#[derive(Clone)]
pub struct Attribute {
    pub name: String,
    pub prefix: Option<String>,
    pub namespace: Option<String>,
    pub value: String,
    pub node: Option<u32>,
}
/// The object of an attribute. Without an element it keeps the value itself.
pub struct Node {
    element: Option<u32>,
    own: Attribute,
}

impl Attribute {
    /// Whether a page can find the element by this value.
    pub fn names_element(&self) -> bool {
        matches!(self.name.as_str(), "id" | "name")
    }
}
impl Node {
    pub fn names(&self, names: &mut Names) {
        let Self { element, own } = self;
        names.objects.extend(element);
        names.objects.extend(own.node);
    }
}

impl Attribute {
    pub fn new(name: String, value: String) -> Self {
        Self {
            name,
            prefix: None,
            namespace: None,
            value,
            node: None,
        }
    }
    pub fn local(&self) -> &str {
        let prefix = self.prefix.as_ref().map_or(0, |prefix| prefix.len() + 1);
        &self.name[prefix..]
    }
    pub fn copy(&self) -> Self {
        Self {
            node: None,
            ..self.clone()
        }
    }
}

/// Splits a qualified name as the DOM standard validates and extracts it.
pub fn qualified(namespace: Option<&str>, name: &str) -> Answer<(Option<String>, Option<String>)> {
    let is_name = |text: &str| {
        let mut all = text.chars();
        all.next()
            .is_some_and(|c| c.is_alphabetic() || "_:".contains(c) || !c.is_ascii())
            && !text.contains(|c: char| c.is_ascii_whitespace() || "/>\0".contains(c))
    };
    if !is_name(name) {
        return Err(format!(
            "InvalidCharacterError: '{name}' is not a valid name."
        ));
    }
    let namespace = namespace.filter(|text| !text.is_empty()).map(str::to_owned);
    let prefix = name.split_once(':').map(|(prefix, _)| prefix.to_owned());
    let wrong = (prefix.is_some() && namespace.is_none())
        || (prefix.as_deref() == Some("xml")
            && namespace.as_deref() != Some("http://www.w3.org/XML/1998/namespace"))
        || ((name == "xmlns" || prefix.as_deref() == Some("xmlns"))
            != (namespace.as_deref() == Some("http://www.w3.org/2000/xmlns/")));
    if wrong {
        return Err("NamespaceError: The name does not fit its namespace.".into());
    }
    Ok((namespace, prefix))
}
fn check(name: &str) -> Answer<()> {
    if name.is_empty() || name.contains(|c: char| c.is_ascii_whitespace() || "\0/=>".contains(c)) {
        return Err(format!(
            "InvalidCharacterError: '{name}' is not a valid attribute name."
        ));
    }
    Ok(())
}

impl Dom {
    /// The value of the attribute with this qualified name, as it is written.
    pub fn attribute(&self, id: u32, name: &str) -> Answer<Option<&str>> {
        let all = &self.element(id)?.attributes;
        Ok(all
            .iter()
            .find(|a| a.name == name)
            .map(|a| a.value.as_str()))
    }
    pub fn has(&self, id: u32, name: &str) -> bool {
        self.attribute(id, name).is_ok_and(|value| value.is_some())
    }
    fn find(&self, id: u32, namespace: Option<&str>, local: &str) -> Answer<Option<usize>> {
        let namespace = namespace.filter(|text| !text.is_empty());
        let all = &self.element(id)?.attributes;
        Ok(all
            .iter()
            .position(|a| a.namespace.as_deref() == namespace && a.local() == local))
    }
    /// The name of an attribute that a page asks for: HTML elements have small letters.
    fn asked(&self, id: u32, name: &str) -> Answer<String> {
        Ok(if self.element(id)?.is_html() {
            name.to_ascii_lowercase()
        } else {
            name.to_owned()
        })
    }
    pub fn set_attribute(&mut self, id: u32, name: &str, value: String) -> Answer<()> {
        let at = self
            .element(id)?
            .attributes
            .iter()
            .position(|a| a.name == name);
        self.put(id, at, Attribute::new(name.to_owned(), value))
    }
    fn put(&mut self, id: u32, at: Option<usize>, new: Attribute) -> Answer<()> {
        let all = &mut self.element_mut(id)?.attributes;
        let (old, at) = match at {
            Some(at) => (Some(std::mem::replace(&mut all[at].value, new.value)), at),
            None => {
                all.push(new);
                (None, all.len() - 1)
            }
        };
        let own = &all[at];
        let (name, namespace) = (own.local().to_owned(), own.namespace.clone());
        let called = own.names_element().then(|| own.value.clone());
        self.called.extend(called);
        if namespace.is_none() && name == "onformdata" {
            self.reserve_formdata_handler(id);
        }
        self.changed(id, name, namespace, old)
    }
    fn changed(
        &mut self,
        id: u32,
        name: String,
        namespace: Option<String>,
        old: Option<String>,
    ) -> Answer<()> {
        self.version += 1;
        if namespace.is_none() {
            if name == "popovertarget" {
                self.popovers.targets.remove(&id);
            }
            if matches!(name.as_str(), "src" | "srcdoc" | "sandbox") && self.is(id, "iframe") {
                self.discard_frames(id);
            }
            self.attribute_changed(id, &name, old.as_deref())?;
        }
        self.tell_changed(id, &name, namespace.as_deref(), old.as_deref());
        let kind = (namespace.is_none() && name == "type").then(|| old.clone());
        self.record(Change::attribute(id, name, namespace, old))?;
        kind.map_or(Ok(()), |old| self.type_changed(id, old.as_deref()))
    }
    pub fn remove_attribute(&mut self, id: u32, name: &str) -> Answer<()> {
        let at = self
            .element(id)?
            .attributes
            .iter()
            .position(|a| a.name == name);
        at.map_or(Ok(()), |at| self.take(id, at).map(drop))
    }
    fn take(&mut self, id: u32, at: usize) -> Answer<u32> {
        let own = self.element_mut(id)?.attributes.remove(at);
        let node = match own.node {
            Some(node) => node,
            None => self.add(Object::Attribute(Node {
                element: None,
                own: own.copy(),
            })),
        };
        if let Some(Object::Attribute(node)) = self.objects.get_mut(node as usize) {
            node.element = None;
            node.own.value.clone_from(&own.value);
        }
        if own.namespace.is_none() && own.name == "onformdata" {
            self.remove_formdata_handler(id);
        }
        self.changed(id, own.local().to_owned(), own.namespace, Some(own.value))?;
        Ok(node)
    }
    /// The object of one attribute. The page gets the same one each time.
    pub fn attribute_node(&mut self, id: u32, at: usize) -> Answer<Option<u32>> {
        let Some(own) = self.element(id)?.attributes.get(at) else {
            return Ok(None);
        };
        if let Some(node) = own.node {
            return Ok(Some(node));
        }
        let own = own.copy();
        let element = Some(id);
        let node = self.add(Object::Attribute(Node { element, own }));
        self.element_mut(id)?.attributes[at].node = Some(node);
        Ok(Some(node))
    }
    fn node_at(&mut self, id: u32, at: Option<usize>) -> Answer {
        match at {
            Some(at) => Ok(self.attribute_node(id, at)?.into()),
            None => Ok(Value::Null),
        }
    }
    fn loose(&self, id: u32) -> Answer<&Node> {
        match self.object(id) {
            Some(Object::Attribute(node)) => Ok(node),
            _ => illegal(),
        }
    }
    fn attribute_value(&self, id: u32) -> Answer<&str> {
        let node = self.loose(id)?;
        if let Some(element) = node.element {
            let all = self.element(element)?.attributes.iter();
            let mut own = all.filter(|a| a.node == Some(id));
            if let Some(own) = own.next() {
                return Ok(&own.value);
            }
        }
        Ok(&node.own.value)
    }
    fn write_attribute(&mut self, id: u32, value: String) -> Answer<()> {
        if let Some(element) = self.loose(id)?.element {
            let all = &self.element(element)?.attributes;
            let at = all.iter().position(|a| a.node == Some(id));
            return self.put(element, at, Attribute::new(String::new(), value));
        }
        if let Some(Object::Attribute(node)) = self.objects.get_mut(id as usize) {
            node.own.value = value;
        }
        Ok(())
    }
    fn adopt_attribute(&mut self, id: u32, given: u32) -> Answer {
        let node = self.loose(given)?;
        if node.element == Some(id) {
            return Ok(Value::Object(given));
        }
        if node.element.is_some() {
            return Err("InUseAttributeError: The attribute belongs to another element.".into());
        }
        let mut own = node.own.copy();
        let at = self.find(id, own.namespace.as_deref(), own.local())?;
        let old = match at {
            Some(at) => Some(self.take(id, at)?),
            None => None,
        };
        own.node = Some(given);
        if let Some(Object::Attribute(node)) = self.objects.get_mut(given as usize) {
            node.element = Some(id);
        }
        self.put(id, None, own)?;
        Ok(old.into())
    }
}

fn get(this: u32, a: &[Value]) -> Answer {
    dom(|dom| {
        let name = dom.asked(this, a[0].text())?;
        Ok(dom.attribute(this, &name)?.map(str::to_owned).into())
    })
}
fn namespaced(value: &Value) -> Option<&str> {
    Some(value.text()).filter(|text| !text.is_empty())
}
fn set_ns(this: u32, a: &[Value]) -> Answer {
    let (namespace, prefix) = qualified(namespaced(&a[0]), a[1].text())?;
    dom(|dom| {
        let new = Attribute {
            prefix,
            namespace,
            ..Attribute::new(a[1].text().to_owned(), a[2].text().to_owned())
        };
        let at = dom.find(this, new.namespace.as_deref(), new.local())?;
        dom.put(this, at, new)?;
        Ok(Value::Undefined)
    })
}
fn toggle(this: u32, a: &[Value]) -> Answer {
    check(a[0].text())?;
    dom(|dom| {
        let name = dom.asked(this, a[0].text())?;
        let there = dom.has(this, &name);
        let wanted = match a[1] {
            Value::Bool(wanted) => wanted,
            _ => !there,
        };
        if wanted && !there {
            dom.set_attribute(this, &name, String::new())?;
        } else if !wanted {
            dom.remove_attribute(this, &name)?;
        }
        Ok(wanted.into())
    })
}
fn read(this: u32, read: fn(&Node) -> Value) -> Answer {
    dom(|dom| dom.loose(this).map(read))
}
fn create(namespace: Option<&str>, name: &str) -> Answer {
    let (namespace, prefix) = match namespace {
        Some(_) => qualified(namespace, name)?,
        None => (None, None),
    };
    check(name)?;
    let own = Attribute {
        namespace,
        prefix,
        ..Attribute::new(name.to_owned(), String::new())
    };
    let element = None;
    Ok(Value::Object(dom(|dom| {
        dom.add(Object::Attribute(Node { element, own }))
    })))
}
/// The element of a map of attributes.
fn owner(this: u32) -> Answer<u32> {
    dom(|dom| dom.list_node(this))
}
fn remove_named(this: u32, find: impl Fn(&Dom, u32) -> Answer<Option<usize>>) -> Answer {
    dom(|dom| match find(dom, this)? {
        Some(at) => Ok(Value::Object(dom.take(this, at)?)),
        None => Err("NotFoundError: The element has no such attribute.".into()),
    })
}
fn place(dom: &Dom, id: u32, name: &str) -> Answer<Option<usize>> {
    let name = dom.asked(id, name)?;
    Ok(dom
        .element(id)?
        .attributes
        .iter()
        .position(|a| a.name == name))
}

#[rustfmt::skip]
pub const MEMBERS: &[Member] = &[
    Member("Element", "getAttribute", "s", Call, get),
    Member("Element", "getAttributeNS", "ns", Call, |this, a| dom(|dom| {
        let at = dom.find(this, namespaced(&a[0]), a[1].text())?;
        Ok(at.map(|at| dom.element(this).map(|e| e.attributes[at].value.clone())).transpose()?.into())
    })),
    Member("Element", "hasAttribute", "s", Call, |this, a| get(this, a).map(|value| (value != Value::Null).into())),
    Member("Element", "hasAttributeNS", "ns", Call, |this, a| dom(|dom| Ok(dom.find(this, namespaced(&a[0]), a[1].text())?.is_some().into()))),
    Member("Element", "hasAttributes", "", Call, |this, _| dom(|dom| Ok((!dom.element(this)?.attributes.is_empty()).into()))),
    Member("Element", "getAttributeNames", "", Call, |this, _| dom(|dom| Ok(Value::Texts(dom.element(this)?.attributes.iter().map(|a| a.name.clone()).collect())))),
    Member("Element", "setAttribute", "ss", Call, |this, a| {
        check(a[0].text())?;
        dom(|dom| { let name = dom.asked(this, a[0].text())?; dom.set_attribute(this, &name, a[1].text().to_owned())?; Ok(Value::Undefined) })
    }),
    Member("Element", "setAttributeNS", "nss", Call, set_ns),
    Member("Element", "removeAttribute", "s", Call, |this, a| dom(|dom| { let name = dom.asked(this, a[0].text())?; dom.remove_attribute(this, &name)?; Ok(Value::Undefined) })),
    Member("Element", "removeAttributeNS", "ns", Call, |this, a| dom(|dom| {
        if let Some(at) = dom.find(this, namespaced(&a[0]), a[1].text())? { dom.take(this, at)?; }
        Ok(Value::Undefined)
    })),
    Member("Element", "toggleAttribute", "sB", Call, toggle),
    Member("Element", "attributes", "", Get, |this, _| dom(|dom| Ok(Value::Object(dom.live(this, What::Attributes))))),
    Member("Element", "getAttributeNode", "s", Call, |this, a| dom(|dom| { let at = place(dom, this, a[0].text())?; dom.node_at(this, at) })),
    Member("Element", "getAttributeNodeNS", "ns", Call, |this, a| dom(|dom| { let at = dom.find(this, namespaced(&a[0]), a[1].text())?; dom.node_at(this, at) })),
    Member("Element", "setAttributeNode", "o", Call, |this, a| dom(|dom| dom.adopt_attribute(this, a[0].object().unwrap_or_default()))),
    Member("Element", "setAttributeNodeNS", "o", Call, |this, a| dom(|dom| dom.adopt_attribute(this, a[0].object().unwrap_or_default()))),
    Member("Element", "removeAttributeNode", "o", Call, |this, a| remove_named(this, |dom, id| Ok(dom.element(id)?.attributes.iter().position(|own| own.node == a[0].object())))),
    Member("NamedNodeMap", "getNamedItem", "s", Call, |this, a| { let this = owner(this)?; dom(|dom| { let at = place(dom, this, a[0].text())?; dom.node_at(this, at) }) }),
    Member("NamedNodeMap", "getNamedItemNS", "ns", Call, |this, a| { let this = owner(this)?; dom(|dom| { let at = dom.find(this, namespaced(&a[0]), a[1].text())?; dom.node_at(this, at) }) }),
    Member("NamedNodeMap", "setNamedItem", "o", Call, |this, a| { let this = owner(this)?; dom(|dom| dom.adopt_attribute(this, a[0].object().unwrap_or_default())) }),
    Member("NamedNodeMap", "setNamedItemNS", "o", Call, |this, a| { let this = owner(this)?; dom(|dom| dom.adopt_attribute(this, a[0].object().unwrap_or_default())) }),
    Member("NamedNodeMap", "removeNamedItem", "s", Call, |this, a| remove_named(owner(this)?, |dom, id| place(dom, id, a[0].text()))),
    Member("NamedNodeMap", "removeNamedItemNS", "ns", Call, |this, a| remove_named(owner(this)?, |dom, id| dom.find(id, namespaced(&a[0]), a[1].text()))),
    Member("Attr", "name", "", Get, |this, _| read(this, |n| n.own.name.as_str().into())),
    Member("Attr", "localName", "", Get, |this, _| read(this, |n| n.own.local().into())),
    Member("Attr", "prefix", "", Get, |this, _| read(this, |n| n.own.prefix.clone().into())),
    Member("Attr", "namespaceURI", "", Get, |this, _| read(this, |n| n.own.namespace.clone().into())),
    Member("Attr", "ownerElement", "", Get, |this, _| read(this, |n| n.element.into())),
    Member("Attr", "specified", "", Get, |_, _| Ok(true.into())),
    Member("Attr", "value", "", Get, |this, _| dom(|dom| Ok(dom.attribute_value(this)?.into()))),
    Member("Attr", "value", "s", Set, |this, a| dom(|dom| dom.write_attribute(this, a[0].text().to_owned()).map(|()| Value::Undefined))),
    Member("Document", "createAttribute", "s", Call, |_, a| create(None, &a[0].text().to_ascii_lowercase())),
    Member("Document", "createAttributeNS", "ns", Call, |_, a| create(Some(a[0].text()), a[1].text())),
];
/// The value of an attribute node, which is a node for `Node.nodeValue` and `textContent`.
pub fn value(this: u32) -> Answer {
    dom(|dom| Ok(dom.attribute_value(this)?.into()))
}
pub fn set_value(this: u32, value: &str) -> Answer {
    dom(|dom| {
        dom.write_attribute(this, value.to_owned())
            .map(|()| Value::Undefined)
    })
}
pub fn name(this: u32) -> Answer {
    read(this, |node| node.own.name.as_str().into())
}
