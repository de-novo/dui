//! Error words are requested lazily from the host. A missing outside-range
//! message behaves differently from an invalid date with no format message.
use super::*;

pub(super) fn messages(v: &F) -> Option<F> {
    let entered = v.at("entered").items();
    let messages = v.at("messages");
    let mut slots = F::object([]);
    let mut numbers = F::object([]);
    if let Some(time) = v.field("time") {
        for (at, key) in ["hour", "minute"].iter().enumerate() {
            slots.put(key, slot(entered.get(at)?.clone()));
            if time.items().get(at) == Some(&F::Bool(false)) {
                numbers.put(&format!("{key}-error"), num(1.));
            }
        }
        if let Some(word) = messages.field("time") {
            slots.put("supporting-text", slot(word.clone()));
        }
    } else {
        for (at, word) in entered.iter().enumerate() {
            let end = if at == 0 { "" } else { "-end" };
            slots.put(&format!("text{end}"), slot(word.clone()));
            let message = messages.field(&at.to_string());
            if v.at("dates").items().get(at)?.number().is_none()
                || message.is_some()
                || (at == 0 && flag(v, "order"))
            {
                numbers.put(&format!("error{end}"), num(1.));
                if let Some(msg) = message {
                    slots.put(&format!("supporting-text{end}"), slot(msg.clone()));
                }
            }
        }
    }
    (!numbers.pairs().is_empty()).then(|| writes(slots, numbers))
}

pub(super) fn allowed(v: &F) -> Option<F> {
    if flag(v, "all") || v.string("name").map(last) == Some("AllDates") {
        return Some(F::object([]));
    }
    let mut out = F::object([]);
    for key in ["days", "years"] {
        if flag(v, key) {
            let values = v.at("answers").field(key)?;
            if !values.is_object() || !values.pairs().iter().all(|(_, v)| matches!(v, F::Bool(_))) {
                return None;
            }
            out.put(key, values.clone());
        }
    }
    (!out.pairs().is_empty()).then_some(out)
}

pub(super) fn timer(v: &F) -> Option<F> {
    let columns = v.string("columns")?;
    let mut slots = F::object([]);
    for (c, key) in [('h', "hour"), ('m', "minute"), ('s', "second")] {
        if !columns.contains(c) {
            continue;
        }
        let value = v.at("parts").at(key).number()?;
        let name = if c == 'h' && value != 1. {
            "hours"
        } else {
            key
        };
        let word = v.at("names").string(name)?;
        slots.put(key, slot(F::Text(format!("{} {word}", js_text(value)))));
    }
    Some(writes(slots, F::object([])))
}
