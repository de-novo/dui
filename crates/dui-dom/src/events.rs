//! Events, their listeners and what a click does (DOM standard, section 2).
use super::members::{Kind::*, Member, inherits, known};
use super::value::{Answer, THROWN, Value};
use super::{DOCUMENT, Dom, Object, WINDOW, dom, free::Names, host, illegal, missing};
use std::collections::BTreeMap;

#[derive(Clone)]
pub struct Listener {
    /// Its place in the order of all listeners.
    number: u64,
    event: String,
    function: u32,
    capture: bool,
    once: bool,
    passive: bool,
    /// Set through an `on…` property.
    handler: bool,
    signal: Option<u32>,
}

#[derive(Default)]
pub struct Event {
    pub interface: &'static str,
    kind: String,
    target: Option<u32>,
    current: Option<u32>,
    phase: usize,
    bubbles: bool,
    cancelable: bool,
    composed: bool,
    canceled: bool,
    stopped: bool,
    stopped_now: bool,
    passive: bool,
    dispatched: bool,
    /// `createEvent` makes an event without a name, which cannot be dispatched.
    unnamed: bool,
    trusted: bool,
    time: f64,
    /// How far the page was scrolled when a mouse event was made.
    scroll: [f64; 2],
    path: Vec<u32>,
    fields: BTreeMap<usize, Value>,
}

impl Listener {
    pub fn names(&self, names: &mut Names) {
        let Self {
            function,
            // The listener ends with the signal. It does not keep it.
            signal: _,
            number: _,
            event: _,
            capture: _,
            once: _,
            passive: _,
            handler: _,
        } = self;
        names.held.push(*function);
    }
}
impl Event {
    pub fn names(&self, names: &mut Names) {
        let Self {
            target,
            current,
            path,
            fields,
            interface: _,
            kind: _,
            phase: _,
            bubbles: _,
            cancelable: _,
            composed: _,
            canceled: _,
            stopped: _,
            stopped_now: _,
            passive: _,
            dispatched: _,
            unnamed: _,
            trusted: _,
            time: _,
            scroll: _,
        } = self;
        names.objects.extend(target);
        names.objects.extend(current);
        names.objects.extend(path);
        for value in fields.values() {
            names.value(value);
        }
    }
}

/// One object that hears of an event.
struct Step {
    object: u32,
    /// The target as this object sees it, if it is a new one.
    target: Option<u32>,
    /// What it sees of the other element, which had the focus or the pointer.
    other: Option<u32>,
}

const CAPTURING: usize = 1;
const AT_TARGET: usize = 2;
const BUBBLING: usize = 3;

/// What the constructors take, in the order in which they read it: the name, how the host
/// converts it (see `members::Member`) and the value without it.
const FIELDS: &[(&str, &str)] = &[
    ("CustomEvent", "detail:*:null"),
    ("UIEvent", "detail:i:0 view:o:null"),
    ("FocusEvent", "relatedTarget:o:null"),
    ("CompositionEvent", "data:s:"),
    ("InputEvent", "data:n:null inputType:s: isComposing:b:false"),
    (
        "MouseEvent",
        "altKey:b:false ctrlKey:b:false metaKey:b:false shiftKey:b:false button:i:0 buttons:u:0 clientX:d:0 clientY:d:0 movementX:d:0 movementY:d:0 relatedTarget:o:null screenX:d:0 screenY:d:0",
    ),
    (
        "PointerEvent",
        "altitudeAngle:d:1.5707963267948966 azimuthAngle:d:0 height:d:1 isPrimary:b:false persistentDeviceId:i:0 pointerId:i:0 pointerType:s: pressure:d:0 tangentialPressure:d:0 tiltX:i:0 tiltY:i:0 twist:i:0 width:d:1",
    ),
    (
        "WheelEvent",
        "deltaMode:u:0 deltaX:d:0 deltaY:d:0 deltaZ:d:0",
    ),
    (
        "KeyboardEvent",
        "altKey:b:false ctrlKey:b:false metaKey:b:false shiftKey:b:false charCode:u:0 code:s: isComposing:b:false key:s: keyCode:u:0 location:u:0 repeat:b:false",
    ),
    (
        "MessageEvent",
        "data:*:null lastEventId:s: origin:s: ports:*:list source:*:null",
    ),
    (
        "ErrorEvent",
        "colno:u:0 error:*:null filename:s: lineno:u:0 message:s:",
    ),
    (
        "PromiseRejectionEvent",
        "promise:*:undefined reason:*:undefined",
    ),
    ("HashChangeEvent", "newURL:s: oldURL:s:"),
    ("PopStateEvent", "state:*:null"),
    ("PageTransitionEvent", "persisted:b:false"),
    (
        "ProgressEvent",
        "lengthComputable:b:false loaded:d:0 total:d:0",
    ),
    (
        "StorageEvent",
        "key:n:null newValue:n:null oldValue:n:null storageArea:o:null url:s:",
    ),
    ("FormDataEvent", "formData:o:null"),
    ("SubmitEvent", "submitter:o:null"),
    ("ToggleEvent", "newState:s: oldState:s: source:o:null"),
    ("CloseEvent", "code:u:0 reason:s: wasClean:b:false"),
    (
        "TransitionEvent",
        "elapsedTime:d:0 propertyName:s: pseudoElement:s:",
    ),
    ("Event", ""),
    ("BeforeUnloadEvent", ""),
];
struct Field {
    interface: &'static str,
    name: &'static str,
    kind: char,
    /// What an event without it answers.
    other: Value,
}
thread_local! {
    static ALL: Vec<Field> = FIELDS.iter().flat_map(|(interface, fields)| {
        fields.split_ascii_whitespace().filter_map(move |field| {
            let mut parts = field.splitn(3, ':');
            let (name, kind, other) = (parts.next()?, parts.next()?, parts.next()?);
            let other = match other {
                "null" => Value::Null,
                "undefined" => Value::Undefined,
                "false" => Value::Bool(false),
                "list" => Value::Objects(Vec::new()),
                "" => "".into(),
                number => Value::Number(number.parse().ok()?),
            };
            let kind = kind.chars().next()?;
            Some(Field { interface, name, kind, other })
        })
    }).collect();
}
/// Whether the constructor of this interface makes events.
pub fn is_event(interface: &str) -> bool {
    FIELDS.iter().any(|(own, _)| *own == interface)
}
/// The number of a field that only shows what the constructor took.
pub fn position(interface: &str, name: &str) -> Option<usize> {
    let own = |field: &Field| field.interface == interface && field.name == name;
    ALL.with(|all| all.iter().position(own))
}
pub fn set_field(this: u32, interface: &str, name: &str, value: Value) -> Answer {
    let Some(field) = position(interface, name) else {
        return missing(name);
    };
    dom(|dom| {
        dom.event_mut(this)?.fields.insert(field, value);
        Ok(Value::Undefined)
    })
}
pub fn field(this: u32, field: usize) -> Answer {
    dom(|dom| {
        let own = dom.event_of(this)?.fields.get(&field).cloned();
        Ok(own.unwrap_or_else(|| ALL.with(|all| all[field].other.clone())))
    })
}

