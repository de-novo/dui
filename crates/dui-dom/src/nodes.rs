//! What a page does with nodes: `Node`, `ParentNode`, `ChildNode`, `Element` and `CharacterData`.
use super::lists::What;
use super::members::{Kind::*, Member};
use super::tree::{Kind, SVG};
use super::value::{Answer, Value};
use super::window::Task;
use super::{Dom, Object, attributes, dom, markup::beside, missing, selector};

const NODE: &str = "Element|CharacterData|DocumentType";
const PARENT: &str = "Document|DocumentFragment|Element";

/// An attribute is a node too, but it is in no tree.
fn is_attribute(this: u32) -> bool {
    dom(|dom| matches!(dom.object(this), Some(Object::Attribute(_))))
}
fn see(this: u32, read: fn(&Dom, u32) -> Option<u32>) -> Answer {
    dom(|dom| Ok(read(dom, this).into()))
}
fn node(value: &Value) -> u32 {
    value.object().unwrap_or_default()
}

fn name(this: u32) -> Answer {
    if is_attribute(this) {
        return attributes::name(this);
    }
    dom(|dom| {
        Ok(match &dom.node(this)?.kind {
            Kind::Document(_) => "#document".into(),
            Kind::Doctype([name, ..]) => name.as_str().into(),
            Kind::Element(element) if element.is_html() => {
                element.qualified().to_ascii_uppercase().into()
            }
            Kind::Element(element) => element.qualified().into(),
            Kind::Text(_) => "#text".into(),
            Kind::Comment(_) => "#comment".into(),
            Kind::Fragment | Kind::Shadow(_) => "#document-fragment".into(),
        })
    })
}
fn value(this: u32) -> Answer {
    if is_attribute(this) {
        return attributes::value(this);
    }
    dom(|dom| Ok(dom.data(this).map_or(Value::Null, Value::from)))
}
fn set_value(this: u32, new: &str) -> Answer {
    if is_attribute(this) {
        return attributes::set_value(this, new);
    }
    dom(|dom| {
        if dom.data(this).is_ok() {
            dom.ranges_edit(this, 0, usize::MAX, new);
            dom.set_data(this, new.to_owned())?;
        }
        Ok(Value::Undefined)
    })
}
fn text(this: u32) -> Answer {
    if is_attribute(this) {
        return attributes::value(this);
    }
    dom(|dom| {
        Ok(match dom.node(this)?.kind {
            Kind::Document(_) | Kind::Doctype(_) => Value::Null,
            _ => dom.text_of(this).into(),
        })
    })
}
fn set_text(this: u32, new: &str) -> Answer {
    if !is_attribute(this)
        && dom(|dom| {
            matches!(
                dom.node(this).map(|n| &n.kind),
                Ok(Kind::Element(_) | Kind::Fragment | Kind::Shadow(_))
            )
        })
    {
        return dom(|dom| {
            let owner = dom.node(this)?.owner;
            let text = (!new.is_empty()).then(|| dom.make(Kind::Text(new.to_owned()), owner));
            dom.replace_all(this, text)?;
            Ok(Value::Undefined)
        });
    }
    set_value(this, new)
}
impl Dom {
    /// The nodes and texts of arguments as one node.
    fn gather(&mut self, arguments: &[Value], owner: u32) -> Answer<Option<u32>> {
        let mut nodes = Vec::new();
        for argument in arguments {
            nodes.push(match argument {
                Value::Object(id) => {
                    self.node(*id)?;
                    *id
                }
                other => self.make(Kind::Text(other.text().to_owned()), owner),
            });
        }
        if let [only] = nodes[..] {
            return Ok(Some(only));
        }
        let fragment = self.make(Kind::Fragment, owner);
        for node in nodes {
            self.insert(fragment, node, None)?;
        }
        Ok(Some(fragment))
    }
    pub(super) fn compare(&self, this: u32, other: u32) -> Answer<usize> {
        if this == other {
            return Ok(0);
        }
        let path = |id| {
            let mut path: Vec<_> = self.ancestors(id).collect();
            path.reverse();
            path
        };
        let (own, others) = (path(this), path(other));
        if own[0] != others[0] {
            return Ok(1 | 32 | if this > other { 2 } else { 4 });
        }
        let same = own.iter().zip(&others).take_while(|(a, b)| a == b).count();
        Ok(match (own.get(same), others.get(same)) {
            (_, None) => 8 | 2,
            (None, _) => 16 | 4,
            (Some(a), Some(b)) => {
                let mut after = std::iter::successors(self.next(*a), |id| self.next(*id));
                if after.any(|id| id == *b) { 4 } else { 2 }
            }
        })
    }
    fn equal(&self, a: u32, b: u32) -> Answer<bool> {
        let same = match (&self.node(a)?.kind, &self.node(b)?.kind) {
            (Kind::Document(_), Kind::Document(_)) | (Kind::Fragment, Kind::Fragment) => true,
            (Kind::Doctype(a), Kind::Doctype(b)) => a == b,
            (Kind::Text(a), Kind::Text(b)) | (Kind::Comment(a), Kind::Comment(b)) => a == b,
            (Kind::Element(a), Kind::Element(b)) => {
                let has = |own: &attributes::Attribute| {
                    b.attributes.iter().any(|other| {
                        other.namespace == own.namespace
                            && other.local() == own.local()
                            && other.value == own.value
                    })
                };
                (&a.namespace, &a.prefix, &a.name) == (&b.namespace, &b.prefix, &b.name)
                    && a.attributes.len() == b.attributes.len()
                    && a.attributes.iter().all(has)
            }
            _ => false,
        };
        if !same || self.children(a).count() != self.children(b).count() {
            return Ok(false);
        }
        for (a, b) in self.children(a).zip(self.children(b)) {
            if !self.equal(a, b)? {
                return Ok(false);
            }
        }
        Ok(true)
    }
    fn normalize(&mut self, this: u32) -> Answer<()> {
        let texts: Vec<_> = self
            .below(this)
            .filter(|id| matches!(self.node(*id).map(|n| &n.kind), Ok(Kind::Text(_))))
            .collect();
        let mut at = 0;
        while at < texts.len() {
            let first = texts[at];
            at += 1;
            let mut data = self.data(first)?.to_owned();
            if data.is_empty() {
                self.detach(first)?;
                continue;
            }
            let mut joined = Vec::new();
            while at < texts.len()
                && self.next(joined.last().map_or(first, |(id, _)| *id)) == Some(texts[at])
            {
                let length = data.encode_utf16().count();
                data += self.data(texts[at])?;
                joined.push((texts[at], length));
                at += 1;
            }
            if !joined.is_empty() {
                self.set_data(first, data)?;
            }
            for (id, length) in joined {
                self.ranges_join(first, length, id);
                self.detach(id)?;
            }
        }
        Ok(())
    }
}

