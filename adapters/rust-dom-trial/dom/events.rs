//! Listeners and the order in which an event reaches them.
use super::value::{Answer, Callback, Value};
use super::{DOCUMENT, Object, WINDOW, dom, host, missing};

#[derive(Clone, PartialEq)]
pub struct Listener {
    pub event: String,
    pub function: Callback,
    pub capture: bool,
    pub once: bool,
    /// Set through an `on…` property.
    pub handler: bool,
}

pub struct Event {
    pub interface: &'static str,
    pub name: &'static str,
    pub target: u32,
    pub phase: u32,
    pub bubbles: bool,
    pub cancelable: bool,
    pub canceled: bool,
}

const CAPTURING: u32 = 1;
const AT_TARGET: u32 = 2;
const BUBBLING: u32 = 3;

/// Events of the page load at the window and the document, which this trial never fires.
const NEVER: [&str; 4] = ["load", "DOMContentLoaded", "readystatechange", "pageshow"];

/// `(capture, once)` of the third argument.
fn options(value: Option<&Value>) -> Result<(bool, bool), String> {
    let Some(Value::Held(object)) = value else {
        return Ok((value.is_some_and(Value::truthy), false));
    };
    let read = |name| host(|host| host.property(*object, name))?;
    if read("signal")? != Value::Undefined {
        return missing("addEventListener option signal");
    }
    // It changes nothing here, but a page finds out that it exists from this read.
    read("passive")?;
    Ok((read("capture")?.truthy(), read("once")?.truthy()))
}
fn function(value: Option<&Value>) -> Result<Callback, String> {
    match value {
        Some(Value::Held(function)) => Ok(*function),
        _ => missing("listener without a function"),
    }
}

pub fn add(this: u32, arguments: &[Value]) -> Answer {
    let event = arguments.first().unwrap_or(&Value::Undefined).text()?;
    if this <= DOCUMENT && NEVER.contains(&event.as_str()) {
        return missing(&format!("{event} event"));
    }
    let function = function(arguments.get(1))?;
    let (capture, once) = options(arguments.get(2))?;
    dom(|dom| {
        let listeners = dom.listeners.entry(this).or_default();
        let same = |other: &Listener| {
            !other.handler
                && other.event == event
                && other.function == function
                && other.capture == capture
        };
        if !listeners.iter().any(same) {
            listeners.push(Listener {
                event,
                function,
                capture,
                once,
                handler: false,
            });
        }
    });
    Ok(Value::Undefined)
}
pub fn remove(this: u32, arguments: &[Value]) -> Answer {
    let event = arguments.first().unwrap_or(&Value::Undefined).text()?;
    let function = function(arguments.get(1))?;
    let (capture, _) = options(arguments.get(2))?;
    dom(|dom| {
        if let Some(listeners) = dom.listeners.get_mut(&this) {
            listeners.retain(|l| {
                l.handler || l.event != event || l.function != function || l.capture != capture
            });
        }
    });
    Ok(Value::Undefined)
}

/// An `on…` property keeps its place among the listeners when it gets another function.
pub fn set_handler(this: u32, event: &str, value: Option<&Value>) -> Answer {
    let function = match value {
        Some(Value::Held(function)) => Some(*function),
        _ => None,
    };
    dom(|dom| {
        let listeners = dom.listeners.entry(this).or_default();
        let at = listeners.iter().position(|l| l.handler && l.event == event);
        match (at, function) {
            (Some(at), Some(function)) => listeners[at].function = function,
            (Some(at), None) => drop(listeners.remove(at)),
            (None, Some(function)) => listeners.push(Listener {
                event: event.to_owned(),
                function,
                capture: false,
                once: false,
                handler: true,
            }),
            (None, None) => {}
        }
    });
    Ok(Value::Undefined)
}
pub fn handler(this: u32, event: &str) -> Value {
    dom(|dom| {
        let listeners = dom.listeners.get(&this).into_iter().flatten();
        let mut own = listeners.filter(|l| l.handler && l.event == event);
        own.next().map_or(Value::Null, |l| Value::Held(l.function))
    })
}

