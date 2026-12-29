//! Every API that the page can call: one row each. The host defines them from `describe`.
use super::nodes::{self, HTML};
use super::value::{Answer, Value};
use super::{
    DOCUMENT, HISTORY, LOCATION, Object, PERFORMANCE, SESSION, WINDOW, address::Address, dom,
    events, host, missing,
};

/// Each interface and its parent.
pub const INTERFACES: [(&str, &str); 45] = [
    ("EventTarget", ""),
    ("Window", "EventTarget"),
    ("Node", "EventTarget"),
    ("Document", "Node"),
    ("HTMLDocument", "Document"),
    ("CharacterData", "Node"),
    ("Text", "CharacterData"),
    ("Element", "Node"),
    ("HTMLElement", "Element"),
    ("HTMLHtmlElement", "HTMLElement"),
    ("HTMLHeadElement", "HTMLElement"),
    ("HTMLTitleElement", "HTMLElement"),
    ("HTMLMetaElement", "HTMLElement"),
    ("HTMLLinkElement", "HTMLElement"),
    ("HTMLScriptElement", "HTMLElement"),
    ("HTMLBodyElement", "HTMLElement"),
    ("HTMLDivElement", "HTMLElement"),
    ("HTMLSpanElement", "HTMLElement"),
    ("HTMLAnchorElement", "HTMLElement"),
    ("HTMLHeadingElement", "HTMLElement"),
    ("HTMLUListElement", "HTMLElement"),
    ("HTMLLIElement", "HTMLElement"),
    // The page only asks whether an element is one. None is.
    ("HTMLIFrameElement", "HTMLElement"),
    ("SVGElement", "Element"),
    ("SVGGraphicsElement", "SVGElement"),
    ("SVGSVGElement", "SVGGraphicsElement"),
    ("SVGGeometryElement", "SVGGraphicsElement"),
    ("SVGRectElement", "SVGGeometryElement"),
    ("CSSStyleDeclaration", ""),
    ("DOMTokenList", ""),
    ("Location", ""),
    ("History", ""),
    ("Storage", ""),
    ("Performance", "EventTarget"),
    ("Event", ""),
    ("UIEvent", "Event"),
    ("MouseEvent", "UIEvent"),
    ("PointerEvent", "MouseEvent"),
    ("MessageEvent", "Event"),
    // The page only asks whether these exist.
    ("CompositionEvent", "UIEvent"),
    ("TextEvent", "UIEvent"),
    ("AnimationEvent", "Event"),
    ("TransitionEvent", "Event"),
    ("MessageChannel", ""),
    ("MessagePort", "EventTarget"),
];

pub fn position(interface: &str) -> u32 {
    let at = INTERFACES.iter().position(|(name, _)| *name == interface);
    at.unwrap_or_default() as u32
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Get,
    Set,
    Call,
    New,
}
type Run = fn(u32, &[Value]) -> Answer;
struct Member(&'static str, &'static str, Kind, Run);

fn text(value: impl Into<String>) -> Answer {
    Ok(Value::Text(value.into()))
}
fn number(value: impl Into<f64>) -> Answer {
    Ok(Value::Number(value.into()))
}
fn object(id: Option<u32>) -> Value {
    id.map_or(Value::Null, Value::Object)
}
fn argument(arguments: &[Value], at: usize) -> Result<String, String> {
    arguments
        .get(at)
        .ok_or("TypeError: an argument is missing")?
        .text()
}
fn node(arguments: &[Value]) -> Result<u32, String> {
    match arguments.first() {
        Some(Value::Object(id)) => Ok(*id),
        _ => Err("TypeError: a node expected".into()),
    }
}