impl Dom {
    fn event_of(&self, id: u32) -> Answer<&Event> {
        match self.object(id) {
            Some(Object::Event(event)) => Ok(event),
            _ => illegal(),
        }
    }
    fn event_mut(&mut self, id: u32) -> Answer<&mut Event> {
        match self.objects.get_mut(id as usize) {
            Some(Object::Event(event)) => Ok(event),
            _ => illegal(),
        }
    }
    /// The objects that an event at this target reaches, from the inside out (DOM standard,
    /// "dispatch"). Empty if the event stays inside of a shadow tree that neither side sees into.
    fn path(&self, target: u32, event: &Event, other: Option<u32>) -> Vec<Step> {
        let see = |from: u32| other.map(|other| self.seen_from(other, from));
        let first = Step {
            object: target,
            target: Some(target),
            other: see(target),
        };
        if !matches!(self.object(target), Some(Object::Node(_))) {
            return vec![first];
        }
        if first.other == Some(target) && other != Some(target) {
            return Vec::new();
        }
        let root = self.root(target);
        let mut path = vec![first];
        let (mut at, mut seen, mut near) = (target, target, see(target));
        loop {
            let slot = self.assigned_slot(at);
            let inside = slot.or_else(|| self.parent(at));
            let next = inside.or_else(|| self.host(at).filter(|_| event.composed || at != root));
            let Some(next) = next else { break };
            // Inside of one tree everybody sees the same.
            let mut new = None;
            if inside.is_none() {
                new = Some(self.seen_from(seen, next)).filter(|own| *own != seen);
            }
            if slot.is_some() || inside.is_none() {
                near = see(next);
            }
            if new.is_some() && near == new {
                break;
            }
            (at, seen) = (next, new.unwrap_or(seen));
            path.push(Step {
                object: next,
                target: new,
                other: near,
            });
        }
        if at == DOCUMENT && event.kind != "load" {
            path.push(Step {
                object: WINDOW,
                target: None,
                other: see(DOCUMENT),
            });
        }
        path
    }
    /// What a page may see of the path at the object that hears of the event now.
    fn composed_path(&self, id: u32) -> Answer {
        let event = self.event_of(id)?;
        let mut path = event.path.clone();
        if let Some(current) = event.current.filter(|id| self.node(*id).is_ok()) {
            path.retain(|id| self.is_open_to(*id, current));
        } else if event.current.is_some() {
            path.retain(|id| self.is_open_to(*id, DOCUMENT));
        }
        Ok(Value::Objects(path))
    }
}

