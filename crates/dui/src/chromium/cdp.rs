//! Owns writing DevTools commands and reading messages, with their timeouts and errors.

use super::Result;
use serde_json::{Value, json};
use std::{
    io::{BufRead, Write},
    os::unix::net::UnixStream,
    time::Duration,
};

/// How long one Chrome DevTools command may wait for its answer.
pub(super) const CDP_TIMEOUT: Duration = Duration::from_secs(15);

fn is_cdp_timeout_error(error: &std::io::Error) -> bool {
    matches!(
        error.kind(),
        std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
    )
}

fn is_cdp_disconnect_error(error: &std::io::Error) -> bool {
    matches!(
        error.kind(),
        std::io::ErrorKind::UnexpectedEof
            | std::io::ErrorKind::BrokenPipe
            | std::io::ErrorKind::ConnectionReset
            | std::io::ErrorKind::ConnectionAborted
    )
}

fn format_cdp_disconnect(method: &str) -> String {
    format!("Chromium disconnected during {method}")
}

fn format_cdp_io_error(method: &str, timeout: Duration, error: &std::io::Error) -> String {
    if is_cdp_timeout_error(error) {
        format!(
            "Chromium did not answer {method} within {} s",
            timeout.as_secs()
        )
    } else if is_cdp_disconnect_error(error) {
        format_cdp_disconnect(method)
    } else {
        format!("{method}: {error}")
    }
}

pub(super) fn cdp_read_timeout(stream: &UnixStream) -> Duration {
    stream.read_timeout().ok().flatten().unwrap_or(CDP_TIMEOUT)
}

fn cdp_write_timeout(stream: &UnixStream) -> Duration {
    stream.write_timeout().ok().flatten().unwrap_or(CDP_TIMEOUT)
}

pub(super) fn is_cdp_timeout_for(method: &str, message: &str) -> bool {
    message.starts_with(&format!("Chromium did not answer {method} within "))
        && message.ends_with(" s")
}

/// CDP commands are written from the capture loop and from live proxy workers.
pub(super) struct CdpWriter {
    pub(super) stream: std::sync::Mutex<UnixStream>,
    pub(super) next_id: std::sync::atomic::AtomicU64,
}

impl CdpWriter {
    pub(super) fn send(&self, session: Option<&str>, method: &str, params: Value) -> Result<u64> {
        let id = self
            .next_id
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed)
            + 1;
        let mut msg = json!({"id":id,"method":method,"params":params});
        if let Some(session) = session {
            msg["sessionId"] = json!(session);
        }
        let mut frame = serde_json::to_vec(&msg).map_err(|e| format!("{method}: {e}"))?;
        frame.push(0);
        let mut stream = self
            .stream
            .lock()
            .map_err(|_| format!("{method}: CDP writer poisoned"))?;
        let timeout = cdp_write_timeout(&stream);
        stream
            .write_all(&frame)
            .map_err(|e| format_cdp_io_error(method, timeout, &e))?;
        Ok(id)
    }
}

/// Read one NUL-terminated CDP frame without discarding a partial frame when the socket
/// times out. `BufReader` bytes are consumed only once they are copied into `pending`.
fn read_cdp_frame<R: BufRead>(reader: &mut R, pending: &mut Vec<u8>) -> std::io::Result<Vec<u8>> {
    loop {
        let (consume, complete) = {
            let available = match reader.fill_buf() {
                Ok(bytes) => bytes,
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(error) => return Err(error),
            };
            if available.is_empty() {
                pending.clear();
                return Ok(Vec::new());
            }
            if let Some(end) = available.iter().position(|byte| *byte == 0) {
                pending.extend_from_slice(&available[..end]);
                (end + 1, true)
            } else {
                pending.extend_from_slice(available);
                (available.len(), false)
            }
        };
        reader.consume(consume);
        if complete {
            return Ok(std::mem::take(pending));
        }
    }
}

pub(super) fn read_cdp_message<R: BufRead>(
    method: &str,
    timeout: Duration,
    reader: &mut R,
    pending: &mut Vec<u8>,
) -> Result<Value> {
    let bytes =
        read_cdp_frame(reader, pending).map_err(|e| format_cdp_io_error(method, timeout, &e))?;
    if bytes.is_empty() {
        return Err(format_cdp_disconnect(method).into());
    }
    serde_json::from_slice(&bytes).map_err(|e| format!("{method}: {e}").into())
}

