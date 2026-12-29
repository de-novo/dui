//! Every API that the page can call: one row each. The host defines them from `describe`.
use super::nodes::{self, HTML};
use super::value::{Answer, Value};
use super::{
    DOCUMENT, Dom, HISTORY, LOCATION, NAVIGATOR, Object, PERFORMANCE, SESSION, WINDOW,
    address::Address, dom, events, host, missing, style, tasks,
};

/// Each interface and its parent.
pub const INTERFACES: &[(&str, &str)] = &[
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
    ("SVGPathElement", "SVGGeometryElement"),
    ("SVGCircleElement", "SVGGeometryElement"),
    ("SVGPolylineElement", "SVGGeometryElement"),
    ("SVGLineElement", "SVGGeometryElement"),
    ("SVGGElement", "SVGGraphicsElement"),
    ("SVGTitleElement", "SVGElement"),
    ("HTMLStyleElement", "HTMLElement"),
    ("HTMLParagraphElement", "HTMLElement"),
    ("HTMLImageElement", "HTMLElement"),
    ("HTMLButtonElement", "HTMLElement"),
    ("HTMLInputElement", "HTMLElement"),
    ("HTMLSelectElement", "HTMLElement"),
    ("HTMLOptionElement", "HTMLElement"),
    ("HTMLTableElement", "HTMLElement"),
    ("HTMLTableSectionElement", "HTMLElement"),
    ("HTMLTableRowElement", "HTMLElement"),
    ("HTMLTableCellElement", "HTMLElement"),
    // A constructor for the images above.
    ("Image", "HTMLImageElement"),
    ("DocumentFragment", "Node"),
    ("HTMLCollection", ""),
    ("MediaQueryList", "EventTarget"),
    ("DOMRect", ""),
    ("ResizeObserver", ""),
    ("Navigator", ""),
    ("CSS", ""),
    // The pages ask whether values are of these. None is.
    ("FileList", ""),
    ("XMLHttpRequest", "EventTarget"),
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
        Some(Object::Fragment(_)) => Ok(11),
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
        // The page gets the same object each time.
        if let Some(style) = dom.get(this)?.style {
            return Ok(Value::Object(style));
        }
        let style = dom.add(Object::Style(this));
        dom.get_mut(this)?.style = Some(style);
        Ok(Value::Object(style))
    })
}
fn made(object: Object) -> Answer {
    Ok(Value::Object(dom(|dom| dom.add(object))))
}
fn set_attribute(this: u32, name: &str, value: String) -> Answer {
    dom(|dom| {
        let element = dom.get_mut(this)?;
        if name == "style" {
            return missing("a style attribute as text");
        }
        element.set(name, value);
        // The page has no network. An image that the build has would need a decoder.
        if element.name == "img" && name == "src" {
            dom.tasks.push_back(tasks::Task::Image(this));
        }
        Ok(Value::Undefined)
    })
}
/// Sets an attribute that is there or not.
fn flag(this: u32, name: &str, arguments: &[Value]) -> Answer {
    if arguments.first().is_some_and(Value::truthy) {
        return set_attribute(this, name, String::new());
    }
    dom(|dom| {
        let attributes = &mut dom.get_mut(this)?.attributes;
        attributes.retain(|(other, _)| other != name);
        Ok(Value::Undefined)
    })
}
/// The page read a size that no layout has answered. The report marks the element.
fn unresolved(this: u32, api: &'static str) -> Result<(), String> {
    dom(|dom| {
        let reads = &mut dom.get_mut(this)?.reads;
        if !reads.contains(&api) {
            reads.push(api);
        }
        Ok(())
    })
}
fn change_classes(this: u32, arguments: &[Value], add: bool) -> Answer {
    dom(|dom| {
        let (element, mut classes) = dom.classes(this)?;
        for class in arguments {
            let class = class.text()?;
            if class.is_empty() || class.contains(|c: char| c.is_ascii_whitespace()) {
                return Err(
                    "InvalidCharacterError: a class cannot be empty or have a space".into(),
                );
            }
            classes.retain(|other| add || *other != class);
            if add && !classes.contains(&class) {
                classes.push(class);
            }
        }
        let element = dom.get_mut(element)?;
        if element.attribute("class").is_some() || !classes.is_empty() {
            element.set("class", classes.join(" "));
        }
        Ok(Value::Undefined)
    })
}
fn form(this: u32) -> Answer {
    dom(|dom| {
        if dom.get(this)?.attribute("form").is_some() {
            return missing("form attribute");
        }
        let mut all = dom.ancestors(this).into_iter();
        Ok(object(all.find(|id| {
            dom.get(*id).is_ok_and(|element| element.name == "form")
        })))
    })
}
impl Dom {
    /// The element of a class list and its classes.
    fn classes(&self, this: u32) -> Result<(u32, Vec<String>), String> {
        match self.objects.get(this as usize) {
            Some(Object::Classes(element)) => {
                let classes = self.get(*element)?.classes();
                Ok((*element, classes.into_iter().map(str::to_owned).collect()))
            }
            _ => missing("this list of tokens"),
        }
    }
    fn collection(&self, this: u32) -> Result<Vec<u32>, String> {
        match self.objects.get(this as usize) {
            Some(Object::Collection(root, tag)) => {
                let mut all = self.below(*root);
                all.retain(|id| self.get(*id).is_ok_and(|element| element.name == *tag));
                Ok(all)
            }
            _ => Err("Illegal invocation: a collection expected".into()),
        }
    }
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
            let other = *other;
            dom.tasks.push_back(tasks::Task::Message(other));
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
    Member("Window", "self", Get, |_, _| Ok(Value::Object(WINDOW))),
    Member("Window", "origin", Get, |_, _| part(|a| &a.origin)),
    Member("Window", "navigator", Get, |_, _| Ok(Value::Object(NAVIGATOR))),
    Member("Window", "CSS", Get, |_, _| made(Object::Css)),
    Member("Window", "setTimeout", Call, |_, a| tasks::timer(a, false)),
    Member("Window", "setInterval", Call, |_, a| tasks::timer(a, true)),
    Member("Window", "requestAnimationFrame", Call, |_, a| tasks::frame(a)),
    Member("Window", "clearTimeout", Call, |_, a| tasks::clear(a)),
    Member("Window", "clearInterval", Call, |_, a| tasks::clear(a)),
    Member("Window", "cancelAnimationFrame", Call, |_, a| tasks::clear(a)),
    Member("Window", "matchMedia", Call, |_, a| made(Object::Media(style::media(&argument(a, 0)?)?))),
    Member("Window", "getComputedStyle", Call, |_, a| made(Object::Computed(node(a)?))),
    // No layout is known, so nothing is scrolled and the start is where the page already is.
    Member("Window", "scrollTo", Call, |_, a| match a.first() {
        Some(Value::Held(to)) => {
            let zero = |name| {
                let to = host(|host| host.property(*to, name))??;
                (to == Value::Number(0.0)).then_some(()).map_or_else(|| missing("scrolling"), Ok)
            };
            zero("top")?;
            zero("left")?;
            Ok(Value::Undefined)
        }
        _ => missing("scrolling"),
    }),
    // The pages keep these functions or ask whether they exist. They never call them.
    Member("Window", "postMessage", Call, |_, _| missing("Window.postMessage")),
    Member("Window", "fetch", Call, |_, _| missing("Window.fetch")),
    Member("Document", "createElement", Call, |_, a| Ok(Value::Object(nodes::create(HTML, &argument(a, 0)?.to_ascii_lowercase())?))),
    Member("Document", "createElementNS", Call, |_, a| Ok(Value::Object(nodes::create(&argument(a, 0)?, &argument(a, 1)?)?))),
    Member("Document", "createTextNode", Call, |_, a| { let data = argument(a, 0)?; Ok(Value::Object(dom(|dom| dom.text(data)))) }),
    Member("Document", "getElementById", Call, |_, a| {
        let id = argument(a, 0)?;
        Ok(object(dom(|dom| dom.find(|e| !id.is_empty() && e.attribute("id") == Some(&id)))))
    }),
    Member("Document", "documentElement", Get, |_, _| Ok(object(dom(|dom| dom.find(|e| e.name == "html"))))),
    Member("Document", "head", Get, |_, _| Ok(object(dom(|dom| dom.find(|e| e.name == "head"))))),
    Member("Document", "body", Get, |_, _| Ok(object(dom(|dom| dom.find(|e| e.name == "body"))))),
    // The state declares no cookie.
    Member("Document", "cookie", Get, |_, _| text("")),
    Member("Document", "querySelector", Call, |_, a| {
        let text = argument(a, 0)?;
        dom(|dom| dom.select(&dom.below(DOCUMENT), &text).map(object))
    }),
    Member("Document", "getElementsByTagName", Call, |_, a| match argument(a, 0)?.as_str() {
        "link" => made(Object::Collection(DOCUMENT, "link")),
        other => missing(&format!("Document.getElementsByTagName of {other}")),
    }),
    Member("DocumentFragment", "", New, |_, _| made(Object::Fragment(Vec::new()))),
    Member("HTMLCollection", "length", Get, |this, _| number(dom(|dom| dom.collection(this))?.len() as u32)),
    // Nothing on these screens takes the focus.
    Member("Document", "activeElement", Get, |_, _| Ok(object(dom(|dom| dom.find(|e| e.name == "body"))))),
    Member("Document", "defaultView", Get, |_, _| Ok(Value::Object(WINDOW))),
    // The router only asks whether this is a function.
    Member("Document", "startViewTransition", Call, |_, _| missing("Document.startViewTransition")),
    Member("Document", "oninput", Get, |this, _| Ok(events::handler(this, "input"))),
    Member("Document", "oninput", Set, |this, a| events::set_handler(this, "input", a.first())),
    Member("Node", "nodeType", Get, |this, _| number(node_type(this)?)),
    Member("Node", "nodeName", Get, |this, _| match node_type(this)? { 1 => tag_name(this), 3 => text("#text"), 11 => text("#document-fragment"), _ => text("#document") }),
    Member("Node", "ownerDocument", Get, |this, _| Ok(if node_type(this)? == 9 { Value::Null } else { Value::Object(DOCUMENT) })),
    Member("Node", "firstChild", Get, |this, _| Ok(object(dom(|dom| dom.children(this).first().copied())))),
    Member("Node", "getRootNode", Call, |this, _| root(this)),
    Member("Node", "appendChild", Call, |this, a| { let child = node(a)?; dom(|dom| dom.append(this, child))?; Ok(Value::Object(child)) }),
    Member("Node", "removeChild", Call, |this, a| { let child = node(a)?; dom(|dom| dom.remove(this, child))?; Ok(Value::Object(child)) }),
    Member("Node", "textContent", Get, |this, _| if node_type(this)? == 9 { Ok(Value::Null) } else { text(dom(|dom| dom.text_content(this))) }),
    Member("Node", "textContent", Set, |this, a| {
        if ![1, 11].contains(&node_type(this)?) { return missing("Node.textContent of a node that is no element"); }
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
    Member("Element", "setAttribute", Call, |this, a| set_attribute(this, &attribute_name(this, a)?, argument(a, 1)?)),
    Member("Element", "getAttribute", Call, |this, a| {
        let name = attribute_name(this, a)?;
        dom(|dom| Ok(dom.get(this)?.attribute(&name).map_or(Value::Null, |value| Value::Text(value.into()))))
    }),
    Member("Element", "removeAttribute", Call, |this, a| {
        let name = attribute_name(this, a)?;
        if name == "style" { return missing("removing a style attribute"); }
        dom(|dom| { dom.get_mut(this)?.attributes.retain(|(other, _)| *other != name); Ok(Value::Undefined) })
    }),
    Member("Element", "closest", Call, |this, a| {
        let text = argument(a, 0)?;
        dom(|dom| {
            let mut all = dom.ancestors(this);
            all.retain(|id| dom.get(*id).is_ok());
            dom.select(&all, &text).map(object)
        })
    }),
    Member("Element", "classList", Get, |this, _| made(Object::Classes(this))),
    Member("Element", "getBoundingClientRect", Call, |this, _| { unresolved(this, "getBoundingClientRect")?; made(Object::Box) }),
    Member("Element", "innerHTML", Get, |this, _| {
        if dom(|dom| dom.children(this).is_empty()) { text("") } else { missing("Element.innerHTML of an element with content") }
    }),
    Member("Element", "innerHTML", Set, |this, a| {
        let data = argument(a, 0)?;
        if dom(|dom| dom.get(this).map(|element| element.name != "style"))? { return missing("Element.innerHTML with markup"); }
        dom(|dom| dom.replace_children(this, data))?;
        Ok(Value::Undefined)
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
    Member("CSSStyleDeclaration", "setProperty", Call, style::set_property),
    Member("HTMLElement", "onclick", Get, |this, _| Ok(events::handler(this, "click"))),
    Member("HTMLElement", "onclick", Set, |this, a| events::set_handler(this, "click", a.first())),
    Member("HTMLLinkElement", "relList", Get, |_, _| Ok(Value::Object(dom(|dom| dom.add(Object::Relations))))),
    // What a browser can load ahead. The page asks for `modulepreload`.
    Member("DOMTokenList", "supports", Call, |_, a| match argument(a, 0)?.as_str() { "modulepreload" => Ok(Value::Bool(true)), other => missing(&format!("link relation {other}")) }),
    Member("DOMTokenList", "length", Get, |this, _| number(dom(|dom| dom.classes(this))?.1.len() as u32)),
    Member("DOMTokenList", "add", Call, |this, a| change_classes(this, a, true)),
    Member("DOMTokenList", "remove", Call, |this, a| change_classes(this, a, false)),
    Member("DOMTokenList", "forEach", Call, |this, a| {
        let Some(Value::Held(function)) = a.first() else { return missing("forEach without a function"); };
        for class in dom(|dom| dom.classes(this))?.1 {
            host(|host| host.call(*function, None, &[Value::Text(class.clone())]))?;
        }
        Ok(Value::Undefined)
    }),
    Member("HTMLLinkElement", "rel", Set, |this, a| set_attribute(this, "rel", argument(a, 0)?)),
    Member("HTMLLinkElement", "as", Set, |this, a| set_attribute(this, "as", argument(a, 0)?)),
    Member("HTMLLinkElement", "crossOrigin", Set, |this, a| set_attribute(this, "crossorigin", argument(a, 0)?)),
    Member("HTMLLinkElement", "href", Set, |this, a| set_attribute(this, "href", argument(a, 0)?)),
    Member("HTMLStyleElement", "type", Set, |this, a| set_attribute(this, "type", argument(a, 0)?)),
    Member("Image", "", New, |_, _| Ok(Value::Object(nodes::create(HTML, "img")?))),
    Member("HTMLImageElement", "src", Get, |this, _| dom(|dom| match dom.get(this)?.attribute("src") {
        None | Some("") => text(""),
        Some(src) => text(Address::parse(src, Some(&dom.address))?.href()),
    })),
    Member("HTMLImageElement", "src", Set, |this, a| set_attribute(this, "src", argument(a, 0)?)),
    Member("HTMLImageElement", "complete", Get, |this, _| dom(|dom| {
        let waits = dom.tasks.iter().any(|task| matches!(task, tasks::Task::Image(image) if *image == this));
        Ok(Value::Bool(!waits))
    })),
    Member("HTMLButtonElement", "form", Get, |this, _| form(this)),
    Member("HTMLSelectElement", "options", Get, |this, _| made(Object::Collection(this, "option"))),
    Member("HTMLSelectElement", "multiple", Set, |this, a| flag(this, "multiple", a)),
    // The page keeps the setter. It never calls it on this screen.
    Member("HTMLSelectElement", "value", Get, |_, _| missing("HTMLSelectElement.value")),
    Member("HTMLSelectElement", "value", Set, |_, _| missing("HTMLSelectElement.value to write")),
    Member("HTMLInputElement", "type", Get, |this, _| dom(|dom| match dom.get(this)?.attribute("type") {
        None => text("text"),
        Some(kind @ ("text" | "checkbox")) => text(kind),
        Some(kind) => missing(&format!("input of type {kind}")),
    })),
    Member("HTMLInputElement", "type", Set, |this, a| set_attribute(this, "type", argument(a, 0)?)),
    Member("HTMLInputElement", "defaultValue", Set, |this, a| set_attribute(this, "value", argument(a, 0)?)),
    Member("HTMLInputElement", "value", Get, |this, _| dom(|dom| {
        let input = dom.get(this)?;
        let checkbox = input.attribute("type") == Some("checkbox");
        text(input.value.as_deref().or(input.attribute("value")).unwrap_or(if checkbox { "on" } else { "" }))
    })),
    Member("HTMLInputElement", "defaultChecked", Set, |this, a| flag(this, "checked", a)),
    Member("HTMLInputElement", "checked", Get, |this, _| dom(|dom| {
        let input = dom.get(this)?;
        Ok(Value::Bool(input.checked.unwrap_or(input.attribute("checked").is_some())))
    })),
    Member("HTMLInputElement", "checked", Set, |this, a| {
        let checked = a.first().is_some_and(Value::truthy);
        dom(|dom| { dom.get_mut(this)?.checked = Some(checked); Ok(Value::Undefined) })
    }),
    Member("MediaQueryList", "matches", Get, |this, _| dom(|dom| match dom.objects.get(this as usize) {
        Some(Object::Media(matches)) => Ok(Value::Bool(*matches)),
        _ => Err("Illegal invocation: a media query expected".into()),
    })),
    Member("ResizeObserver", "", New, |_, _| made(Object::Observer)),
    Member("ResizeObserver", "observe", Call, |_, a| { unresolved(node(a)?, "ResizeObserver")?; Ok(Value::Undefined) }),
    Member("ResizeObserver", "disconnect", Call, |_, _| Ok(Value::Undefined)),
    // The HTML standard fixes the first. The second names what runs the page.
    Member("Navigator", "product", Get, |_, _| text("Gecko")),
    Member("Navigator", "userAgent", Get, |_, _| text("Mozilla/5.0 (dui Rust DOM trial)")),
    // The page asks for view transitions, which this trial does not have.
    Member("CSS", "supports", Call, |_, a| match argument(a, 0)?.as_str() {
        "selector(:active-view-transition-type(a)" => Ok(Value::Bool(false)),
        other => missing(&format!("CSS.supports of {other}")),
    }),
    Member("Location", "href", Get, |_, _| dom(|dom| text(dom.address.href()))),
    Member("Location", "origin", Get, |_, _| part(|a| &a.origin)),
    Member("Location", "pathname", Get, |_, _| part(|a| &a.path)),
    Member("Location", "search", Get, |_, _| part(|a| &a.search)),
    Member("Location", "hash", Get, |_, _| part(|a| &a.hash)),
    Member("History", "state", Get, |_, _| Ok(dom(|dom| dom.state.clone().unwrap_or(Value::Null)))),
    // It would change only the scroll position of a later visit.
    Member("History", "scrollRestoration", Set, |_, _| Ok(Value::Undefined)),
    Member("History", "replaceState", Call, |_, a| navigate(a, true)),
    Member("History", "pushState", Call, |_, a| navigate(a, false)),
    Member("Storage", "getItem", Call, |_, a| { let key = argument(a, 0)?; Ok(dom(|dom| dom.session.get(&key).cloned().map_or(Value::Null, Value::Text))) }),
    Member("Performance", "now", Call, |_, _| number(super::now())),
    Member("MessageChannel", "", New, |_, _| channel()),
    Member("MessageChannel", "port1", Get, |this, _| port(this, 0)),
    Member("MessageChannel", "port2", Get, |this, _| port(this, 1)),
    Member("MessagePort", "onmessage", Set, |this, a| events::set_handler(this, "message", a.first())),
    Member("MessagePort", "postMessage", Call, post),
    Member("Event", "type", Get, |this, _| event(this, |e| Value::Text(e.name.into()))),
    Member("Event", "target", Get, |this, _| event(this, |e| Value::Object(e.target))),
    Member("Event", "eventPhase", Get, |this, _| event(this, |e| Value::Number(e.phase.into()))),
    Member("Event", "bubbles", Get, |this, _| event(this, |e| Value::Bool(e.bubbles))),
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
const GIVEN: &[&str] = &[
    "AbortController",
    "Blob",
    "FormData",
    "Headers",
    "ReadableStream",
    "Request",
    "Response",
    "TextEncoder",
    "URL",
    "URLSearchParams",
    "queueMicrotask",
    "reportError",
];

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
    // An object exists only after its constructor ran, which has no object yet.
    [
        "MessageChannel",
        "Image",
        "DocumentFragment",
        "ResizeObserver",
    ]
    .contains(&parent)
        || parents(interface).any(|name| name == parent)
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

/// The page read a name that no member has, of an object if there is a handle. A name of the
/// platform is an API that this trial lacks. Any other name is undefined, as in a browser.
pub fn absent(interface: usize, handle: Option<u32>, name: &str) -> Answer {
    dom(|dom| dom.calls_in += 1);
    let interface = INTERFACES.get(interface).ok_or("no such interface")?.0;
    let known = |name: &str| parents(interface).find(|parent| names(parent).any(|n| n == name));
    if let Some(this) = handle {
        let kind = dom(|dom| match dom.objects.get(this as usize) {
            Some(Object::Style(_)) => 1,
            Some(Object::Computed(_)) => 2,
            Some(Object::Collection(..)) => 3,
            Some(Object::Box) => 4,
            _ => 0,
        });
        match (kind, known(name)) {
            (1, Some(_)) => return style::read(this, name),
            (2, _) if name == "animationName" => return style::animation_name(this),
            (3, None) if name.bytes().all(|b| b.is_ascii_digit()) => {
                let at: usize = name.parse().map_err(|_| "an index expected")?;
                let found = dom(|dom| dom.collection(this))?;
                return Ok(found
                    .get(at)
                    .map_or(Value::Undefined, |id| Value::Object(*id)));
            }
            (4, _) if BOX.contains(&name) => return Ok(Value::Number(f64::NAN)),
            _ => {}
        }
    }
    known(name).map_or(Ok(Value::Undefined), |parent| {
        missing(&format!("{parent}.{name}"))
    })
}
const BOX: [&str; 8] = [
    "x", "y", "width", "height", "top", "right", "bottom", "left",
];

/// The page asked for `name in object`. The host does not know the object, so a name of any
/// interface below the given one counts.
pub fn exists(interface: usize, name: &str) -> Answer {
    dom(|dom| dom.calls_in += 1);
    let interface = INTERFACES.get(interface).ok_or("no such interface")?.0;
    let mut all = INTERFACES.iter().map(|(interface, _)| *interface);
    match all.find(|other| inherits(other, interface) && names(other).any(|own| own == name)) {
        Some(parent) => missing(&format!("{parent}.{name}")),
        None => Ok(Value::Undefined),
    }
}

/// The page wrote a name that has no setter here. True if the DOM took the value. Otherwise the name
/// is the page's own, and the host keeps it on the object.
pub fn assign(this: u32, name: &str, value: &Value) -> Answer {
    dom(|dom| dom.calls_in += 1);
    let interface = dom(|dom| dom.interface(this));
    let Some(parent) = parents(interface).find(|parent| names(parent).any(|own| own == name))
    else {
        return Ok(Value::Bool(false));
    };
    if dom(|dom| matches!(dom.objects.get(this as usize), Some(Object::Style(_)))) {
        style::write(this, name, value)?;
        return Ok(Value::Bool(true));
    }
    missing(&format!("{parent}.{name} to write"))
}