fn event(id: u32, run: impl FnOnce(&mut Event)) {
    dom(|dom| {
        if let Some(Object::Event(event)) = dom.objects.get_mut(id as usize) {
            run(event);
        }
    });
}

/// Calls the listeners of one object that `chosen` accepts.
fn deliver(this: u32, id: u32, name: &str, phase: u32) -> Result<(), String> {
    event(id, |event| event.phase = phase);
    let chosen =
        |l: &Listener| l.event == name && (phase == AT_TARGET || l.capture == (phase == CAPTURING));
    let listeners: Vec<_> = dom(|dom| {
        let all = dom.listeners.get(&this).into_iter().flatten();
        all.filter(|l| chosen(l)).cloned().collect()
    });
    // At the target, capturing listeners come first.
    let (first, second): (Vec<_>, Vec<_>) = listeners.into_iter().partition(|l| l.capture);
    for listener in first.into_iter().chain(second) {
        // A listener that an earlier one removed does not run.
        let kept = dom(|dom| {
            let listeners = dom.listeners.entry(this).or_default();
            let at = listeners.iter().position(|l| {
                l.handler == listener.handler
                    && l.event == listener.event
                    && l.capture == listener.capture
                    && (l.handler || l.function == listener.function)
            });
            if let Some(at) = at.filter(|_| listener.once) {
                listeners.remove(at);
            }
            at.is_some()
        });
        if kept {
            let stopped =
                host(|host| host.call(listener.function, Some(this), &[Value::Object(id)]))?;
            if stopped && listener.handler {
                event(id, |event| event.canceled |= event.cancelable);
            }
        }
    }
    Ok(())
}

/// Dispatches an event on `path`, the target first. True unless a listener canceled it.
fn dispatch(new: Event, path: &[u32]) -> Result<bool, String> {
    let (name, bubbles) = (new.name, new.bubbles);
    let (id, before) = dom(|dom| {
        let id = dom.add(Object::Event(new));
        (id, dom.event.replace(id))
    });
    let run = || {
        for this in path.iter().skip(1).rev() {
            deliver(*this, id, name, CAPTURING)?;
        }
        deliver(path[0], id, name, AT_TARGET)?;
        for this in path.iter().skip(1).filter(|_| bubbles) {
            deliver(*this, id, name, BUBBLING)?;
        }
        Ok(())
    };
    let ran: Result<(), String> = run();
    event(id, |event| event.phase = 0);
    dom(|dom| dom.event = before);
    ran?;
    Ok(dom(
        |dom| !matches!(&dom.objects[id as usize], Object::Event(event) if event.canceled),
    ))
}

/// `element.click()`: a bubbling, cancelable, untrusted click.
pub fn click(target: u32) -> Result<(), String> {
    let mut path = dom(|dom| dom.ancestors(target));
    if path.last() != Some(&DOCUMENT) {
        return missing("click on a detached element");
    }
    let link = dom(|dom| {
        path.iter().any(|id| {
            dom.get(*id)
                .is_ok_and(|e| e.name == "a" && e.attribute("href").is_some())
        })
    });
    path.push(WINDOW);
    let new = Event {
        interface: "PointerEvent",
        name: "click",
        target,
        phase: 0,
        bubbles: true,
        cancelable: true,
        canceled: false,
    };
    if dispatch(new, &path)? && link {
        return missing("following a link that the page does not handle");
    }
    Ok(())
}

/// The message event of a port.
pub fn message(port: u32) -> Result<(), String> {
    let new = Event {
        interface: "MessageEvent",
        name: "message",
        target: port,
        phase: 0,
        bubbles: false,
        cancelable: false,
        canceled: false,
    };
    dispatch(new, &[port]).map(drop)
}

/// The error event of an image that the build does not have.
pub fn failed(image: u32) -> Result<(), String> {
    let new = Event {
        interface: "Event",
        name: "error",
        target: image,
        phase: 0,
        bubbles: false,
        cancelable: false,
        canceled: false,
    };
    let mut path = dom(|dom| dom.ancestors(image));
    if path.last() == Some(&DOCUMENT) {
        path.push(WINDOW);
    }
    dispatch(new, &path).map(drop)
}