fn put(this: u32, arguments: &[Value], before: fn(&Dom, u32) -> Option<u32>) -> Answer {
    dom(|dom| {
        let owner = dom.node(this)?.owner;
        if let Some(new) = dom.gather(arguments, owner)? {
            let before = before(dom, this);
            dom.insert(this, new, before)?;
        }
        Ok(Value::Undefined)
    })
}
/// Puts nodes before or after this one, or in its place.
fn around(this: u32, arguments: &[Value], replace: bool, after: bool) -> Answer {
    dom(|dom| {
        let Some(parent) = dom.parent(this) else {
            return Ok(Value::Undefined);
        };
        let given = |id: &u32| arguments.iter().any(|a| a.object() == Some(*id));
        let viable_next =
            std::iter::successors(dom.next(this), |id| dom.next(*id)).find(|id| !given(id));
        let viable_previous =
            std::iter::successors(dom.previous(this), |id| dom.previous(*id)).find(|id| !given(id));
        let owner = dom.node(this)?.owner;
        let Some(new) = dom.gather(arguments, owner)? else {
            return Ok(Value::Undefined);
        };
        if replace && dom.parent(this) == Some(parent) {
            dom.replace_child(parent, new, this)?;
        } else if replace || after {
            dom.insert(parent, new, viable_next)?;
        } else {
            let before = match viable_previous {
                Some(previous) => dom.next(previous),
                None => dom.first(parent),
            };
            dom.insert(parent, new, before)?;
        }
        Ok(Value::Undefined)
    })
}
fn replace_children(this: u32, arguments: &[Value]) -> Answer {
    dom(|dom| {
        let owner = dom.node(this)?.owner;
        let new = dom.gather(arguments, owner)?;
        dom.replace_all(this, new)?;
        Ok(Value::Undefined)
    })
}
fn insert(this: u32, a: &[Value], before: Option<u32>) -> Answer {
    dom(|dom| dom.insert(this, node(&a[0]), before))?;
    Ok(a[0].clone())
}
fn insert_adjacent(this: u32, place: &str, new: &Value) -> Answer {
    dom(|dom| {
        let Some((parent, before)) = beside(dom, this, place)? else {
            return Ok(Value::Null);
        };
        let owner = dom.node(this)?.owner;
        let id = match new {
            Value::Object(id) => *id,
            text => dom.make(Kind::Text(text.text().to_owned()), owner),
        };
        dom.insert(parent, id, before)?;
        Ok(Value::Object(id))
    })
}

