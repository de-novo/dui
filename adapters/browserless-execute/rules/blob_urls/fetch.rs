//! Fetch §4.3, scheme fetch for blob URLs. Ranges in the header are
//! inclusive. All byte views returned to the host are half-open.
//! https://fetch.spec.whatwg.org/#scheme-fetch
use super::{BYTES, CLASSIC_ENTRY, FAILED, FETCH, LIMITED, OK, PARTIAL, READS, Store, UNAVAILABLE};
use std::ops::Range;

pub(super) struct Response {
    pub(super) status: u32,
    pub(super) bytes: Range<usize>,
    pub(super) metadata: String,
}

impl Store {
    pub(super) fn read(
        &mut self,
        owner: u32,
        id: u32,
        consumer: u32,
        input: Option<&str>,
        integrity: bool,
    ) -> Result<Response, (u32, &'static str)> {
        if self.reads >= READS {
            // Keep one unavailable fact after exhaustion. Further calls
            // cannot grow the ledger without bound.
            let code = if self.reads == READS {
                UNAVAILABLE
            } else {
                LIMITED
            };
            self.reads = READS + 1;
            return Err((code, "blob request count limit"));
        }
        self.reads += 1;
        let size = self
            .authorized(owner, id)
            .ok_or((FAILED, "blob URL unavailable"))?
            .size;
        let request = input.ok_or((UNAVAILABLE, "blob request metadata limit"))?;
        let range = if consumer != FETCH {
            if !script_type(request, consumer) {
                return Err((FAILED, "worker-script-type"));
            }
            None
        } else {
            let (method, range) = match request.split_once('\0') {
                Some((method, range)) => (method, Some(range)),
                None => (request, None),
            };
            if method != "GET" {
                return Err((FAILED, "blob URL requires GET"));
            }
            if integrity {
                return Err((UNAVAILABLE, "blob integrity check unavailable"));
            }
            range
        };
        let response = if let Some(header) = range {
            let bytes = single_range(header, size).ok_or((FAILED, "invalid blob byte range"))?;
            Response {
                status: PARTIAL,
                metadata: format!(
                    "Partial Content\0bytes {}-{}/{size}",
                    bytes.start,
                    bytes.end - 1
                ),
                bytes,
            }
        } else {
            Response {
                status: OK,
                bytes: 0..size,
                metadata: "OK".into(),
            }
        };
        if response.bytes.len() > BYTES - self.delivered {
            return Err((UNAVAILABLE, "blob response byte limit"));
        }
        self.delivered += response.bytes.len();
        Ok(response)
    }
}

// File API §3.3. A Blob can carry ASCII that is not a parsable media
// type. Only failure while parsing the essence rejects the whole type.
// https://mimesniff.spec.whatwg.org/#parse-a-mime-type
pub(super) fn parsable_type(mime: &str) -> bool {
    fn token(value: &str) -> bool {
        !value.is_empty()
            && value
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&b))
    }
    let essence = mime.split_once(';').map_or(mime, |(s, _)| s).trim_ascii();
    essence
        .split_once('/')
        .is_some_and(|(kind, sub)| token(kind) && token(sub))
}

// HTML exempts non-HTTP classic worker entries from the JavaScript
// MIME check. Fetch §2.10 still blocks media and CSV script responses.
// https://html.spec.whatwg.org/multipage/webappapis.html#fetch-a-classic-worker-script
fn script_type(mime: &str, consumer: u32) -> bool {
    if consumer != CLASSIC_ENTRY {
        return super::super::dedicated::javascript(mime.as_bytes());
    }
    let essence = mime.split_once(';').map_or(mime, |(s, _)| s).trim_ascii();
    !matches!(
        essence.split_once('/'),
        Some(("image" | "audio" | "video", _)) | Some(("text", "csv"))
    )
}

// https://fetch.spec.whatwg.org/#concept-range-parse
fn single_range(header: &str, size: usize) -> Option<Range<usize>> {
    let space = [' ', '\t'];
    let data = header
        .strip_prefix("bytes")?
        .trim_start_matches(space)
        .strip_prefix('=')?;
    let (first, last) = data.trim_start_matches(space).split_once('-')?;
    let first = first.trim_end_matches(space);
    let last = last.trim_start_matches(space);
    if first.is_empty() {
        let suffix = decimal(last)?;
        return (size != 0 && suffix != 0).then_some(size.saturating_sub(suffix)..size);
    }
    let start = decimal(first)?;
    let end = if last.is_empty() {
        size
    } else {
        decimal(last)?.saturating_add(1).min(size)
    };
    (start < end).then_some(start..end)
}

fn decimal(digits: &str) -> Option<usize> {
    // Very large decimal ends still identify a range ending at EOF.
    if digits.is_empty() || !digits.as_bytes().iter().all(u8::is_ascii_digit) {
        return None;
    }
    Some(digits.parse().unwrap_or(usize::MAX))
}
