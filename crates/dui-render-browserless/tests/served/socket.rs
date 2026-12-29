//! The few parts of a two-way connection (RFC 6455) that a short text needs.

use std::{
    io::{Read as _, Write as _},
    net::TcpStream,
    process::{Command, Stdio},
};

fn openssl(arguments: &[&str], input: &[u8]) -> Vec<u8> {
    let mut process = Command::new("openssl")
        .args(arguments)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("openssl");
    let mut writer = process.stdin.take().expect("input");
    writer.write_all(input).expect("input");
    drop(writer);
    process.wait_with_output().expect("digest").stdout
}

/// The answer to the `key` of a handshake (§4.2.2).
pub(super) fn accept(key: &str) -> String {
    let text = format!("{key}258EAFA5-E914-47DA-95CA-C5AB0DC85B11");
    let digest = openssl(&["dgst", "-sha1", "-binary"], text.as_bytes());
    String::from_utf8(openssl(&["base64", "-A"], &digest)).expect("base64")
}

/// The next text of the page; nothing when it closed the connection. A page masks what it sends.
pub(super) fn read(stream: &mut TcpStream) -> Option<String> {
    let mut head = [0; 6];
    stream.read_exact(&mut head).ok()?;
    let length = usize::from(head[1] & 0x7f);
    assert!(length < 126, "a short text");
    let mut text = vec![0; length];
    stream.read_exact(&mut text).ok()?;
    if head[0] != 0x81 {
        return None;
    }
    for (at, byte) in text.iter_mut().enumerate() {
        *byte ^= head[2 + at % 4];
    }
    String::from_utf8(text).ok()
}

pub(super) fn frame(text: &str) -> Vec<u8> {
    let length = u8::try_from(text.len()).expect("a short text");
    assert!(length < 126, "a short text");
    [&[0x81, length], text.as_bytes()].concat()
}
