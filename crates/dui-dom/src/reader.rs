//! `FileReader` (File API, section 6). A page shows a chosen picture or an imported text with it.
use super::members::{Kind::*, Member};
use super::value::{Answer, Value};
use super::{Object, blob, dom, events, free::Names, host, illegal, window::Task};

const LOADING: u8 = 1;
const DONE: u8 = 2;

pub enum How {
    Buffer,
    /// The label of an encoding, or an empty text.
    Text(String),
    Url,
    /// One character for each byte.
    Binary,
}
#[derive(Default)]
pub struct Reader {
    state: u8,
    read: Option<(u32, How)>,
    /// A task of an older read does nothing.
    count: u32,
    result: Option<Value>,
}
/// What the page hears of a read, each in a task of its own.
#[derive(Clone, Copy, PartialEq)]
pub enum Step {
    Start,
    Progress,
    End,
}

impl Reader {
    pub fn names(&self, names: &mut Names) {
        names
            .objects
            .extend(self.read.as_ref().map(|(blob, _)| blob));
        names.value(self.result.as_ref().unwrap_or(&Value::Null));
    }
}
fn reader<T>(id: u32, run: impl FnOnce(&mut Reader) -> T) -> Answer<T> {
    dom(|dom| match dom.objects.get_mut(id as usize) {
        Some(Object::Reader(reader)) => Ok(run(reader)),
        _ => illegal(),
    })
}

fn read(id: u32, given: &Value, how: How) -> Answer {
    let given = given.object().ok_or("TypeError: Expected a Blob.")?;
    let size = blob::size(given)?;
    let count = reader(id, |own| {
        if own.state == LOADING {
            return Err("InvalidStateError: The reader is reading already.".to_owned());
        }
        own.state = LOADING;
        own.result = None;
        own.read = Some((given, how));
        own.count += 1;
        Ok(own.count)
    })??;
    dom(|dom| {
        dom.later(Task::Read(id, count, Step::Start))?;
        if size > 0 {
            dom.later(Task::Read(id, count, Step::Progress))?;
        }
        dom.later(Task::Read(id, count, Step::End))
    })?;
    Ok(Value::Undefined)
}
fn abort(id: u32, _: &[Value]) -> Answer {
    let was_loading = reader(id, |own| {
        own.result = None;
        own.read = None;
        own.count += 1;
        let was_loading = own.state == LOADING;
        if was_loading {
            own.state = DONE;
        }
        was_loading
    })?;
    if was_loading {
        tell(id, "abort", 0)?;
        end(id, 0)?;
    }
    Ok(Value::Undefined)
}
fn tell(id: u32, name: &str, size: usize) -> Answer<()> {
    let size = Value::Number(size as f64);
    let fields = [
        ("lengthComputable", (size != Value::Number(0.0)).into()),
        ("loaded", size.clone()),
        ("total", size),
    ];
    events::fire(id, "ProgressEvent", name, false, false, &fields).map(drop)
}
/// A listener can start the next read. Then only that one ends.
fn end(id: u32, size: usize) -> Answer<()> {
    if reader(id, |own| own.state)? == LOADING {
        return Ok(());
    }
    tell(id, "loadend", size)
}
/// Runs a task of a read.
pub fn run(id: u32, count: u32, step: Step) -> Answer<()> {
    if reader(id, |own| own.count)? != count {
        return Ok(());
    }
    if step == Step::Start {
        return tell(id, "loadstart", 0);
    }
    if step == Step::Progress {
        let given = reader(id, |own| own.read.as_ref().map(|(blob, _)| *blob))?;
        return tell(id, "progress", given.map_or(Ok(0), blob::size)?);
    }
    let Some((given, how)) = reader(id, |own| own.read.take())? else {
        return Ok(());
    };
    let size = blob::size(given)?;
    let result = content(given, how)?;
    reader(id, |own| {
        own.state = DONE;
        own.result = Some(result);
    })?;
    tell(id, "load", size)?;
    end(id, size)
}
fn content(given: u32, how: How) -> Answer {
    let kind = blob::kind(given)?;
    let Value::Bytes(bytes) = blob::bytes(given)? else {
        return illegal();
    };
    match how {
        How::Buffer => host()?.buffer(bytes),
        How::Text(label) => {
            let host = host()?;
            decode_text(&label, &kind, |encoding| host.decode(&bytes, encoding))
        }
        How::Url => {
            let kind = if kind.is_empty() {
                "application/octet-stream"
            } else {
                &kind
            };
            Ok(format!("data:{kind};base64,{}", base64(&bytes)).into())
        }
        How::Binary => Ok(bytes
            .iter()
            .map(|byte| char::from(*byte))
            .collect::<String>()
            .into()),
    }
}
/// File API readAsText tries the explicit label, the Blob's charset, then UTF-8.
/// Only a missing or unknown encoding allows trying another one.
fn decode_text(
    label: &str,
    kind: &str,
    mut decode: impl FnMut(&str) -> Answer<Option<Value>>,
) -> Answer {
    for encoding in [label, charset(kind), "utf-8"] {
        if !encoding.is_empty()
            && let Some(text) = decode(encoding)?
        {
            return Ok(text);
        }
    }
    crate::missing("UTF-8 file decoding")
}