fn scroll(interface: &str) -> Answer<[f64; 2]> {
    if !inherits(interface, "MouseEvent") {
        return Ok([0.0; 2]);
    }
    let host = host()?;
    Ok([host.scroll(0), host.scroll(1)])
}
/// Makes an event for the page.
pub fn create(interface: &'static str, a: &[Value]) -> Answer {
    let mut event = Event {
        interface,
        kind: a[0].text().to_owned(),
        time: host()?.now(),
        scroll: scroll(interface)?,
        ..Event::default()
    };
    if let Value::Held(given) = a[1] {
        let host = host()?;
        let flag = |name| Ok::<_, String>(host.property(given, name, 'B')?.is_true());
        (event.bubbles, event.cancelable) = (flag("bubbles")?, flag("cancelable")?);
        event.composed = flag("composed")?;
        for (owner, _) in FIELDS.iter().filter(|(own, _)| inherits(interface, own)) {
            let own = ALL.with(|all| {
                let own = all
                    .iter()
                    .enumerate()
                    .filter(|(_, field)| field.interface == *owner);
                own.map(|(at, field)| (at, field.name, field.kind))
                    .collect::<Vec<_>>()
            });
            for (at, name, kind) in own {
                let value = host.property(given, name, kind.to_ascii_uppercase())?;
                if value != Value::Undefined {
                    event.fields.insert(at, value);
                }
            }
        }
    }
    if interface == "FormDataEvent" {
        let data = position(interface, "formData")
            .and_then(|field| event.fields.get(&field))
            .and_then(Value::object);
        if !data.is_some_and(|id| dom(|dom| matches!(dom.object(id), Some(Object::FormData(_))))) {
            return Err("TypeError: Expected FormData.".into());
        }
    }
    Ok(Value::Object(dom(|dom| dom.add(Object::Event(event)))))
}
fn old_create(_: u32, a: &[Value]) -> Answer {
    let name = a[0].text().to_ascii_lowercase();
    let interface = match name.as_str() {
        "event" | "events" | "htmlevents" | "svgevents" => "Event",
        "mouseevent" | "mouseevents" => "MouseEvent",
        "uievent" | "uievents" => "UIEvent",
        other => [
            "BeforeUnloadEvent",
            "CompositionEvent",
            "CustomEvent",
            "FocusEvent",
            "HashChangeEvent",
            "KeyboardEvent",
            "MessageEvent",
            "StorageEvent",
        ]
        .into_iter()
        .find(|own| own.eq_ignore_ascii_case(other))
        .ok_or_else(|| format!("NotSupportedError: '{}' is no kind of event.", a[0].text()))?,
    };
    let time = host()?.now();
    let event = Event {
        interface,
        unnamed: true,
        time,
        ..Event::default()
    };
    Ok(Value::Object(dom(|dom| dom.add(Object::Event(event)))))
}
fn initialize(this: u32, a: &[Value], field: Option<&str>) -> Answer {
    dom(|dom| {
        let event = dom.event_mut(this)?;
        if event.dispatched {
            return Ok(Value::Undefined);
        }
        *event = Event {
            interface: event.interface,
            kind: a[0].text().to_owned(),
            bubbles: a[1].is_true(),
            cancelable: a[2].is_true(),
            time: event.time,
            ..Event::default()
        };
        if let Some(at) = field.and_then(|name| position(event.interface, name)) {
            event.fields.insert(at, a[3].clone());
        }
        Ok(Value::Undefined)
    })
}

/// `(capture, once, passive, signal)` of the third argument.
fn options(value: &Value, all: bool) -> Answer<(bool, bool, bool, Option<u32>)> {
    let Value::Held(given) = value else {
        return Ok((value.is_true(), false, false, None));
    };
    let read = |name| Ok::<_, String>(host()?.property(*given, name, 'B')?.is_true());
    let capture = read("capture")?;
    if !all {
        return Ok((capture, false, false, None));
    }
    let (once, passive) = (read("once")?, read("passive")?);
    let signal = host()?.property(*given, "signal", 'O')?.object();
    Ok((capture, once, passive, signal))
}
fn add(this: u32, a: &[Value]) -> Answer {
    let (capture, once, passive, signal) = options(&a[2], true)?;
    let Value::Held(function) = a[1] else {
        return Ok(Value::Undefined);
    };
    dom(|dom| {
        if signal.is_some_and(|signal| dom.is_aborted(signal)) {
            return;
        }
        let event = a[0].text().to_owned();
        let number = dom.next_listener();
        let listeners = dom.listeners.entry(this).or_default();
        let same = |own: &Listener| {
            !own.handler && own.event == event && own.function == function && own.capture == capture
        };
        if !listeners.iter().any(same) {
            listeners.push(Listener {
                number,
                event,
                function,
                capture,
                once,
                passive,
                handler: false,
                signal,
            });
        }
    });
    Ok(Value::Undefined)
}
fn remove(this: u32, a: &[Value]) -> Answer {
    let (capture, ..) = options(&a[2], false)?;
    dom(|dom| {
        if let (Some(all), Value::Held(function)) = (dom.listeners.get_mut(&this), &a[1]) {
            all.retain(|l| {
                l.handler
                    || l.event != a[0].text()
                    || l.function != *function
                    || l.capture != capture
            });
        }
    });
    Ok(Value::Undefined)
}
impl Dom {
    /// Removing a content attribute deactivates its slot, even after assignment
    /// through the property. Ordinary listeners keep their relative order.
    pub(super) fn remove_formdata_handler(&mut self, id: u32) {
        if let Some(all) = self.listeners.get_mut(&id) {
            all.retain(|own| !own.handler || own.event != "formdata");
        }
    }

    fn next_listener(&mut self) -> u64 {
        self.listener += 1;
        self.listener
    }
    /// Takes the listeners away that end with this signal.
    pub fn drop_listeners(&mut self, signal: u32) {
        for all in self.listeners.values_mut() {
            all.retain(|own| own.signal != Some(signal));
        }
    }
}

