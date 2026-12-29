//! Server-sent events arrive as decoded DOM strings. A CR terminates its
//! line immediately. A following LF, even in the next chunk, belongs to it.
use super::utf16;
use std::{cell::RefCell, collections::BTreeMap};

#[derive(Default)]
struct Parser {
    started: bool,
    after_return: bool,
    line: Vec<u16>,
    kind: Vec<u16>,
    data: Vec<u16>,
    id: Vec<u16>,
    last_id: Vec<u16>,
    retry: Option<f64>,
}

impl Parser {
    fn push(&mut self, text: &[u16], mut emit: impl FnMut(&[u16], &[u16], &[u16])) {
        for &unit in text {
            if !self.started {
                self.started = true;
                if unit == 0xfeff {
                    continue;
                }
            }
            if std::mem::take(&mut self.after_return) && unit == 10 {
                continue;
            }
            if unit != 10 && unit != 13 {
                self.line.push(unit);
                continue;
            }
            self.after_return = unit == 13;
            if self.line.is_empty() {
                self.last_id.clone_from(&self.id);
                if self.data.pop().is_some() {
                    emit(&self.kind, &self.data, &self.last_id);
                }
                self.data.clear();
                self.kind.clear();
            } else {
                self.field();
                self.line.clear();
            }
        }
    }
    fn field(&mut self) {
        let mut parts = self.line.splitn(2, |&c| c == 58);
        let name = parts.next().unwrap_or_default();
        let value = parts.next().unwrap_or_default();
        let value = value.strip_prefix(&[32]).unwrap_or(value);
        let is = |key: &str| name.iter().copied().eq(key.encode_utf16());
        if is("data") {
            self.data.extend_from_slice(value);
            self.data.push(10);
        } else if is("event") {
            self.kind.clear();
            self.kind.extend_from_slice(value)
        } else if is("id") && !value.contains(&0) {
            self.id.clear();
            self.id.extend_from_slice(value)
        } else if is("retry") && !value.is_empty() && value.iter().all(|c| (48..=57).contains(c)) {
            self.retry = String::from_utf16_lossy(value).parse().ok();
        }
    }
    fn reset(&mut self) {
        self.line.clear();
        self.kind.clear();
        self.data.clear();
        self.started = false;
        self.after_return = false;
    }
}

// Serialize directly as UTF-16. Escaping only JSON syntax and controls
// keeps isolated surrogates intact when the host calls JSON.parse.
fn quoted(out: &mut Vec<u16>, units: &[u16]) {
    out.push(34);
    for &c in units {
        match c {
            34 | 92 => out.extend([92, c]),
            0..=31 => out.extend(format!("\\u{c:04x}").encode_utf16()),
            _ => out.push(c),
        }
    }
    out.push(34);
}
#[derive(Default)]
struct Streams {
    last: u32,
    active: BTreeMap<u32, Parser>,
    output: Vec<u16>,
}
thread_local! {static STREAMS:RefCell<Streams>=RefCell::default();}

#[unsafe(no_mangle)]
pub extern "C" fn dui_stream_start() -> u32 {
    STREAMS.with_borrow_mut(|streams| {
        streams.last = streams.last.wrapping_add(1);
        let id = streams.last;
        streams.active.insert(id, Parser::default());
        id
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_stream_reset(handle: u32) {
    STREAMS.with_borrow_mut(|s| {
        if let Some(p) = s.active.get_mut(&handle) {
            p.reset()
        }
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_stream_close(handle: u32) {
    STREAMS.with_borrow_mut(|s| {
        s.active.remove(&handle);
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_stream_push(handle: u32) -> usize {
    STREAMS.with_borrow_mut(|s| {
        let out = &mut s.output;
        out.clear();
        out.push(91);
        if let Some(parser) = s.active.get_mut(&handle) {
            utf16::read(|text| {
                parser.push(text, |kind, data, id| {
                    if out.len() > 1 {
                        out.push(44)
                    }
                    out.extend(r#"{"type":"#.encode_utf16());
                    if kind.is_empty() {
                        out.extend(r#""message""#.encode_utf16());
                    } else {
                        quoted(out, kind)
                    }
                    out.extend(r#","data":"#.encode_utf16());
                    quoted(out, data);
                    out.extend(r#","lastEventId":"#.encode_utf16());
                    quoted(out, id);
                    out.push(125);
                })
            });
        }
        out.push(93);
        out.len()
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_stream_result() -> *const u16 {
    STREAMS.with_borrow(|s| s.output.as_ptr())
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_stream_last_id(handle: u32) -> usize {
    STREAMS.with_borrow_mut(|s| {
        s.output.clear();
        if let Some(p) = s.active.get(&handle) {
            s.output.extend_from_slice(&p.last_id)
        }
        s.output.len()
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_stream_retry(handle: u32) -> f64 {
    STREAMS.with_borrow(|s| s.active.get(&handle).and_then(|p| p.retry).unwrap_or(-1.))
}
#[cfg(test)]
mod tests;
