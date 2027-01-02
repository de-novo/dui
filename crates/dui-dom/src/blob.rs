//! The bytes of `Blob` and `File` (File API, sections 3 and 4). They never change.
use super::members::{Kind::*, Member};
use super::value::{Answer, Value};
use super::{Object, dom, host, illegal};
use std::ops::Range;
use std::rc::Rc;

#[derive(Clone)]
pub struct Blob {
    /// A slice shares them with the blob it is from.
    all: Rc<[u8]>,
    range: Range<usize>,
    kind: String,
    /// The name and the date of a `File`.
    file: Option<(String, f64)>,
}

/// What comes before each part that a constructor gets: 0 for bytes or one of the next two, and
/// its size or its handle.
const HEAD: usize = 5;
const TEXT: u8 = 1;
const BLOB: u8 = 2;

impl Blob {
    fn new(all: Vec<u8>, kind: String, file: Option<(String, f64)>) -> Self {
        Self {
            range: 0..all.len(),
            all: all.into(),
            kind,
            file,
        }
    }
    pub fn interface(&self) -> &'static str {
        if self.file.is_some() { "File" } else { "Blob" }
    }
    fn bytes(&self) -> &[u8] {
        &self.all[self.range.clone()]
    }
}

fn blob<T>(id: u32, read: impl FnOnce(&Blob) -> T) -> Answer<T> {
    dom(|dom| match dom.object(id) {
        Some(Object::Blob(blob)) => Ok(read(blob)),
        _ => illegal(),
    })
}
fn add(blob: Blob) -> Answer {
    Ok(Value::Object(dom(|dom| dom.add(Object::Blob(blob)))))
}
/// All bytes, for the host.
pub fn bytes(id: u32) -> Answer {
    blob(id, |blob| Value::Bytes(blob.bytes().into()))
}
/// What a form has for a file field that nobody filled (HTML, constructing the entry list).
pub fn empty_file() -> Answer<Object> {
    let kind = "application/octet-stream".into();
    let file = (String::new(), host()?.date().trunc());
    Ok(Object::Blob(Blob::new(Vec::new(), kind, Some(file))))
}

pub fn size(id: u32) -> Answer<usize> {
    blob(id, |blob| blob.range.len())
}
/// Its type.
pub fn kind(id: u32) -> Answer<String> {
    blob(id, |blob| blob.kind.clone())
}

/// The same file, or a new one with the bytes of a blob or with another name.
pub fn as_file(id: u32, name: Option<&str>) -> Answer {
    let own = blob(id, Clone::clone)?;
    if own.file.is_some() && name.is_none() {
        return Ok(Value::Object(id));
    }
    let date = match own.file {
        Some((_, date)) => date,
        None => host()?.date().trunc(),
    };
    let file = Some((name.unwrap_or("blob").to_owned(), date));
    add(Blob { file, ..own })
}