/// These handlers of the body belong to the window.
const OF_WINDOW: &str = " blur error focus load resize scroll afterprint beforeprint beforeunload \
    hashchange languagechange message messageerror offline online pagehide pageshow popstate \
    rejectionhandled storage unhandledrejection unload ";
fn holder(this: u32, event: &str) -> Option<u32> {
    let is_body = dom(|dom| dom.is(this, "body") || dom.is(this, "frameset"));
    if !is_body || !OF_WINDOW.contains(&format!(" {event} ")) {
        return Some(this);
    }
    dom(|dom| dom.node(this).is_ok_and(|node| node.owner == DOCUMENT)).then_some(WINDOW)
}
/// An `on…` property keeps its place among the listeners when it gets another function.
pub fn set_handler(this: u32, event: &str, value: &Value) -> Answer {
    let function = if let Value::Held(function) = value {
        Some(*function)
    } else {
        None
    };
    let Some(this) = holder(this, event) else {
        return Ok(Value::Undefined);
    };
    dom(|dom| {
        let number = dom.next_listener();
        let all = dom.listeners.entry(this).or_default();
        let at = all.iter().position(|l| l.handler && l.event == event);
        match (at, function) {
            (Some(at), Some(function)) => all[at].function = function,
            (Some(at), None) => drop(all.remove(at)),
            (None, Some(function)) => all.push(Listener {
                number,
                event: event.to_owned(),
                function,
                capture: false,
                once: false,
                passive: false,
                handler: true,
                signal: None,
            }),
            (None, None) => {}
        }
    });
    Ok(Value::Undefined)
}
/// Whether the attribute has a handler that no property replaced.
pub fn has_formdata_attribute(this: u32) -> bool {
    dom(|dom| {
        let mut all = dom.listeners.get(&this).into_iter().flatten();
        dom.has(this, "onformdata") && !all.any(|own| own.handler && own.event == "formdata")
    })
}
pub fn handler(this: u32, event: &str) -> Answer {
    if event == "formdata" && has_formdata_attribute(this) {
        return missing("onformdata attribute");
    }
    let Some(this) = holder(this, event) else {
        return Ok(Value::Null);
    };
    dom(|dom| {
        let mut all = dom.listeners.get(&this).into_iter().flatten();
        let own = all.find(|l| l.handler && l.event == event);
        Ok(own.map_or(Value::Null, |l| Value::Held(l.function)))
    })
}
/// The names of the events that an object listens to, with how many listeners each has.
pub fn listened(this: u32) -> Answer {
    dom(|dom| {
        let all = dom.listeners.get(&this).into_iter().flatten();
        Ok(Value::Texts(all.map(|own| own.event.clone()).collect()))
    })
}

/// The listeners of one object for one phase, by their numbers.
fn hearing(this: u32, id: u32, phase: usize, capture: bool, seen: Seen) -> Answer<Vec<u64>> {
    dom(|dom| {
        let event = dom.event_mut(id)?;
        event.see(seen);
        if event.stopped {
            return Ok::<_, String>(Vec::new());
        }
        (event.phase, event.current) = (phase, Some(this));
        let kind = event.kind.clone();
        let all = dom.listeners.get(&this).into_iter().flatten();
        Ok(all
            .filter(|l| l.event == kind && l.capture == capture)
            .map(|l| l.number)
            .collect())
    })
}
/// Calls one listener and answers its error. Nothing if an earlier one removed it.
fn hear(this: u32, id: u32, number: u64) -> Answer<Option<Answer<()>>> {
    // A handler can have a new function.
    let now = dom(|dom| {
        let all = dom.listeners.get_mut(&this)?;
        let at = all.iter().position(|own| own.number == number)?;
        let listener = all[at].clone();
        if listener.once {
            all.remove(at);
        }
        if let Ok(event) = dom.event_mut(id) {
            event.passive = listener.passive;
        }
        Some(listener)
    });
    let Some(listener) = now else { return Ok(None) };
    let message = listener.handler && this == WINDOW && listener.event == "error";
    let message = message && dom(|dom| dom.interface(id) == "ErrorEvent");
    let arguments = if message {
        let fields = ["message", "filename", "lineno", "colno", "error"];
        let fields = fields
            .into_iter()
            .filter_map(|name| position("ErrorEvent", name));
        fields.map(|at| field(id, at)).collect::<Answer<Vec<_>>>()?
    } else {
        vec![Value::Object(id)]
    };
    let answer = host()?.call(listener.function, Value::Object(this), &arguments);
    dom(|dom| {
        let event = dom.event_mut(id)?;
        if let Ok(answer) = &answer
            && listener.handler
            && *answer == Value::Bool(message)
        {
            event.canceled |= event.cancelable;
        }
        Ok(Some(answer.map(drop)))
    })
}
/// Calls the listeners of one object for one phase.
fn deliver(this: u32, id: u32, phase: usize, capture: bool, seen: Seen) -> Answer<()> {
    for number in hearing(this, id, phase, capture, seen)? {
        let Some(ran) = hear(this, id, number)? else {
            continue;
        };
        let stopped = dom(|dom| {
            let event = dom.event_mut(id)?;
            event.passive = false;
            Ok::<_, String>(event.stopped_now)
        })?;
        match ran {
            Err(error) if error == THROWN => host()?.report(),
            other => other?,
        }
        if stopped {
            break;
        }
    }
    Ok(())
}

