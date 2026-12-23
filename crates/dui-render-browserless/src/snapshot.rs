//! The framed pipe a running worker uses to ask the host for one live layout.

use serde_json::Value;
use std::io::ErrorKind;

// The frame cap also applies to compressed requests. Never allocate an
// unbounded decoded document, even when the compressed frame is tiny.
pub(crate) fn decode_snapshot(request: &[u8]) -> Option<Value> {
    if let Some(payload) = request.strip_prefix(&[0]) {
        let decoded =
            miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(payload, 8 * 1_048_576).ok()?;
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
    let mut units = 14usize;
    for _ in 0..13 {
        if header[0] != 0 {
            break;
        }
        let len = u32::from_be_bytes(header) as usize;
        if len > 1_048_576 {
            return Err(std::io::Error::from(ErrorKind::InvalidData));
        }
        let mut request = vec![0; len];
        from_worker.read_exact(&mut request)?;
        let snapshot = decode_snapshot(&request);
        let compact = len <= 524_288
            && request.first() != Some(&0)
            && snapshot.as_ref().is_some_and(|s| s["rectangle"] == true);
        units = units
            .checked_sub(if compact { 1 } else { 2 })
            .ok_or(ErrorKind::InvalidData)?;
        let reply = snapshot
            .and_then(|snapshot| measure(&snapshot))
            .and_then(|answer| serde_json::to_vec(&answer).ok())
            .filter(|bytes| bytes.len() <= 262_144)
            .unwrap_or_default();
        to_worker.write_all(&(reply.len() as u32).to_be_bytes())?;
        to_worker.write_all(&reply)?;
        match from_worker.read_exact(&mut header) {
            Ok(()) => {}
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