fn select_all(this: u32, a: &[Value]) -> Answer {
    let list = selector::parse(a[0].text())?;
    dom(|dom| {
        let mut found = Vec::new();
        for id in dom.elements_below(this) {
            if list.matches(dom, id, Some(this))? {
                found.push(id);
            }
        }
        Ok(Value::Object(dom.nodes(found)))
    })
}
fn select(this: u32, a: &[Value]) -> Answer {
    let list = selector::parse(a[0].text())?;
    dom(|dom| {
        for id in dom.elements_below(this) {
            if list.matches(dom, id, Some(this))? {
                return Ok(Value::Object(id));
            }
        }
        Ok(Value::Null)
    })
}
fn closest(this: u32, a: &[Value]) -> Answer {
    let list = selector::parse(a[0].text())?;
    dom(|dom| {
        for id in dom.ancestors(this).filter(|id| dom.is_element(*id)) {
            if list.matches(dom, id, Some(this))? {
                return Ok(Value::Object(id));
            }
        }
        Ok(Value::Null)
    })
}
fn matches(this: u32, a: &[Value]) -> Answer {
    let list = selector::parse(a[0].text())?;
    dom(|dom| Ok(list.matches(dom, this, Some(this))?.into()))
}
fn by_id(this: u32, a: &[Value]) -> Answer {
    dom(|dom| {
        let wanted = Some(a[0].text()).filter(|id| !id.is_empty());
        let mut all = dom.elements_below(this);
        Ok(all
            .find(|id| wanted.is_some() && dom.attribute(*id, "id").is_ok_and(|own| own == wanted))
            .into())
    })
}
fn live(this: u32, what: What) -> Answer {
    dom(|dom| Ok(Value::Object(dom.live(this, what))))
}