/// An event from the browser on its way to an object that is in no tree. The host takes one
/// listener after the other, because the microtasks of one end before the next one runs.
pub(crate) struct Delivery {
    pub target: u32,
    pub event: u32,
    capture: bool,
    left: std::vec::IntoIter<u64>,
    /// The event that the page handled before.
    pub outer: Option<u32>,
}
/// Begins with an event for `target`. `next_listener` and `end_delivery` go on with it.
pub fn begin_delivery(target: u32, id: u32) -> Answer {
    dom(|dom| -> Answer<()> {
        if dom.delivery.is_some() {
            return Err("the Rust DOM has no two deliveries at the same time".into());
        }
        let event = dom.event_mut(id)?;
        (event.dispatched, event.trusted, event.path) = (true, true, vec![target]);
        Ok(())
    })?;
    let left = hearing(target, id, AT_TARGET, true, (Some(target), None))?.into_iter();
    dom(|dom| {
        dom.delivery = Some(Delivery {
            target,
            event: id,
            capture: true,
            left,
            outer: dom.event,
        });
    });
    Ok(Value::Undefined)
}
/// Calls the next listener. False if there is none. Its error is the answer.
pub fn next_listener() -> Answer<bool> {
    loop {
        let (target, id, number, capture) = dom(|dom| {
            let own = dom.delivery.as_mut().ok_or("no delivery")?;
            dom.event = own.outer;
            let (target, id, capture) = (own.target, own.event, own.capture);
            let number = own.left.next();
            // The microtasks after the last listener can stop the event too.
            let stopped = dom.event_mut(id)?.stopped_now;
            Ok::<_, String>((target, id, number.filter(|_| !stopped), capture))
        })?;
        let Some(number) = number else {
            if !capture {
                return Ok(false);
            }
            let left = hearing(target, id, AT_TARGET, false, (Some(target), None))?;
            dom(|dom| {
                if let Some(own) = &mut dom.delivery {
                    (own.capture, own.left) = (false, left.into_iter());
                }
            });
            continue;
        };
        dom(|dom| dom.event = Some(id));
        if let Some(ran) = hear(target, id, number)? {
            return ran.map(|()| true);
        }
    }
}
/// True unless a listener canceled the event.
pub fn end_delivery() -> Answer<bool> {
    dom(|dom| {
        let own = dom.delivery.take().ok_or("no delivery")?;
        dom.event = own.outer;
        let event = dom.event_mut(own.event)?;
        event.end();
        Ok(!event.canceled)
    })
}

/// The target and the related target of an event, as an object sees them.
type Seen = (Option<u32>, Option<u32>);
/// The field with the other element, in the two interfaces that have one.
fn related(interface: &str) -> Option<usize> {
    let mut all = ["FocusEvent", "MouseEvent"].into_iter();
    let own = all.find(|own| inherits(interface, own))?;
    position(own, "relatedTarget")
}
impl Event {
    fn other(&self) -> Option<u32> {
        self.fields.get(&related(self.interface)?)?.object()
    }
    /// No object hears of it any more.
    fn end(&mut self) {
        (self.phase, self.current, self.dispatched) = (0, None, false);
        (self.stopped, self.stopped_now, self.passive) = (false, false, false);
        self.path.clear();
    }
    fn see(&mut self, (target, other): Seen) {
        self.target = target;
        if self.other().is_some()
            && let Some(field) = related(self.interface)
        {
            self.fields.insert(field, other.into());
        }
    }
}

