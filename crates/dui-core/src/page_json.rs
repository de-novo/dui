//! Reads JSON that holds the elements of a page. Every reader of such a document uses this, so
//! that a page which one of them opens is opened by all.

use serde::de::{DeserializeOwned, Error as _};

/// How many elements inside each other dui supports. Each one needs stack in the reader, the
/// layout and the drawing, also in the browser.
pub const MOST_ELEMENTS: usize = 250;

/// The levels of JSON for that: an element is a record in a list, and what surrounds the page and
/// what an element holds itself take a few more.
const MOST_LEVELS: usize = 2 * MOST_ELEMENTS + 32;

/// How deep the lists and records of a JSON text nest. It uses no stack, so it can look at any
/// text before a reader does that needs some for each level.
fn levels(json: &[u8]) -> usize {
    let (mut now, mut most, mut is_quoted, mut is_escaped) = (0usize, 0, false, false);
    for byte in json {
        match byte {
            _ if is_escaped => is_escaped = false,
            b'\\' => is_escaped = is_quoted,
            b'"' => is_quoted = !is_quoted,
            b'[' | b'{' if !is_quoted => {
                now += 1;
                most = most.max(now);
            }
            b']' | b'}' if !is_quoted => now = now.saturating_sub(1),
            _ => {}
        }
    }
    most
}

/// Reads one document. A page that is nested too deep is refused with a reason that names the
/// limit.
pub fn from_slice<T: DeserializeOwned>(json: &[u8]) -> serde_json::Result<T> {
    if levels(json) > MOST_LEVELS {
        return Err(serde_json::Error::custom(format!(
            "the page is nested too deep: dui supports {MOST_ELEMENTS} elements inside each other"
        )));
    }
    let mut reader = serde_json::Deserializer::from_slice(json);
    reader.disable_recursion_limit();
    let document = T::deserialize(&mut reader)?;
    reader.end()?;
    Ok(document)
}

/// The same for a text.
pub fn from_str<T: DeserializeOwned>(json: &str) -> serde_json::Result<T> {
    from_slice(json.as_bytes())
}