fn node_type(this: u32) -> Result<u32, String> {
    dom(|dom| match dom.objects.get(this as usize) {
        Some(Object::Element(_)) => Ok(1),
        Some(Object::Text(_)) => Ok(3),
        Some(Object::Document(_)) => Ok(9),
        _ => Err("Illegal invocation: a node expected".into()),
    })
}
/// Upper case for an HTML element, as written for another one.
fn tag_name(this: u32) -> Answer {
    dom(|dom| {
        let element = dom.get(this)?;
        text(if element.namespace == HTML {
            element.name.to_ascii_uppercase()
        } else {
            element.name.clone()
        })
    })
}
fn attribute_name(this: u32, arguments: &[Value]) -> Result<String, String> {
    let name = argument(arguments, 0)?;
    let html = dom(|dom| dom.get(this).map(|element| element.namespace == HTML))?;
    Ok(if html {
        name.to_ascii_lowercase()
    } else {
        name
    })
}
fn style(this: u32) -> Answer {
    dom(|dom| {
        if let Some(style) = dom.get(this)?.style {
            return Ok(Value::Object(style));
        }
        let style = dom.add(Object::Style);
        dom.get_mut(this)?.style = Some(style);
        Ok(Value::Object(style))
    })
}
fn root(this: u32) -> Answer {
    dom(|dom| Ok(object(dom.ancestors(this).last().copied())))
}
fn navigate(arguments: &[Value], replace: bool) -> Answer {
    let state = match arguments.first() {
        Some(Value::Held(value)) => Value::Held(host(|host| host.copy(*value))?),
        other => other.cloned().unwrap_or(Value::Undefined),
    };
    let to = match arguments.get(2) {
        None | Some(Value::Undefined | Value::Null) => None,
        Some(address) => Some(address.text()?),
    };
    dom(|dom| {
        if let Some(to) = to {
            let to = Address::parse(&to, Some(&dom.address))?;
            if to.origin != dom.address.origin {
                return Err("SecurityError: the address has another origin".into());
            }
            dom.address = to;
        }
        dom.state = Some(state);
        dom.entries += u32::from(!replace);
        Ok(Value::Undefined)
    })
}
fn part(part: fn(&Address) -> &str) -> Answer {
    dom(|dom| text(part(&dom.address)))
}
fn channel() -> Answer {
    dom(|dom| {
        let first = dom.objects.len() as u32;
        dom.add(Object::Port(first + 1));
        dom.add(Object::Port(first));
        Ok(Value::Object(dom.add(Object::Channel([first, first + 1]))))
    })
}
fn port(this: u32, at: usize) -> Answer {
    dom(|dom| match dom.objects.get(this as usize) {
        Some(Object::Channel(ports)) => Ok(Value::Object(ports[at])),
        _ => Err("Illegal invocation: a channel expected".into()),
    })
}
fn post(this: u32, arguments: &[Value]) -> Answer {
    if arguments != [Value::Null] {
        return missing("message with data");
    }
    dom(|dom| match dom.objects.get(this as usize) {
        Some(Object::Port(other)) => {
            dom.tasks.push_back(*other);
            Ok(Value::Undefined)
        }
        _ => Err("Illegal invocation: a port expected".into()),
    })
}
fn event(this: u32, read: fn(&events::Event) -> Value) -> Answer {
    dom(|dom| match dom.objects.get(this as usize) {
        Some(Object::Event(event)) => Ok(read(event)),
        _ => Err("Illegal invocation: an event expected".into()),
    })
}
fn cancel(this: u32) -> Answer {
    dom(|dom| match dom.objects.get_mut(this as usize) {
        Some(Object::Event(event)) => {
            event.canceled |= event.cancelable;
            Ok(Value::Undefined)
        }
        _ => Err("Illegal invocation: an event expected".into()),
    })
}
/// `element.click()` has no pointer: every position, button and key is zero or false.
const ZERO: Run = |_, _| number(0);
const FALSE: Run = |_, _| Ok(Value::Bool(false));

use Kind::{Call, Get, New, Set};