/// Replaces units of the text, which counts as JavaScript does.
fn edit(this: u32, from: f64, count: f64, new: &str) -> Answer {
    dom(|dom| {
        let mut units: Vec<u16> = dom.data(this)?.encode_utf16().collect();
        let (from, count) = (from as usize, count as usize);
        if from > units.len() {
            return Err("IndexSizeError: The offset is past the end of the text.".into());
        }
        let to = from.saturating_add(count).min(units.len());
        units.splice(from..to, new.encode_utf16());
        dom.ranges_edit(this, from, to, new);
        dom.set_data(this, String::from_utf16_lossy(&units))?;
        Ok(Value::Undefined)
    })
}
fn part(this: u32, from: f64, count: f64) -> Answer {
    dom(|dom| {
        let units: Vec<u16> = dom.data(this)?.encode_utf16().collect();
        let from = from as usize;
        if from > units.len() {
            return Err("IndexSizeError: The offset is past the end of the text.".into());
        }
        let to = from.saturating_add(count as usize).min(units.len());
        Ok(String::from_utf16_lossy(&units[from..to]).into())
    })
}
fn split(this: u32, a: &[Value]) -> Answer {
    let at = a[0].number();
    let rest = part(this, at, f64::from(u32::MAX))?;
    dom(|dom| {
        let owner = dom.node(this)?.owner;
        let new = dom.make(Kind::Text(rest.text().to_owned()), owner);
        if let Some(parent) = dom.parent(this) {
            let next = dom.next(this);
            dom.insert(parent, new, next)?;
            dom.ranges_split(this, at as usize, new);
        }
        Ok::<_, String>(new)
    })
    .and_then(|new| edit(this, at, f64::from(u32::MAX), "").map(|_| Value::Object(new)))
}
fn whole(this: u32) -> Answer {
    dom(|dom| {
        let is_text = |id: &u32| matches!(dom.node(*id).map(|n| &n.kind), Ok(Kind::Text(_)));
        let first =
            std::iter::successors(Some(this), |id| dom.previous(*id).filter(is_text)).last();
        let all = std::iter::successors(first, |id| dom.next(*id).filter(is_text));
        Ok(all.map(|id| dom.text_of(id)).collect::<String>().into())
    })
}
fn root(this: u32, a: &[Value]) -> Answer {
    let composed = if let Value::Held(options) = a[0] {
        super::host()?.property(options, "composed", 'B')?.is_true()
    } else {
        false
    };
    dom(|dom| {
        let root = if composed {
            dom.top(this)
        } else {
            dom.root(this)
        };
        Ok(Value::Object(root))
    })
}
/// The namespace of a prefix, from the outside of a node.
fn namespace(dom: &Dom, id: u32, prefix: Option<&str>) -> Option<String> {
    let start = if dom.is_element(id) {
        Some(id)
    } else if matches!(dom.node(id).ok()?.kind, Kind::Document(_)) {
        dom.root_element(id)
    } else {
        dom.parent(id)
    };
    for id in dom.ancestors(start?) {
        let Ok(element) = dom.element(id) else {
            continue;
        };
        if element.prefix.as_deref() == prefix {
            return Some(element.namespace.clone());
        }
        let name = prefix.map_or("xmlns".into(), |prefix| format!("xmlns:{prefix}"));
        if let Some(own) = element.attributes.iter().find(|a| a.name == name) {
            return Some(own.value.clone()).filter(|value| !value.is_empty());
        }
    }
    None
}
/// The nearest `svg` around an element, out of the shadow tree of a `use` or a component as well.
fn owner_svg(dom: &Dom, id: u32) -> Option<u32> {
    let up = |id: &u32| dom.parent(*id).or_else(|| dom.host(*id));
    std::iter::successors(up(&id), up)
        .find(|id| (dom.element(*id)).is_ok_and(|own| own.namespace == SVG && own.name == "svg"))
}
impl Dom {
    pub fn is_muted(&self, id: u32) -> Answer<bool> {
        match self.element(id)?.muted {
            Some(muted) => Ok(muted),
            // Browsers differ in whether an attribute that a script adds changes the sound.
            None if self.attribute(id, "muted")?.is_some() => {
                missing("HTMLMediaElement.muted after a script set the attribute")
            }
            None => Ok(false),
        }
    }
    fn mute(&mut self, id: u32, muted: bool) -> Answer<()> {
        if self.is_muted(id)? != muted {
            self.element_mut(id)?.muted = Some(muted);
            self.later(Task::Fire(id, "volumechange", false))?;
        }
        Ok(())
    }
}
fn no_text(value: &Value) -> Option<&str> {
    Some(value.text()).filter(|text| !text.is_empty())
}

