//! The words that `next dev` says over the connection of its hot reload, as Next.js 16.4 has them.
//! A page of it starts its client part only after the last of them.

use base64::{Engine as _, engine::general_purpose::STANDARD};
use std::{
    io::Write as _,
    net::TcpStream,
    process::{Command, Stdio},
};

/// The first byte of a message with debug data.
const DEBUG_DATA: u8 = 0;
const TEXT: u8 = 0x81;
const BINARY: u8 = 0x82;

/// The page that asks for `path`: Next.js names each document that it renders.
pub fn page_of(path: &str) -> Option<&str> {
    path.strip_prefix("/_next/hmr?id=")
}

/// Accepts the connection with this `key`. Only when it `is_first` of its document, the server
/// still has the debug data of `page`, and ends them with a message without data.
pub fn greet(stream: &mut TcpStream, key: &str, page: &str, is_first: bool) {
    let accepted = STANDARD.encode(sha1(&format!("{key}258EAFA5-E914-47DA-95CA-C5AB0DC85B11")));
    let head = format!(
        "HTTP/1.1 101 Switching Protocols\r\nupgrade: websocket\r\nconnection: upgrade\r\n\
         sec-websocket-accept: {accepted}\r\n\r\n"
    );
    let connected = r#"{"type":"turbopack-connected","data":{"sessionId":1,"hmrVersion":"1"}}"#;
    let mut words = head.into_bytes();
    words.extend(frame(TEXT, connected.as_bytes()));
    if is_first {
        for data in ["0:{\"name\":\"Page\"}\n", "1:{\"name\":\"Counter\"}\n", ""] {
            words.extend(frame(BINARY, &chunk(page, data)));
        }
    }
    let sync = r#"{"type":"sync","errors":[],"warnings":[],"hash":""}"#;
    words.extend(frame(TEXT, sync.as_bytes()));
    // The page may be gone by then.
    stream.write_all(&words).unwrap_or_default();
}

/// A word for all pages that none of them does anything for.
pub fn say_nothing_new(stream: &mut TcpStream) {
    let word = frame(TEXT, br#"{"type":"isrManifest","data":{}}"#);
    // The page may be gone by then.
    stream.write_all(&word).unwrap_or_default();
}

/// The kind of the message, the length of the name, the name and the data.
fn chunk(page: &str, data: &str) -> Vec<u8> {
    let length = u8::try_from(page.len()).expect("a short name");
    [&[DEBUG_DATA, length], page.as_bytes(), data.as_bytes()].concat()
}

/// One whole message.
fn frame(kind: u8, message: &[u8]) -> Vec<u8> {
    let length = u8::try_from(message.len()).expect("a short message");
    assert!(length < 126, "a longer message has another head");
    [&[kind, length], message].concat()
}

/// By the same program as the WebSocket server of the runtime's tests.
fn sha1(text: &str) -> Vec<u8> {
    let mut process = Command::new("openssl")
        .args(["dgst", "-sha1", "-binary"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("openssl");
    let mut input = process.stdin.take().expect("input");
    input.write_all(text.as_bytes()).expect("input");
    drop(input);
    process.wait_with_output().expect("digest").stdout
}