#[rustfmt::skip]
const MEMBERS: &[Member] = &[
    Member("EventTarget", "addEventListener", Call, events::add),
    Member("EventTarget", "removeEventListener", Call, events::remove),
    Member("Window", "window", Get, |_, _| Ok(Value::Object(WINDOW))),
    Member("Window", "document", Get, |_, _| Ok(Value::Object(DOCUMENT))),
    Member("Window", "location", Get, |_, _| Ok(Value::Object(LOCATION))),
    Member("Window", "history", Get, |_, _| Ok(Value::Object(HISTORY))),
    Member("Window", "sessionStorage", Get, |_, _| Ok(Value::Object(SESSION))),
    Member("Window", "performance", Get, |_, _| Ok(Value::Object(PERFORMANCE))),
    Member("Window", "event", Get, |_, _| Ok(dom(|dom| dom.event.map_or(Value::Undefined, Value::Object)))),
    // React keeps these functions when it loads. The screen never calls them.
    Member("Window", "setTimeout", Call, |_, _| missing("setTimeout")),
    Member("Window", "clearTimeout", Call, |_, _| missing("clearTimeout")),
    Member("Window", "reportError", Call, |_, _| missing("reportError")),
    Member("Document", "createElement", Call, |_, a| Ok(Value::Object(nodes::create(HTML, &argument(a, 0)?.to_ascii_lowercase())?))),
    Member("Document", "createElementNS", Call, |_, a| Ok(Value::Object(nodes::create(&argument(a, 0)?, &argument(a, 1)?)?))),
    Member("Document", "createTextNode", Call, |_, a| { let data = argument(a, 0)?; Ok(Value::Object(dom(|dom| dom.text(data)))) }),
    Member("Document", "getElementById", Call, |_, a| {
        let id = argument(a, 0)?;
        Ok(object(dom(|dom| dom.find(|e| !id.is_empty() && e.attribute("id") == Some(&id)))))
    }),
    // Nothing on this screen takes the focus.
    Member("Document", "activeElement", Get, |_, _| Ok(object(dom(|dom| dom.find(|e| e.name == "body"))))),
    Member("Document", "defaultView", Get, |_, _| Ok(Value::Object(WINDOW))),
    // The router only asks whether this is a function.
    Member("Document", "startViewTransition", Call, |_, _| missing("Document.startViewTransition")),
    Member("Document", "oninput", Get, |this, _| Ok(events::handler(this, "input"))),
    Member("Document", "oninput", Set, |this, a| events::set_handler(this, "input", a.first())),
    Member("Node", "nodeType", Get, |this, _| number(node_type(this)?)),
    Member("Node", "nodeName", Get, |this, _| match node_type(this)? { 1 => tag_name(this), 3 => text("#text"), _ => text("#document") }),
    Member("Node", "ownerDocument", Get, |this, _| Ok(if node_type(this)? == 9 { Value::Null } else { Value::Object(DOCUMENT) })),
    Member("Node", "firstChild", Get, |this, _| Ok(object(dom(|dom| dom.children(this).first().copied())))),
    Member("Node", "getRootNode", Call, |this, _| root(this)),
    Member("Node", "appendChild", Call, |this, a| { let child = node(a)?; dom(|dom| dom.append(this, child))?; Ok(Value::Object(child)) }),
    Member("Node", "removeChild", Call, |this, a| { let child = node(a)?; dom(|dom| dom.remove(this, child))?; Ok(Value::Object(child)) }),
    Member("Node", "textContent", Set, |this, a| {
        if node_type(this)? != 1 { return missing("Node.textContent of a node that is no element"); }
        let data = match a.first() { None | Some(Value::Null) => String::new(), Some(value) => value.text()? };
        dom(|dom| dom.replace_children(this, data))?;
        Ok(Value::Undefined)
    }),
    Member("Element", "tagName", Get, |this, _| tag_name(this)),
    Member("Element", "localName", Get, |this, _| dom(|dom| text(dom.get(this)?.name.clone()))),
    Member("Element", "namespaceURI", Get, |this, _| dom(|dom| text(dom.get(this)?.namespace))),
    Member("Element", "hasAttribute", Call, |this, a| {
        let name = attribute_name(this, a)?;
        dom(|dom| Ok(Value::Bool(dom.get(this)?.attribute(&name).is_some())))
    }),
    Member("Element", "setAttribute", Call, |this, a| {
        let (name, value) = (attribute_name(this, a)?, argument(a, 1)?);
        dom(|dom| {
            let attributes = &mut dom.get_mut(this)?.attributes;
            match attributes.iter_mut().find(|(other, _)| *other == name) {
                Some((_, old)) => *old = value,
                None => attributes.push((name, value)),
            }
            Ok(Value::Undefined)
        })
    }),
    Member("HTMLElement", "contentEditable", Get, |this, _| {
        dom(|dom| match dom.get(this)?.attribute("contenteditable") {
            None => text("inherit"),
            Some(_) => missing("the contenteditable attribute"),
        })
    }),
    Member("HTMLElement", "style", Get, |this, _| style(this)),
    // The page only asks whether a style has these. Reading one is not built.
    Member("CSSStyleDeclaration", "animation", Get, |_, _| missing("CSSStyleDeclaration.animation")),
    Member("CSSStyleDeclaration", "transition", Get, |_, _| missing("CSSStyleDeclaration.transition")),
    Member("HTMLElement", "onclick", Get, |this, _| Ok(events::handler(this, "click"))),
    Member("HTMLElement", "onclick", Set, |this, a| events::set_handler(this, "click", a.first())),
    Member("HTMLLinkElement", "relList", Get, |_, _| Ok(Value::Object(dom(|dom| dom.add(Object::Relations))))),
    // What a browser can load ahead. The page asks for `modulepreload`.
    Member("DOMTokenList", "supports", Call, |_, a| match argument(a, 0)?.as_str() { "modulepreload" => Ok(Value::Bool(true)), other => missing(&format!("link relation {other}")) }),
    Member("Location", "origin", Get, |_, _| part(|a| &a.origin)),
    Member("Location", "pathname", Get, |_, _| part(|a| &a.path)),
    Member("Location", "search", Get, |_, _| part(|a| &a.search)),
    Member("Location", "hash", Get, |_, _| part(|a| &a.hash)),
    Member("History", "state", Get, |_, _| Ok(dom(|dom| dom.state.clone().unwrap_or(Value::Null)))),
    Member("History", "replaceState", Call, |_, a| navigate(a, true)),
    Member("History", "pushState", Call, |_, a| navigate(a, false)),
    Member("Storage", "getItem", Call, |_, a| { let key = argument(a, 0)?; Ok(dom(|dom| dom.session.get(&key).cloned().map_or(Value::Null, Value::Text))) }),
    // The clock of a run stands still, as in the document worker.
    Member("Performance", "now", Call, ZERO),
    Member("MessageChannel", "", New, |_, _| channel()),
    Member("MessageChannel", "port1", Get, |this, _| port(this, 0)),
    Member("MessageChannel", "port2", Get, |this, _| port(this, 1)),
    Member("MessagePort", "onmessage", Set, |this, a| events::set_handler(this, "message", a.first())),
    Member("MessagePort", "postMessage", Call, post),
    Member("Event", "target", Get, |this, _| event(this, |e| Value::Object(e.target))),
    Member("Event", "eventPhase", Get, |this, _| event(this, |e| Value::Number(e.phase.into()))),
    Member("Event", "bubbles", Get, |this, _| event(this, |e| Value::Bool(e.name == "click"))),
    Member("Event", "cancelable", Get, |this, _| event(this, |e| Value::Bool(e.cancelable))),
    Member("Event", "defaultPrevented", Get, |this, _| event(this, |e| Value::Bool(e.canceled))),
    Member("Event", "isTrusted", Get, FALSE),
    Member("Event", "timeStamp", Get, ZERO),
    Member("Event", "preventDefault", Call, |this, _| cancel(this)),
    Member("UIEvent", "view", Get, |_, _| Ok(Value::Object(WINDOW))),
    Member("UIEvent", "detail", Get, ZERO),
    Member("MouseEvent", "relatedTarget", Get, |_, _| Ok(Value::Null)),
    Member("MouseEvent", "screenX", Get, ZERO),
    Member("MouseEvent", "screenY", Get, ZERO),
    Member("MouseEvent", "clientX", Get, ZERO),
    Member("MouseEvent", "clientY", Get, ZERO),
    Member("MouseEvent", "pageX", Get, ZERO),
    Member("MouseEvent", "pageY", Get, ZERO),
    Member("MouseEvent", "movementX", Get, ZERO),
    Member("MouseEvent", "movementY", Get, ZERO),
    Member("MouseEvent", "button", Get, ZERO),
    Member("MouseEvent", "buttons", Get, ZERO),
    Member("MouseEvent", "ctrlKey", Get, FALSE),
    Member("MouseEvent", "shiftKey", Get, FALSE),
    Member("MouseEvent", "altKey", Get, FALSE),
    Member("MouseEvent", "metaKey", Get, FALSE),
];