#[rustfmt::skip]
pub const MEMBERS: &[Member] = &[
    Member("Node", "nodeType", "", Get, |this, _| if is_attribute(this) { Ok(2usize.into()) } else { dom(|dom| Ok(dom.node(this)?.number().into())) }),
    Member("Node", "nodeName", "", Get, |this, _| name(this)),
    Member("Element", "tagName", "", Get, |this, _| name(this)),
    Member("Node", "nodeValue", "", Get, |this, _| value(this)),
    Member("Node", "nodeValue", "z", Set, |this, a| set_value(this, a[0].text())),
    Member("Node", "textContent", "", Get, |this, _| text(this)),
    Member("Node", "textContent", "z", Set, |this, a| set_text(this, a[0].text())),
    Member("Node", "parentNode", "", Get, |this, _| see(this, |dom, id| dom.parent(id))),
    Member("Node", "parentElement", "", Get, |this, _| see(this, |dom, id| dom.parent(id).filter(|id| dom.is_element(*id)))),
    Member("Node", "firstChild", "", Get, |this, _| see(this, |dom, id| dom.first(id))),
    Member("Node", "lastChild", "", Get, |this, _| see(this, |dom, id| dom.last(id))),
    Member("Node", "previousSibling", "", Get, |this, _| see(this, |dom, id| dom.previous(id))),
    Member("Node", "nextSibling", "", Get, |this, _| see(this, |dom, id| dom.next(id))),
    Member("Node", "ownerDocument", "", Get, |this, _| see(this, |dom, id| dom.node(id).map_or(Some(super::DOCUMENT), |n| Some(n.owner)).filter(|owner| *owner != id))),
    Member("Node", "childNodes", "", Get, |this, _| live(this, What::ChildNodes)),
    Member("Node", "isConnected", "", Get, |this, _| dom(|dom| Ok(dom.is_connected(this).into()))),
    Member("Node", "baseURI", "", Get, |this, _| dom(|dom| Ok(dom.base(this).into()))),
    Member("Node", "getRootNode", "D", Call, root),
    Member("Node", "hasChildNodes", "", Call, |this, _| dom(|dom| Ok(dom.first(this).is_some().into()))),
    Member("Node", "contains", "o", Call, |this, a| dom(|dom| Ok(a[0].object().is_some_and(|id| dom.ancestors(id).any(|id| id == this)).into()))),
    Member("Node", "compareDocumentPosition", "o", Call, |this, a| dom(|dom| Ok(dom.compare(this, node(&a[0]))?.into()))),
    Member("Node", "isSameNode", "o", Call, |this, a| Ok((a[0].object() == Some(this)).into())),
    Member("Node", "isEqualNode", "o", Call, |this, a| dom(|dom| Ok(a[0].object().map_or(Ok(false), |id| dom.equal(this, id))?.into()))),
    Member("Node", "normalize", "", Call, |this, _| dom(|dom| dom.normalize(this).map(|()| Value::Undefined))),
    Member("Node", "cloneNode", "B", Call, |this, a| dom(|dom| { let owner = dom.node(this)?.owner; Ok(Value::Object(dom.clone_node(this, a[0].is_true(), owner)?)) })),
    Member("Node", "appendChild", "o", Call, |this, a| insert(this, a, None)),
    Member("Node", "insertBefore", "oo", Call, |this, a| insert(this, a, a[1].object())),
    Member("Node", "removeChild", "o", Call, |this, a| { dom(|dom| dom.remove_child(this, node(&a[0])))?; Ok(a[0].clone()) }),
    Member("Node", "replaceChild", "oo", Call, |this, a| { dom(|dom| dom.replace_child(this, node(&a[0]), node(&a[1])))?; Ok(a[1].clone()) }),
    Member("Node", "lookupNamespaceURI", "n", Call, |this, a| dom(|dom| Ok(namespace(dom, this, no_text(&a[0])).into()))),
    Member("Node", "isDefaultNamespace", "n", Call, |this, a| dom(|dom| Ok((namespace(dom, this, None).as_deref() == no_text(&a[0])).into()))),
    Member(PARENT, "children", "", Get, |this, _| live(this, What::Children)),
    Member(PARENT, "childElementCount", "", Get, |this, _| dom(|dom| Ok(dom.elements(this).count().into()))),
    Member(PARENT, "firstElementChild", "", Get, |this, _| see(this, |dom, id| dom.elements(id).next())),
    Member(PARENT, "lastElementChild", "", Get, |this, _| see(this, |dom, id| dom.elements(id).last())),
    Member(PARENT, "append", "+m", Call, |this, a| put(this, a, |_, _| None)),
    Member(PARENT, "prepend", "+m", Call, |this, a| put(this, a, |dom, id| dom.first(id))),
    Member(PARENT, "replaceChildren", "+m", Call, replace_children),
    Member(PARENT, "querySelector", "s", Call, select),
    Member(PARENT, "querySelectorAll", "s", Call, select_all),
    Member("Document|DocumentFragment", "getElementById", "s", Call, by_id),
    Member("Document|Element", "getElementsByTagName", "s", Call, |this, a| live(this, What::Tag(a[0].text().to_owned()))),
    Member("Document|Element", "getElementsByTagNameNS", "ns", Call, |this, a| live(this, What::Named(a[0].text().to_owned(), a[1].text().to_owned()))),
    Member("Document|Element", "getElementsByClassName", "s", Call, |this, a| live(this, What::Classes(a[0].text().split_ascii_whitespace().map(str::to_owned).collect()))),
    Member("Element|CharacterData", "previousElementSibling", "", Get, |this, _| see(this, |dom, id| std::iter::successors(dom.previous(id), |id| dom.previous(*id)).find(|id| dom.is_element(*id)))),
    Member("Element|CharacterData", "nextElementSibling", "", Get, |this, _| see(this, |dom, id| std::iter::successors(dom.next(id), |id| dom.next(*id)).find(|id| dom.is_element(*id)))),
    Member(NODE, "remove", "", Call, |this, _| dom(|dom| dom.detach(this).map(|()| Value::Undefined))),
    Member(NODE, "before", "+m", Call, |this, a| around(this, a, false, false)),
    Member(NODE, "after", "+m", Call, |this, a| around(this, a, false, true)),
    Member(NODE, "replaceWith", "+m", Call, |this, a| around(this, a, true, false)),
    Member("Element", "localName", "", Get, |this, _| dom(|dom| Ok(dom.element(this)?.name.as_str().into()))),
    Member("Element", "prefix", "", Get, |this, _| dom(|dom| Ok(dom.element(this)?.prefix.clone().into()))),
    Member("Element", "namespaceURI", "", Get, |this, _| dom(|dom| Ok(Some(dom.element(this)?.namespace.clone()).filter(|n| !n.is_empty()).into()))),
    Member("Element", "classList", "", Get, |this, _| live(this, What::Tokens("class"))),
    Member("Element", "classList", "s", Set, |this, a| dom(|dom| dom.set_attribute(this, "class", a[0].text().to_owned()).map(|()| Value::Undefined))),
    Member("HTMLAnchorElement|HTMLAreaElement|HTMLLinkElement", "relList", "", Get, |this, _| live(this, What::Tokens("rel"))),
    Member("HTMLAnchorElement|HTMLAreaElement|HTMLLinkElement", "relList", "s", Set, |this, a| dom(|dom| dom.set_attribute(this, "rel", a[0].text().to_owned()).map(|()| Value::Undefined))),
    Member("HTMLElement|SVGElement", "dataset", "", Get, |this, _| live(this, What::Data)),
    Member("Element", "closest", "s", Call, closest),
    Member("Element", "matches", "s", Call, matches),
    Member("Element", "webkitMatchesSelector", "s", Call, matches),
    Member("Element", "insertAdjacentElement", "so", Call, |this, a| insert_adjacent(this, a[0].text(), &a[1])),
    Member("Element", "insertAdjacentText", "ss", Call, |this, a| insert_adjacent(this, a[0].text(), &a[1]).map(|_| Value::Undefined)),
    Member("SVGElement", "ownerSVGElement", "", Get, |this, _| see(this, owner_svg)),
    Member("HTMLMediaElement", "muted", "", Get, |this, _| dom(|dom| Ok(dom.is_muted(this)?.into()))),
    Member("HTMLMediaElement", "muted", "b", Set, |this, a| dom(|dom| dom.mute(this, a[0].is_true())).map(|()| Value::Undefined)),
    Member("HTMLTemplateElement", "content", "", Get, |this, _| dom(|dom| Ok(dom.element(this)?.content.map_or(Value::Null, Value::Object)))),
    Member("CharacterData", "data", "", Get, |this, _| dom(|dom| Ok(dom.data(this)?.into()))),
    Member("CharacterData", "data", "z", Set, |this, a| set_value(this, a[0].text())),
    Member("CharacterData", "length", "", Get, |this, _| dom(|dom| Ok(dom.data(this)?.encode_utf16().count().into()))),
    Member("CharacterData", "appendData", "s", Call, |this, a| dom(|dom| { let new = dom.data(this)?.to_owned() + a[0].text(); dom.set_data(this, new)?; Ok(Value::Undefined) })),
    Member("CharacterData", "insertData", "us", Call, |this, a| edit(this, a[0].number(), 0.0, a[1].text())),
    Member("CharacterData", "deleteData", "uu", Call, |this, a| edit(this, a[0].number(), a[1].number(), "")),
    Member("CharacterData", "replaceData", "uus", Call, |this, a| edit(this, a[0].number(), a[1].number(), a[2].text())),
    Member("CharacterData", "substringData", "uu", Call, |this, a| part(this, a[0].number(), a[1].number())),
    Member("Text", "splitText", "u", Call, split),
    Member("Text", "wholeText", "", Get, |this, _| whole(this)),
    Member("DocumentType", "name", "", Get, |this, _| doctype(this, 0)),
    Member("DocumentType", "publicId", "", Get, |this, _| doctype(this, 1)),
    Member("DocumentType", "systemId", "", Get, |this, _| doctype(this, 2)),
    Member("Text", "", "S", New, |_, a| dom(|dom| Ok(Value::Object(dom.make(Kind::Text(a[0].text().to_owned()), super::DOCUMENT))))),
    Member("Comment", "", "S", New, |_, a| dom(|dom| Ok(Value::Object(dom.make(Kind::Comment(a[0].text().to_owned()), super::DOCUMENT))))),
    Member("DocumentFragment", "", "", New, |_, _| dom(|dom| Ok(Value::Object(dom.make(Kind::Fragment, super::DOCUMENT))))),
];
fn doctype(this: u32, part: usize) -> Answer {
    dom(|dom| match &dom.node(this)?.kind {
        Kind::Doctype(parts) => Ok(parts[part].as_str().into()),
        _ => super::illegal(),
    })
}