/// The encoding that a type names, or an empty text.
fn charset(kind: &str) -> &str {
    let mut parameters = kind
        .split(';')
        .skip(1)
        .filter_map(|one| one.split_once('='));
    let found = parameters.find(|(name, _)| name.trim() == "charset");
    found.map_or("", |(_, value)| value.trim().trim_matches('"'))
}
fn base64(bytes: &[u8]) -> String {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut text = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for part in bytes.chunks(3) {
        let at = |index: usize| u32::from(part.get(index).copied().unwrap_or(0));
        let all = at(0) << 16 | at(1) << 8 | at(2);
        for place in 0..4 {
            text.push(if place > part.len() {
                '='
            } else {
                char::from(LETTERS[(all >> (18 - 6 * place) & 63) as usize])
            });
        }
    }
    text
}

#[rustfmt::skip]
pub const MEMBERS: &[Member] = &[
    Member("FileReader", "", "", New, |_, _| Ok(Value::Object(dom(|dom| dom.add(Object::Reader(Reader::default())))))),
    Member("FileReader", "readyState", "", Get, |id, _| reader(id, |own| Value::Number(own.state.into()))),
    Member("FileReader", "result", "", Get, |id, _| reader(id, |own| own.result.clone().unwrap_or(Value::Null))),
    // Bytes that are here already can always be read.
    Member("FileReader", "error", "", Get, |id, _| reader(id, |_| Value::Null)),
    Member("FileReader", "abort", "", Call, abort),
    Member("FileReader", "readAsArrayBuffer", "o", Call, |id, a| read(id, &a[0], How::Buffer)),
    Member("FileReader", "readAsBinaryString", "o", Call, |id, a| read(id, &a[0], How::Binary)),
    Member("FileReader", "readAsDataURL", "o", Call, |id, a| read(id, &a[0], How::Url)),
    Member("FileReader", "readAsText", "oS", Call, |id, a| read(id, &a[0], How::Text(a[1].text().to_owned()))),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_decoder_error_does_not_try_the_next_label() {
        let mut seen = Vec::new();
        let result = decode_text("unknown", "text/plain;charset=latin1", |label| {
            seen.push(label.to_owned());
            if label == "unknown" {
                Ok(None)
            } else {
                Err("decoder failed".into())
            }
        });
        assert_eq!(result.expect_err("a host failure"), "decoder failed");
        assert_eq!(seen, ["unknown", "latin1"]);
    }

    #[test]
    fn bytes_become_padded_letters_and_a_type_names_its_encoding() {
        for (bytes, text) in [
            (&b""[..], ""),
            (b"f", "Zg=="),
            (b"fo", "Zm8="),
            (b"foo", "Zm9v"),
            (&[251, 255, 254, 0], "+//+AA=="),
        ] {
            assert_eq!(base64(bytes), text);
        }
        assert_eq!(charset("text/plain; a=b; charset=\"latin1\""), "latin1");
        assert_eq!(charset("text/plain"), "");
    }
}