/// Sends an event to a target. True unless a listener canceled it.
pub fn dispatch(target: u32, id: u32, trusted: bool) -> Answer<bool> {
    let (steps, bubbles, is_click) = dom(|dom| {
        let event = dom.event_of(id)?;
        let steps = dom.path(target, event, event.other());
        let event = dom.event_mut(id)?;
        if event.dispatched || event.unnamed {
            return Err(
                "InvalidStateError: The event is dispatched already, or has no name.".into(),
            );
        }
        (event.dispatched, event.trusted) = (true, trusted);
        event.path = steps.iter().map(|step| step.object).collect();
        let is_click = event.kind == "click" && inherits(event.interface, "MouseEvent");
        Ok::<_, String>((steps, event.bubbles, is_click))
    })?;
    let path: Vec<_> = steps.iter().map(|step| step.object).collect();
    let active = is_click
        .then(|| dom(|dom| dom.activated(&path, bubbles)))
        .flatten();
    let before = match active {
        Some(id) => toggle_before(id)?,
        None => None,
    };
    let outer = dom(|dom| dom.event.replace(id));
    let run = || {
        let mut targets = Vec::new();
        let mut last = None;
        for step in &steps {
            last = step.target.or(last);
            targets.push(last);
        }
        let all = || steps.iter().zip(&targets);
        for (step, target) in all().rev() {
            let phase = step.target.map_or(CAPTURING, |_| AT_TARGET);
            deliver(step.object, id, phase, true, (*target, step.other))?;
        }
        for (step, target) in all().filter(|(step, _)| bubbles || step.target.is_some()) {
            let phase = step.target.map_or(BUBBLING, |_| AT_TARGET);
            deliver(step.object, id, phase, false, (*target, step.other))?;
        }
        Ok::<_, String>(())
    };
    let ran = run();
    let canceled = dom(|dom| {
        dom.event = outer;
        let event = dom.event_mut(id)?;
        event.end();
        Ok::<_, String>(event.canceled)
    })?;
    ran?;
    // Outside of its tree nobody gets hold of what is in a shadow tree.
    let last = steps
        .iter()
        .rev()
        .find_map(|step| step.target.map(|target| (target, step.other)));
    let hidden = dom(|dom| {
        let mut own = last
            .into_iter()
            .flat_map(|(target, other)| [Some(target), other])
            .flatten();
        own.any(|id| dom.node(id).is_ok() && dom.host(dom.root(id)).is_some())
    });
    match (active, before) {
        (Some(active), _) if !canceled => host()?.activate(active, id)?,
        (_, Some(before)) => dom(|dom| {
            before
                .into_iter()
                .try_for_each(|(id, on)| dom.check(id, on))
        })?,
        _ => {}
    }
    if hidden {
        dom(|dom| dom.event_mut(id).map(|event| event.see((None, None))))?;
    }
    Ok(!canceled)
}
/// Makes and sends an event that comes from the browser.
pub fn fire(
    target: u32,
    interface: &str,
    name: &str,
    bubbles: bool,
    cancelable: bool,
    fields: &[(&str, Value)],
) -> Answer<bool> {
    let Some(interface) = known(interface) else {
        return illegal();
    };
    let (time, scroll) = (host()?.now(), scroll(interface)?);
    let id = dom(|dom| {
        let mut event = Event {
            interface,
            kind: name.to_owned(),
            bubbles,
            cancelable,
            composed: inherits(interface, "UIEvent"),
            time,
            scroll,
            ..Event::default()
        };
        for (name, value) in fields {
            let owners = FIELDS.iter().filter(|(own, _)| inherits(interface, own));
            if let Some(at) = owners.filter_map(|(own, _)| position(own, name)).next() {
                event.fields.insert(at, value.clone());
            }
        }
        dom.add(Object::Event(event))
    });
    dispatch(target, id, true)
}

