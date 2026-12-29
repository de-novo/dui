//! What waits for its turn: messages, failed images and timers on a clock that only they move.
use super::value::{Answer, Callback, Value};
use super::{address::Address, dom, events, host, missing};

pub enum Task {
    Message(u32),
    Image(u32),
}
pub struct Timer {
    id: u32,
    due: f64,
    function: Callback,
    every: Option<f64>,
    /// A frame callback gets the time.
    frame: bool,
}

const FRAME: f64 = 16.0;
/// The longest time that timers can move the clock, as in the document worker.
const HORIZON: f64 = 10_000.0;

fn add(function: Option<&Value>, delay: f64, repeat: bool, frame: bool) -> Answer {
    let Some(Value::Held(function)) = function else {
        return missing("timer without a function");
    };
    let delay = if delay > 0.0 { delay } else { 0.0 };
    dom(|dom| {
        dom.last_timer += 1;
        dom.timers.push(Timer {
            id: dom.last_timer,
            due: dom.now + delay,
            function: *function,
            every: repeat.then_some(delay),
            frame,
        });
        Ok(Value::Number(dom.last_timer.into()))
    })
}
/// `setTimeout` and `setInterval`.
pub fn timer(arguments: &[Value], repeat: bool) -> Answer {
    let delay = match arguments.get(1) {
        None | Some(Value::Undefined | Value::Null) => 0.0,
        Some(Value::Number(delay)) => *delay,
        Some(_) => return missing("timer delay that is no number"),
    };
    if arguments.len() > 2 {
        return missing("timer with arguments");
    }
    add(arguments.first(), delay, repeat, false)
}
pub fn frame(arguments: &[Value]) -> Answer {
    add(arguments.first(), FRAME, false, true)
}
pub fn clear(arguments: &[Value]) -> Answer {
    if let Some(Value::Number(id)) = arguments.first() {
        dom(|dom| dom.timers.retain(|timer| f64::from(timer.id) != *id));
    }
    Ok(Value::Undefined)
}

/// Runs the next task, or else the next timer. True while there was one.
pub fn next() -> Answer {
    match dom(|dom| dom.tasks.pop_front()) {
        Some(Task::Message(port)) => events::message(port)?,
        Some(Task::Image(image)) => {
            let path = dom(|dom| {
                let src = dom.get(image)?.attribute("src").unwrap_or_default();
                Address::parse(src, Some(&dom.address)).map(|address| address.path)
            })?;
            if host(|host| host.file(&path))?.is_some() {
                return missing(&format!("image {path}, which the build has"));
            }
            events::failed(image)?;
        }
        None => {
            let timer = dom(|dom| {
                let first = dom.timers.iter().enumerate();
                let first =
                    first.min_by(|(_, a), (_, b)| a.due.total_cmp(&b.due).then(a.id.cmp(&b.id)));
                let mut timer = dom.timers.remove(first?.0);
                dom.now = dom.now.max(timer.due);
                let call = (timer.function, timer.frame, dom.now);
                if let Some(every) = timer.every {
                    timer.due = dom.now + every.max(1.0);
                    dom.timers.push(timer);
                }
                Some(call)
            });
            let Some((function, frame, now)) = timer else {
                return Ok(Value::Bool(false));
            };
            if now > HORIZON {
                return missing("timer that goes on after ten seconds");
            }
            let time = [Value::Number(now)];
            host(|host| host.call(function, None, if frame { &time } else { &[] }))?;
        }
    }
    Ok(Value::Bool(true))
}