/// Names that a web page finds, by interface, from the declarations of TypeScript's DOM library.
/// `rust-dom names` writes the file.
pub const NAMES: &str = include_str!("names.txt");

/// Globals that the page gets from its JavaScript engine or from Node.
const GIVEN: [&str; 4] = ["AbortController", "Request", "URL", "queueMicrotask"];

/// One line for each thing that the host defines:
/// `I name parent`, `M interface member kind`, and `G name` for a global that is not built.
pub fn describe() -> String {
    let mut lines = Vec::new();
    for (name, parent) in INTERFACES {
        lines.push(format!("I {name} {parent}"));
    }
    for Member(interface, name, kind, _) in MEMBERS {
        let kind = match kind {
            Get => "get",
            Set => "set",
            Call => "call",
            New => "new",
        };
        lines.push(format!("M {interface} {kind} {name}"));
    }
    let built = |name: &str| {
        GIVEN.contains(&name)
            || INTERFACES.iter().any(|(other, _)| *other == name)
            || MEMBERS
                .iter()
                .any(|m| matches!(m.0, "Window" | "EventTarget") && m.1 == name)
    };
    let globals = names("globals").chain(names("Window"));
    lines.extend(
        globals
            .filter(|n| !built(n))
            .map(|name| format!("G {name}")),
    );
    lines.join("\n")
}