impl Dom {
    /// The element whose activation behavior a click on this path runs.
    fn activated(&self, path: &[u32], bubbles: bool) -> Option<u32> {
        let has = |id: &&u32| {
            let Ok(element) = self.element(**id) else {
                return false;
            };
            match element.name.as_str() {
                "a" | "area" => self.has(**id, "href") || self.has(**id, "xlink:href"),
                "button" | "input" | "label" => element.is_html(),
                "summary" => self.details(**id).is_some(),
                _ => false,
            }
        };
        path.iter()
            .take(if bubbles { path.len() } else { 1 })
            .find(has)
            .copied()
    }
    /// The `details` that a summary opens.
    fn details(&self, summary: u32) -> Option<u32> {
        let parent = self.parent(summary).filter(|id| self.is(*id, "details"))?;
        (self.elements(parent).find(|id| self.is(*id, "summary")) == Some(summary))
            .then_some(parent)
    }
}
/// A click checks a box before its listeners run. The answer restores what was there.
fn toggle_before(id: u32) -> Answer<Option<Vec<(u32, bool)>>> {
    dom(|dom| {
        if !dom.is_checkable(id) || dom.is_disabled(id) {
            return Ok(None);
        }
        let checked = dom.is_checked(id);
        if dom.input_type(id) == "checkbox" {
            dom.check(id, !checked)?;
            return Ok(Some(vec![(id, checked)]));
        }
        let group = dom.radio_group(id)?;
        let mut before: Vec<_> = vec![(id, checked)];
        before.extend(
            group
                .into_iter()
                .find(|id| dom.is_checked(*id))
                .map(|id| (id, true)),
        );
        dom.check(id, true)?;
        Ok(Some(before))
    })
}
/// What a click does by itself on an element without a rule of the host.
pub fn activate(id: u32, event: u32) -> Answer {
    super::custom::reacting(|| act(id, event))
}
fn act(id: u32, event: u32) -> Answer {
    let (name, kind) = dom(|dom| {
        let name = dom.element(id)?.name.clone();
        let kind = match name.as_str() {
            "input" => dom.input_type(id),
            "button" => {
                let kind = super::reflect::rule("HTMLButtonElement", "type");
                kind.map_or(String::new(), |rule| {
                    rule.word(dom.attribute(id, "type").ok().flatten())
                })
            }
            _ => String::new(),
        };
        Ok::<_, String>((name, kind))
    })?;
    if dom(|dom| dom.is_disabled(id)) {
        return Ok(Value::Undefined);
    }
    match (name.as_str(), kind.as_str()) {
        ("input", "checkbox" | "radio") => {
            if dom(|dom| dom.is_connected(id)) {
                fire(id, "Event", "input", true, false, &[])?;
                fire(id, "Event", "change", true, false, &[])?;
            }
        }
        ("input", "submit" | "image") | ("button", "submit") => {
            if let Some(form) = dom(|dom| dom.form_of(id)) {
                submit(form, Some(id))?;
            } else {
                super::popover::activate(id)?;
            }
        }
        ("input" | "button", "reset") => {
            if let Some(form) = dom(|dom| dom.form_of(id)) {
                reset(form)?;
            } else {
                super::popover::activate(id)?;
            }
        }
        ("input" | "button", "button") => super::popover::activate(id)?,
        ("label", _) => {
            let other = dom(|dom| {
                let target = dom.event_of(event).ok()?.target?;
                let interactive = ["a", "button", "input", "select", "textarea", "label"];
                let inside = dom.ancestors(target).take_while(|at| *at != id);
                let mut inside = inside.filter_map(|at| dom.element(at).ok());
                let own = inside.any(|e| interactive.contains(&e.name.as_str()));
                dom.labeled(id).filter(|other| !own && *other != target)
            });
            if let Some(other) = other {
                click(other)?;
            }
        }
        ("a" | "area", _) => super::window::follow(id)?,
        ("summary", _) => dom(|dom| {
            let Some(details) = dom.details(id) else {
                return Ok(());
            };
            if dom.has(details, "open") {
                dom.remove_attribute(details, "open")
            } else {
                dom.set_attribute(details, "open", String::new())
            }
        })?,
        _ => {}
    }
    Ok(Value::Undefined)
}
fn submit(form: u32, submitter: Option<u32>) -> Answer<()> {
    if !super::forms::can_submit(form)? {
        return Ok(());
    }
    let unchecked = dom(|dom| {
        dom.has(form, "novalidate") || submitter.is_some_and(|id| dom.has(id, "formnovalidate"))
    });
    if !unchecked && !super::controls::validate_form(form)? {
        return Ok(());
    }
    if !dom(|dom| dom.is_connected(form)) {
        return Ok(());
    }
    if fire(
        form,
        "SubmitEvent",
        "submit",
        true,
        true,
        &[("submitter", submitter.into())],
    )? && super::forms::can_submit(form)?
    {
        super::forms::dispatch_entries(form, submitter)?;
        host()?.not_implemented("HTMLFormElement's requestSubmit() method");
    }
    Ok(())
}
fn request_submit(this: u32, a: &[Value]) -> Answer {
    submit(this, a[0].object()).map(|()| Value::Undefined)
}
pub fn reset(form: u32) -> Answer {
    if fire(form, "Event", "reset", true, true, &[])? {
        dom(|dom| dom.reset(form))?;
    }
    Ok(Value::Undefined)
}
/// `element.click()`.
fn click(target: u32) -> Answer {
    if dom(|dom| dom.is_disabled(target) || !dom.clicked.insert(target)) {
        return Ok(Value::Undefined);
    }
    let view = ("view", Value::Object(WINDOW));
    let id = create("PointerEvent", &["click".into(), Value::Undefined])?;
    let id = id.object().unwrap_or_default();
    dom(|dom| {
        let event = dom.event_mut(id)?;
        (event.bubbles, event.cancelable, event.composed) = (true, true, true);
        if let Some(at) = position("UIEvent", view.0) {
            event.fields.insert(at, view.1);
        }
        Ok::<_, String>(())
    })?;
    let ran = dispatch(target, id, false);
    dom(|dom| dom.clicked.remove(&target));
    ran.map(|_| Value::Undefined)
}

fn read(this: u32, read: fn(&Event) -> Value) -> Answer {
    dom(|dom| dom.event_of(this).map(read))
}
fn change(this: u32, change: impl FnOnce(&mut Event)) -> Answer {
    dom(|dom| dom.event_mut(this).map(change)).map(|()| Value::Undefined)
}
fn cancel(event: &mut Event) {
    event.canceled |= event.cancelable && !event.passive;
}
/// The x or the y of the pointer. The page of this document does not scroll here.
fn pointer(this: u32, name: &str) -> Answer {
    position("MouseEvent", name).map_or_else(illegal, |at| field(this, at))
}
/// The same place from the corner of the page instead of the window (CSSOM View, section 10).
fn on_page(this: u32, name: &str, axis: usize) -> Answer {
    let place = pointer(this, name)?.number();
    dom(|dom| Ok((place + dom.event_of(this)?.scroll[axis]).into()))
}
fn which(this: u32) -> Answer {
    let of = |interface, name| position(interface, name).map_or_else(illegal, |at| field(this, at));
    let interface = dom(|dom| dom.interface(this));
    if inherits(interface, "KeyboardEvent") {
        let code = of("KeyboardEvent", "keyCode")?;
        return if code.number() == 0.0 {
            of("KeyboardEvent", "charCode")
        } else {
            Ok(code)
        };
    }
    if inherits(interface, "MouseEvent") {
        return Ok((of("MouseEvent", "button")?.number() + 1.0).into());
    }
    Ok(0.0.into())
}
fn modifier(this: u32, a: &[Value], interface: &str) -> Answer {
    let name = match a[0].text() {
        "Alt" => "altKey",
        "Control" => "ctrlKey",
        "Meta" => "metaKey",
        "Shift" => "shiftKey",
        _ => return Ok(false.into()),
    };
    position(interface, name).map_or_else(illegal, |at| field(this, at))
}