/// A type with a character outside of printable ASCII is none.
fn media_type(text: &str) -> String {
    let is_plain = text.bytes().all(|byte| matches!(byte, b' '..=b'~'));
    if is_plain {
        text.to_ascii_lowercase()
    } else {
        String::new()
    }
}
/// The bytes of all parts. With `native` each line of a text ends as on the system, which is that
/// of the browsers on Linux and macOS.
fn join(mut parts: &[u8], native: bool) -> Answer<Vec<u8>> {
    let mut all = Vec::with_capacity(parts.len());
    while let Some((&[kind, a, b, c, d], rest)) = parts.split_first_chunk::<HEAD>() {
        let number = u32::from_le_bytes([a, b, c, d]);
        if kind == BLOB {
            blob(number, |blob| all.extend_from_slice(blob.bytes()))?;
            parts = rest;
            continue;
        }
        let (own, rest) = rest.split_at(number as usize);
        parts = rest;
        if kind == TEXT && native {
            let mut last = 0;
            for &byte in own {
                if byte != b'\n' || last != b'\r' {
                    all.push(if byte == b'\r' { b'\n' } else { byte });
                }
                last = byte;
            }
        } else {
            all.extend_from_slice(own);
        }
    }
    Ok(all)
}
/// The number that Web IDL makes of a `long long`.
fn whole(number: f64) -> f64 {
    const ALL: f64 = 18_446_744_073_709_551_616.0;
    if !number.is_finite() {
        return 0.0;
    }
    let rest = number.trunc() % ALL;
    // Without the sign of a zero.
    (if rest >= ALL / 2.0 {
        rest - ALL
    } else if rest < -ALL / 2.0 {
        rest + ALL
    } else {
        rest
    }) + 0.0
}
/// Reads the options in the order of Web IDL: those of a blob, then the date of a file.
fn construct(parts: &Value, name: Option<&Value>, options: &Value) -> Answer {
    let host = host()?;
    let (mut endings, mut kind, mut date) = (Value::Undefined, Value::Undefined, Value::Undefined);
    if let Value::Held(options) = options {
        endings = host.property(*options, "endings", 'S')?;
        if !matches!(endings.text(), "" | "native" | "transparent") || endings == "".into() {
            return Err("TypeError: 'endings' is not a value of EndingType.".into());
        }
        kind = host.property(*options, "type", 'S')?;
        if name.is_some() {
            date = host.property(*options, "lastModified", 'E')?;
        }
    }
    let all = match parts {
        Value::Bytes(parts) => join(parts, endings.text() == "native")?,
        _ => Vec::new(),
    };
    let file = name.map(|name| {
        let date = match date {
            Value::Number(date) => whole(date),
            _ => host.date().trunc(),
        };
        (name.text().to_owned(), date)
    });
    add(Blob::new(all, media_type(kind.text()), file))
}
/// Where a slice begins or ends. A number below zero counts from the end.
fn place(value: &Value, otherwise: usize, size: usize) -> usize {
    let Value::Number(number) = value else {
        return otherwise;
    };
    // `[Clamp]` rounds to the nearest and takes 0 for no number.
    let number = if number.is_nan() {
        0.0
    } else {
        number.round_ties_even()
    };
    let from = if number < 0.0 { size as f64 } else { 0.0 };
    (from + number).clamp(0.0, size as f64) as usize
}
fn slice(id: u32, args: &[Value]) -> Answer {
    let part = blob(id, |blob| {
        let size = blob.range.len();
        let start = place(&args[0], 0, size);
        let end = place(&args[1], size, size).max(start);
        let from = blob.range.start;
        Blob {
            all: Rc::clone(&blob.all),
            range: from + start..from + end,
            kind: media_type(args[2].text()),
            file: None,
        }
    })?;
    add(part)
}
fn file(id: u32, read: impl FnOnce(&(String, f64)) -> Value) -> Answer {
    blob(id, |blob| blob.file.as_ref().map(read))?.map_or_else(illegal, Ok)
}

#[rustfmt::skip]
pub const MEMBERS: &[Member] = &[
    Member("Blob", "", "PD", New, |_, a| construct(&a[0], None, &a[1])),
    Member("Blob", "size", "", Get, |id, _| size(id).map(|size| Value::Number(size as f64))),
    Member("Blob", "type", "", Get, |id, _| kind(id).map(Value::Text)),
    Member("Blob", "slice", "EES", Call, slice),
    Member("File", "", "psD", New, |_, a| construct(&a[0], Some(&a[1]), &a[2])),
    Member("File", "name", "", Get, |id, _| file(id, |(name, _)| name.clone().into())),
    Member("File", "lastModified", "", Get, |id, _| file(id, |(_, date)| Value::Number(*date))),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_types_and_dates_follow_their_standards() {
        let parts = b"\x01\x06\0\0\0a\r\nb\rc\0\x01\0\0\0\r";
        assert_eq!(join(parts, true), Ok(b"a\nb\nc\r".to_vec()));
        assert_eq!(join(parts, false), Ok(b"a\r\nb\rc\r".to_vec()));
        assert_eq!(media_type("Text/Plain; A=B"), "text/plain; a=b");
        assert_eq!(media_type("text/\u{e4}"), "");
        assert_eq!(whole(-1.5), -1.0);
        assert_eq!(whole(f64::INFINITY), 0.0);
        assert_eq!(
            whole(9_223_372_036_854_775_808.0),
            -9_223_372_036_854_775_808.0
        );
    }
}