pub fn invoke(member: usize, this: u32, arguments: &[Value]) -> Answer {
    dom(|dom| dom.calls_in += 1);
    let Member(interface, name, _, run) = MEMBERS.get(member).ok_or("no such member")?;
    // Getters of an event or an address read no `this`, so check it here for all.
    if !inherits(dom(|dom| dom.interface(this)), interface) {
        return Err(format!(
            "TypeError: Illegal invocation of {interface}.{name}"
        ));
    }
    run(this, arguments)
}

fn parents(interface: &str) -> impl Iterator<Item = &'static str> {
    let find = |name: &str| INTERFACES.iter().find(|(other, _)| *other == name);
    std::iter::successors(find(interface), move |(_, parent)| find(parent)).map(|(name, _)| *name)
}
fn inherits(interface: &str, parent: &str) -> bool {
    // A channel exists only after its constructor ran, which has no object yet.
    parent == "MessageChannel" || parents(interface).any(|name| name == parent)
}
fn names(interface: &str) -> impl Iterator<Item = &'static str> {
    let line = NAMES.lines().find_map(|line| {
        let (name, names) = line.split_once(": ")?;
        (name == interface).then_some(names)
    });
    line.unwrap_or_default()
        .split(' ')
        .filter(|name| !name.is_empty())
}

/// The page read a name that no member has. A name of the platform is an API that this trial
/// lacks. Any other name is undefined, as in a browser. For `name in object` the host does not
/// know the object, so a name of any interface below the given one counts.
pub fn absent(interface: usize, name: &str, below: bool) -> Answer {
    dom(|dom| dom.calls_in += 1);
    let interface = INTERFACES.get(interface).ok_or("no such interface")?.0;
    let has = |interface: &str| names(interface).any(|other| other == name);
    let mut all = INTERFACES.iter().map(|(interface, _)| *interface);
    let found = if below {
        all.find(|other| inherits(other, interface) && has(other))
    } else {
        parents(interface).find(|parent| has(parent))
    };
    match found {
        Some(parent) => missing(&format!("{parent}.{name}")),
        None => Ok(Value::Undefined),
    }
}