#[rustfmt::skip]
pub const MEMBERS: &[Member] = &[
    Member("EventTarget", "", "", New, |_, _| dom(|dom| Ok(Value::Object(dom.add(Object::Plain("EventTarget")))))),
    Member("EventTarget", "addEventListener", "sf*", Call, add),
    Member("EventTarget", "removeEventListener", "sf*", Call, remove),
    Member("EventTarget", "dispatchEvent", "o", Call, |this, a| Ok(dispatch(this, a[0].object().unwrap_or_default(), false)?.into())),
    Member("Document", "createEvent", "s", Call, old_create),
    Member("HTMLElement", "click", "", Call, |this, _| click(this)),
    Member("HTMLFormElement", "requestSubmit", "O", Call, request_submit),
    Member("HTMLFormElement", "submit", "", Call, |this, _| { if super::forms::can_submit(this)? { super::forms::dispatch_entries(this, None)?; host()?.not_implemented("HTMLFormElement's submit() method"); } Ok(Value::Undefined) }),
    Member("Event", "type", "", Get, |this, _| read(this, |e| e.kind.as_str().into())),
    Member("Event", "target", "", Get, |this, _| read(this, |e| e.target.into())),
    Member("Event", "srcElement", "", Get, |this, _| read(this, |e| e.target.into())),
    Member("Event", "currentTarget", "", Get, |this, _| read(this, |e| e.current.into())),
    Member("Event", "eventPhase", "", Get, |this, _| read(this, |e| e.phase.into())),
    Member("Event", "bubbles", "", Get, |this, _| read(this, |e| e.bubbles.into())),
    Member("Event", "cancelable", "", Get, |this, _| read(this, |e| e.cancelable.into())),
    Member("Event", "composed", "", Get, |this, _| read(this, |e| e.composed.into())),
    Member("Event", "defaultPrevented", "", Get, |this, _| read(this, |e| e.canceled.into())),
    Member("Event", "isTrusted", "", Get, |this, _| read(this, |e| e.trusted.into())),
    Member("Event", "timeStamp", "", Get, |this, _| read(this, |e| e.time.into())),
    Member("Event", "returnValue", "", Get, |this, _| read(this, |e| (!e.canceled).into())),
    Member("Event", "returnValue", "b", Set, |this, a| change(this, |e| if !a[0].is_true() { cancel(e); })),
    Member("Event", "cancelBubble", "", Get, |this, _| read(this, |e| e.stopped.into())),
    Member("Event", "cancelBubble", "b", Set, |this, a| change(this, |e| e.stopped |= a[0].is_true())),
    Member("Event", "preventDefault", "", Call, |this, _| change(this, cancel)),
    Member("Event", "stopPropagation", "", Call, |this, _| change(this, |e| e.stopped = true)),
    Member("Event", "stopImmediatePropagation", "", Call, |this, _| change(this, |e| (e.stopped, e.stopped_now) = (true, true))),
    Member("Event", "composedPath", "", Call, |this, _| dom(|dom| dom.composed_path(this))),
    Member("Event", "initEvent", "sBB", Call, |this, a| initialize(this, a, None)),
    Member("CustomEvent", "initCustomEvent", "sBB*", Call, |this, a| initialize(this, a, Some("detail"))),
    Member("UIEvent", "which", "", Get, |this, _| which(this)),
    Member("MouseEvent", "x", "", Get, |this, _| pointer(this, "clientX")),
    Member("MouseEvent", "y", "", Get, |this, _| pointer(this, "clientY")),
    Member("MouseEvent", "pageX", "", Get, |this, _| on_page(this, "clientX", 0)),
    Member("MouseEvent", "pageY", "", Get, |this, _| on_page(this, "clientY", 1)),
    Member("MouseEvent", "getModifierState", "s", Call, |this, a| modifier(this, a, "MouseEvent")),
    Member("KeyboardEvent", "getModifierState", "s", Call, |this, a| modifier(this, a, "KeyboardEvent")),
    Member("PointerEvent", "getCoalescedEvents", "", Call, |_, _| Ok(Value::Objects(Vec::new()))),
    Member("PointerEvent", "getPredictedEvents", "", Call, |_, _| Ok(Value::Objects(Vec::new()))),
];

#[cfg(test)]
mod formdata_tests {
    use super::*;

    #[test]
    fn removing_the_handler_preserves_other_events_targets_and_listeners() {
        let mut dom = Dom::default();
        let listener = |number, event: &str, handler| Listener {
            number,
            event: event.to_owned(),
            function: 1,
            capture: false,
            once: false,
            passive: false,
            handler,
            signal: None,
        };
        let all = vec![
            listener(1, "formdata", false),
            listener(2, "formdata", true),
            listener(3, "submit", true),
            listener(4, "formdata", false),
        ];
        dom.listeners.insert(1, all.clone());
        dom.listeners.insert(2, all);
        dom.remove_formdata_handler(1);
        assert_eq!(
            dom.listeners[&1]
                .iter()
                .map(|l| l.number)
                .collect::<Vec<_>>(),
            [1, 3, 4]
        );
        assert_eq!(dom.listeners[&2].len(), 4);
    }
}
