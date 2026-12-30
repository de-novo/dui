//! Abort signals (DOM standard, section 3) and the exceptions of the DOM.
use super::members::{Kind::*, Member};
use super::value::{Answer, THROWN, Value};
use super::{Dom, Object, dom, events, free::Names, host, illegal, window::Task};

/// `reason` is there once the signal is aborted.
#[derive(Default)]
pub struct Signal {
    reason: Option<Value>,
    /// The signals that abort with this one.
    dependents: Vec<u32>,
    sources: Vec<u32>,
    /// What the worker does before the page hears of it.
    algorithms: Vec<u32>,
}

impl Signal {
    pub fn names(&self, names: &mut Names) {
        let Self {
            reason,
            dependents,
            sources,
            algorithms,
        } = self;
        names.value(reason.as_ref().unwrap_or(&Value::Null));
        names.objects.extend(dependents);
        names.objects.extend(sources);
        names.held.extend(algorithms);
    }
}

/// The names of the exceptions that have a number.
const CODES: [&str; 26] = [
    "",
    "IndexSizeError",
    "",
    "HierarchyRequestError",
    "WrongDocumentError",
    "InvalidCharacterError",
    "",
    "NoModificationAllowedError",
    "NotFoundError",
    "NotSupportedError",
    "InUseAttributeError",
    "InvalidStateError",
    "SyntaxError",
    "InvalidModificationError",
    "NamespaceError",
    "InvalidAccessError",
    "",
    "TypeMismatchError",
    "SecurityError",
    "NetworkError",
    "AbortError",
    "URLMismatchError",
    "QuotaExceededError",
    "TimeoutError",
    "InvalidNodeTypeError",
    "DataCloneError",
];

impl Dom {
    pub fn exception(&mut self, name: &str, message: &str) -> u32 {
        self.add(Object::Exception {
            name: name.to_owned(),
            message: message.to_owned(),
        })
    }
    fn signal(&mut self, id: u32) -> Answer<&mut Signal> {
        match self.objects.get_mut(id as usize) {
            Some(Object::Signal(signal)) => Ok(signal),
            _ => illegal(),
        }
    }
    pub fn is_aborted(&self, id: u32) -> bool {
        matches!(self.object(id), Some(Object::Signal(signal)) if signal.reason.is_some())
    }
    fn reason(&mut self, given: &Value) -> Value {
        if *given == Value::Undefined {
            Value::Object(self.exception("AbortError", "This operation was aborted"))
        } else {
            given.clone()
        }
    }
}
pub fn new() -> Value {
    Value::Object(dom(|dom| dom.add(Object::Signal(Signal::default()))))
}
pub fn abort(id: u32, reason: Value) -> Answer<()> {
    let all = dom(|dom| {
        if dom.is_aborted(id) {
            return Ok::<_, String>(Vec::new());
        }
        let mut all = vec![id];
        for other in dom.signal(id)?.dependents.clone() {
            if !dom.is_aborted(other) {
                all.push(other);
            }
        }
        for id in &all {
            dom.signal(*id)?.reason = Some(reason.clone());
        }
        Ok(all)
    })?;
    for id in all {
        let algorithms = dom(|dom| {
            dom.drop_listeners(id);
            dom.signal(id)
                .map(|signal| std::mem::take(&mut signal.algorithms))
        })?;
        for run in algorithms {
            host()?.call(run, Value::Object(id), &[])?;
        }
        events::fire(id, "Event", "abort", false, false, &[])?;
    }
    Ok(())
}
/// Calls a function of the worker when the signal aborts.
pub fn then(id: u32, run: &Value) -> Answer {
    let Value::Held(run) = run else {
        return illegal();
    };
    dom(|dom| dom.signal(id).map(|signal| signal.algorithms.push(*run)))?;
    Ok(Value::Undefined)
}
pub fn time_out(id: u32) -> Answer<()> {
    let reason =
        dom(|dom| dom.exception("TimeoutError", "The operation was aborted due to timeout"));
    abort(id, Value::Object(reason))
}
fn any(_: u32, a: &[Value]) -> Answer {
    let Value::Objects(given) = &a[0] else {
        return illegal();
    };
    dom(|dom| {
        let mut own = Signal::default();
        for id in given {
            let signal = dom.signal(*id)?;
            if let Some(reason) = &signal.reason {
                own.reason = Some(reason.clone());
                own.sources.clear();
                break;
            }
            if signal.sources.is_empty() {
                own.sources.push(*id);
            } else {
                own.sources.extend(&signal.sources);
            }
        }
        let sources = own.sources.clone();
        let id = dom.add(Object::Signal(own));
        for source in sources {
            dom.signal(source)?.dependents.push(id);
        }
        Ok(Value::Object(id))
    })
}
fn exception(this: u32, read: fn(&str, &str) -> Value) -> Answer {
    dom(|dom| match dom.object(this) {
        Some(Object::Exception { name, message }) => Ok(read(name, message)),
        _ => illegal(),
    })
}

#[rustfmt::skip]
pub const MEMBERS: &[Member] = &[
    Member("AbortController", "", "", New, |_, _| dom(|dom| { let signal = dom.add(Object::Signal(Signal::default())); Ok(Value::Object(dom.add(Object::Controller(signal)))) })),
    Member("AbortController", "signal", "", Get, |this, _| dom(|dom| match dom.object(this) { Some(Object::Controller(signal)) => Ok(Value::Object(*signal)), _ => illegal() })),
    Member("AbortController", "abort", "*", Call, |this, a| {
        let (signal, reason) = dom(|dom| match dom.object(this) {
            Some(Object::Controller(signal)) => { let signal = *signal; Ok((signal, dom.reason(&a[0]))) }
            _ => illegal(),
        })?;
        abort(signal, reason).map(|()| Value::Undefined)
    }),
    Member("AbortSignal", "aborted", "", Get, |this, _| dom(|dom| Ok(dom.is_aborted(this).into()))),
    Member("AbortSignal", "reason", "", Get, |this, _| dom(|dom| Ok(dom.signal(this)?.reason.clone().unwrap_or(Value::Undefined)))),
    Member("AbortSignal", "throwIfAborted", "", Call, |this, _| match dom(|dom| dom.signal(this).map(|s| s.reason.clone()))? {
        Some(reason) => { host()?.throw(&reason); Err(THROWN.into()) }
        None => Ok(Value::Undefined),
    }),
    Member("AbortSignal", "abort", "*", Static, |_, a| dom(|dom| { let reason = Some(dom.reason(&a[0])); Ok(Value::Object(dom.add(Object::Signal(Signal { reason, ..Signal::default() })))) })),
    Member("AbortSignal", "any", "l", Static, any),
    Member("AbortSignal", "timeout", "u", Static, |_, a| dom(|dom| { let id = dom.add(Object::Signal(Signal::default())); dom.after(Task::Timeout(id), a[0].number())?; Ok(Value::Object(id)) })),
    Member("DOMException", "", "SS", New, |_, a| dom(|dom| { let name = if a[1] == Value::Undefined { "Error" } else { a[1].text() }; Ok(Value::Object(dom.exception(name, a[0].text()))) })),
    Member("DOMException", "name", "", Get, |this, _| exception(this, |name, _| name.into())),
    Member("DOMException", "message", "", Get, |this, _| exception(this, |_, message| message.into())),
    Member("DOMException", "code", "", Get, |this, _| exception(this, |name, _| CODES.iter().position(|own| *own == name && !name.is_empty()).unwrap_or(0).into())),
];
