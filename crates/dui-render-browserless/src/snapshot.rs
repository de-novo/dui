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
        let len = u32::from_be_bytes(header) as usize;
        if len > wire::FRAME {
            return Err(std::io::Error::from(ErrorKind::InvalidData));
        }
        let mut request = vec![0; len];
        from_worker.read_exact(&mut request)?;
        let snapshot = decode_snapshot(&request);
        let compact = len <= wire::COMPACT
            && request.first() != Some(&0)
            && snapshot.as_ref().is_some_and(|s| s["rectangle"] == true);
        units = units
            .checked_sub(if compact { 1 } else { 2 })
            .ok_or(ErrorKind::InvalidData)?;
        let reply = snapshot
            .and_then(|snapshot| measure(&snapshot))
            .and_then(|answer| serde_json::to_vec(&answer).ok())
            .filter(|bytes| bytes.len() <= wire::REPLY)
            .unwrap_or_default();
        to_worker.write_all(&(reply.len() as u32).to_be_bytes())?;
        to_worker.write_all(&reply)?;
        // A clean close has no next byte. A partial header is a truncated frame.
        match from_worker.read_exact(&mut header[..1]) {
            Ok(()) => from_worker.read_exact(&mut header[1..])?,
            Err(err) if err.kind() == ErrorKind::UnexpectedEof => return Ok(output),
            Err(err) => return Err(err),
        }
    }
    if header[0] == 0 {
        return Err(std::io::Error::from(ErrorKind::InvalidData));
    }
    output.extend_from_slice(&header);
    drop(to_worker);
    from_worker.read_to_end(&mut output)?;
    Ok(output)
}