#[cfg(test)]
mod tests {
    use crate::chromium::{
        cdp::{
            CDP_TIMEOUT, CdpWriter, cdp_read_timeout, is_cdp_timeout_for, read_cdp_frame,
            read_cdp_message,
        },
        startup::CDP_STARTUP_TIMEOUT,
    };
    use serde_json::json;

    #[test]
    fn startup_timeout_classification_is_scoped_to_the_startup_probe() {
        assert!(is_cdp_timeout_for(
            "Browser.getVersion",
            "Chromium did not answer Browser.getVersion within 5 s"
        ));
        assert!(!is_cdp_timeout_for(
            "Browser.getVersion",
            "Chromium did not answer Target.createBrowserContext within 15 s"
        ));
        assert!(!is_cdp_timeout_for(
            "Browser.getVersion",
            "Chromium disconnected during Browser.getVersion"
        ));
        assert!(!is_cdp_timeout_for(
            "Browser.getVersion",
            "Browser.getVersion: invalid JSON"
        ));
    }

    #[test]
    fn cdp_frame_reader_preserves_partial_frames_across_timeouts() {
        use std::io::Write;
        let (mut writer, socket) = std::os::unix::net::UnixStream::pair().expect("socket pair");
        socket
            .set_read_timeout(Some(std::time::Duration::from_millis(20)))
            .expect("read timeout");
        let mut reader = std::io::BufReader::new(socket);
        let mut pending = Vec::new();
        writer
            .write_all(br#"{"id":1"#)
            .expect("first frame fragment");
        let error = read_cdp_frame(&mut reader, &mut pending).expect_err("partial frame waits");
        assert!(matches!(
            error.kind(),
            std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
        ));
        assert_eq!(pending, br#"{"id":1"#);
        writer
            .write_all(b",\"result\":{}}\0")
            .expect("rest of frame");
        let frame = read_cdp_frame(&mut reader, &mut pending).expect("complete frame");
        assert_eq!(frame, br#"{"id":1,"result":{}}"#);
        assert!(pending.is_empty());
    }

    struct ScriptedBufRead {
        steps: std::collections::VecDeque<std::io::Result<Vec<u8>>>,
        current: Vec<u8>,
        offset: usize,
    }

    impl ScriptedBufRead {
        fn new(steps: impl IntoIterator<Item = std::io::Result<Vec<u8>>>) -> Self {
            Self {
                steps: steps.into_iter().collect(),
                current: Vec::new(),
                offset: 0,
            }
        }
    }

    impl std::io::Read for ScriptedBufRead {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            let available = std::io::BufRead::fill_buf(self)?;
            let count = available.len().min(buf.len());
            buf[..count].copy_from_slice(&available[..count]);
            std::io::BufRead::consume(self, count);
            Ok(count)
        }
    }

    impl std::io::BufRead for ScriptedBufRead {
        fn fill_buf(&mut self) -> std::io::Result<&[u8]> {
            if self.offset < self.current.len() {
                return Ok(&self.current[self.offset..]);
            }
            self.current.clear();
            self.offset = 0;
            match self.steps.pop_front() {
                Some(Ok(chunk)) => {
                    self.current = chunk;
                    Ok(&self.current)
                }
                Some(Err(error)) => Err(error),
                None => Ok(&[]),
            }
        }

        fn consume(&mut self, amt: usize) {
            self.offset = (self.offset + amt).min(self.current.len());
        }
    }

    #[test]
    fn cdp_read_timeout_names_method_and_configured_duration() {
        let mut pending = Vec::new();
        let mut would_block = ScriptedBufRead::new([Err(std::io::Error::new(
            std::io::ErrorKind::WouldBlock,
            "Resource temporarily unavailable",
        ))]);
        let err = read_cdp_message(
            "Page.captureScreenshot",
            CDP_TIMEOUT,
            &mut would_block,
            &mut pending,
        )
        .expect_err("would block times out")
        .to_string();
        assert_eq!(
            err,
            "Chromium did not answer Page.captureScreenshot within 15 s"
        );
        assert!(is_cdp_timeout_for("Page.captureScreenshot", &err));

        let mut timed_out = ScriptedBufRead::new([Err(std::io::Error::new(
            std::io::ErrorKind::TimedOut,
            "timed out",
        ))]);
        let err = read_cdp_message(
            "Browser.getVersion",
            CDP_STARTUP_TIMEOUT,
            &mut timed_out,
            &mut pending,
        )
        .expect_err("timed out error")
        .to_string();
        assert_eq!(err, "Chromium did not answer Browser.getVersion within 5 s");
        assert!(is_cdp_timeout_for("Browser.getVersion", &err));

        let (_peer, socket) = std::os::unix::net::UnixStream::pair().expect("socket pair");
        socket
            .set_read_timeout(Some(CDP_TIMEOUT))
            .expect("set read timeout");
        socket.set_nonblocking(true).expect("set nonblocking");
        let timeout = cdp_read_timeout(&socket);
        assert_eq!(timeout, CDP_TIMEOUT);
        let mut reader = std::io::BufReader::new(socket);
        let err = read_cdp_message(
            "Target.createBrowserContext",
            timeout,
            &mut reader,
            &mut pending,
        )
        .expect_err("nonblocking empty pipe returns EAGAIN")
        .to_string();
        assert_eq!(
            err,
            "Chromium did not answer Target.createBrowserContext within 15 s"
        );
    }

    #[test]
    fn cdp_disconnect_and_eof_name_method() {
        use std::io::Write;

        let mut pending = Vec::new();
        let (peer, socket) = std::os::unix::net::UnixStream::pair().expect("socket pair");
        drop(peer);
        let mut reader = std::io::BufReader::new(socket);
        let err = read_cdp_message("Page.navigate", CDP_TIMEOUT, &mut reader, &mut pending)
            .expect_err("closed pipe disconnects")
            .to_string();
        assert_eq!(err, "Chromium disconnected during Page.navigate");

        let (mut peer, socket) = std::os::unix::net::UnixStream::pair().expect("socket pair");
        peer.write_all(br#"{"id":1"#).expect("partial frame");
        drop(peer);
        let mut reader = std::io::BufReader::new(socket);
        let err = read_cdp_message("Runtime.evaluate", CDP_TIMEOUT, &mut reader, &mut pending)
            .expect_err("truncated frame before EOF disconnects")
            .to_string();
        assert_eq!(err, "Chromium disconnected during Runtime.evaluate");
        assert!(pending.is_empty());

        for (kind, method) in [
            (std::io::ErrorKind::UnexpectedEof, "Target.attachToTarget"),
            (std::io::ErrorKind::BrokenPipe, "Page.captureScreenshot"),
            (std::io::ErrorKind::ConnectionReset, "Browser.getVersion"),
        ] {
            let mut reader = ScriptedBufRead::new([Err(std::io::Error::new(kind, "closed"))]);
            let err = read_cdp_message(method, CDP_TIMEOUT, &mut reader, &mut pending)
                .expect_err("io disconnect names method")
                .to_string();
            assert_eq!(err, format!("Chromium disconnected during {method}"));
        }

        let (peer, socket) = std::os::unix::net::UnixStream::pair().expect("socket pair");
        drop(peer);
        let writer = CdpWriter {
            stream: std::sync::Mutex::new(socket),
            next_id: Default::default(),
        };
        let err = writer
            .send(None, "Page.navigate", json!({"url": "about:blank"}))
            .expect_err("write to closed pipe disconnects")
            .to_string();
        assert_eq!(err, "Chromium disconnected during Page.navigate");
    }

    #[test]
    fn cdp_message_reader_retries_interrupted_and_names_method_on_malformed_json() {
        let mut pending = Vec::new();
        let mut reader = ScriptedBufRead::new([
            Err(std::io::Error::new(
                std::io::ErrorKind::Interrupted,
                "interrupted",
            )),
            Ok(br#"{"id":7,"result":{"ok":true}}"#.to_vec()),
            Ok(vec![0]),
        ]);
        let msg = read_cdp_message("Browser.getVersion", CDP_TIMEOUT, &mut reader, &mut pending)
            .expect("retries interrupted read");
        assert_eq!(msg, json!({"id": 7, "result": {"ok": true}}));

        let mut malformed = ScriptedBufRead::new([Ok(b"not-json\0".to_vec())]);
        let err = read_cdp_message(
            "Runtime.evaluate",
            CDP_TIMEOUT,
            &mut malformed,
            &mut pending,
        )
        .expect_err("invalid JSON fails")
        .to_string();
        assert!(err.starts_with("Runtime.evaluate: "), "{err}");
    }
}
