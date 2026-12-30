//! The framed pipe a running worker uses to ask the host for one live layout.

use serde_json::Value;
use std::io::ErrorKind;

#[cfg(not(test))]
#[path = "../../../adapters/browserless-execute/rules/rectangles/wire.rs"]
mod wire;
#[cfg(test)]
use crate::worker_rules::rectangles::wire;

// The frame cap also applies to compressed requests. Never allocate an
// unbounded decoded document, even when the compressed frame is tiny.
pub(crate) fn decode_snapshot(request: &[u8]) -> Option<Value> {
    if let Some(payload) = request.strip_prefix(&[0]) {
        let decoded =
            miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(payload, wire::DECODED).ok()?;
        serde_json::from_slice(&decoded).ok()
    } else {
        serde_json::from_slice(request).ok()
    }
}

/// The bytes of a request of `len` bytes.
pub(crate) fn request(from_worker: &mut impl std::io::Read, len: u32) -> std::io::Result<Vec<u8>> {
    let len = len as usize;
    if len > wire::FRAME {
        return Err(std::io::Error::from(ErrorKind::InvalidData));
    }
    let mut request = vec![0; len];
    from_worker.read_exact(&mut request)?;
    Ok(request)
}

/// Answers a request. An answer that is too large is none.
pub(crate) fn reply(
    to_worker: &mut impl std::io::Write,
    answer: Option<&Value>,
) -> std::io::Result<()> {
    let reply = answer
        .and_then(|answer| serde_json::to_vec(answer).ok())
        .filter(|bytes| bytes.len() <= wire::REPLY)
        .unwrap_or_default();
    to_worker.write_all(&(reply.len() as u32).to_be_bytes())?;
    to_worker.write_all(&reply)?;
    to_worker.flush()
}

/// Tells an open page which boxes it has by now, without a request.
pub(crate) fn notice(to_worker: &mut impl std::io::Write, boxes: &Value) -> std::io::Result<()> {
    to_worker.write_all(&wire::NOTICE.to_be_bytes())?;
    reply(to_worker, Some(boxes))
}

/// Why a run got no more layouts, as an open page names it too.
pub(crate) const LAYOUT_LIMIT: &str = "layout-limit";

/// What a finished exchange leaves.
#[derive(Debug, Default)]
pub(crate) struct Exchanged {
    /// What the worker wrote after its last request.
    pub(crate) output: Vec<u8>,
    pub(crate) refused: Option<&'static str>,
}

/// Answers a worker until it is done. After a request that is not answered, the worker reads the
/// end of its input instead of waiting. What it still writes is read and dropped, because a full
/// pipe would stop it. That ends with the worker, which the caller ends at its deadline.
pub(crate) fn answer_worker(
    mut from_worker: impl std::io::Read,
    to_worker: impl std::io::Write,
    measure: &mut dui_ports::ResizeMeasurement<'_>,
) -> Exchanged {
    match snapshot_exchange(&mut from_worker, to_worker, measure) {
        Ok(output) => Exchanged {
            output,
            refused: None,
        },
        Err(error) => {
            let _ = std::io::copy(&mut from_worker, &mut std::io::sink());
            Exchanged {
                output: Vec::new(),
                refused: (error.kind() == ErrorKind::QuotaExceeded).then_some(LAYOUT_LIMIT),
            }
        }
    }
}

// Only the host worker can issue these length-prefixed frames. The normal
// completion line starts with JSON and is drained without invoking layout.
pub(crate) fn snapshot_exchange(
    mut from_worker: impl std::io::Read,
    mut to_worker: impl std::io::Write,
    measure: &mut dui_ports::ResizeMeasurement<'_>,
) -> std::io::Result<Vec<u8>> {
    let mut header = [0; 4];
    from_worker.read_exact(&mut header)?;
    let mut output = Vec::new();
    // Count a compact, uncompressed rectangle as half a frame. Even
    // with twelve of them there is room for a full observer delivery.
    let mut units = wire::BUDGET;
    for _ in 0..wire::MAX_FRAMES {
        if header[0] != 0 {
            break;
        }
        let request = request(&mut from_worker, u32::from_be_bytes(header))?;
        let snapshot = decode_snapshot(&request);
        let compact = request.len() <= wire::COMPACT
            && request.first() != Some(&0)
            && snapshot.as_ref().is_some_and(|s| s["rectangle"] == true);
        units = units
            .checked_sub(if compact { 1 } else { 2 })
            .ok_or(ErrorKind::QuotaExceeded)?;
        let answer = snapshot.and_then(|snapshot| measure(&snapshot));
        reply(&mut to_worker, answer.as_ref())?;
        // A clean close has no next byte. A partial header is a truncated frame.
        match from_worker.read_exact(&mut header[..1]) {
            Ok(()) => from_worker.read_exact(&mut header[1..])?,
            Err(err) if err.kind() == ErrorKind::UnexpectedEof => return Ok(output),
            Err(err) => return Err(err),
        }
    }
    if header[0] == 0 {
        return Err(std::io::Error::from(ErrorKind::QuotaExceeded));
    }
    output.extend_from_slice(&header);
    drop(to_worker);
    from_worker.read_to_end(&mut output)?;
    Ok(output)
}
