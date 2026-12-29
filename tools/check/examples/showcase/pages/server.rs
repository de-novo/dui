//! Serve static files on a private ephemeral loopback port for the verifier.
use crate::Result;
use std::{
    fs,
    io::{BufRead, BufReader, Write},
    net::{TcpListener, TcpStream},
    path::{Path, PathBuf},
    thread,
    time::Duration,
};

pub(super) fn local(root: &Path, path: &str) -> Result<PathBuf> {
    let mut bytes = path.bytes();
    let mut decoded = vec![];
    while let Some(b) = bytes.next() {
        decoded.push(if b == b'%' {
            let pair = [
                bytes.next().ok_or("Invalid escape")?,
                bytes.next().ok_or("Invalid escape")?,
            ];
            u8::from_str_radix(std::str::from_utf8(&pair)?, 16)?
        } else {
            b
        });
    }
    let rel = String::from_utf8(decoded)?;
    let mut target = root.join(rel.trim_start_matches('/'));
    if rel.ends_with('/') || rel.is_empty() {
        target.push("index.html")
    }
    let file = target.canonicalize()?;
    ensure!(
        file.starts_with(root) && file.is_file(),
        "Missing local file {path}"
    );
    Ok(file)
}
fn serve(mut stream: TcpStream, root: &Path) -> Result {
    stream.set_read_timeout(Some(Duration::from_secs(10)))?;
    stream.set_write_timeout(Some(Duration::from_secs(30)))?;
    let mut reader = BufReader::new(&stream);
    let mut line = String::new();
    reader.read_line(&mut line)?;
    let mut parts = line.split_whitespace();
    let method = parts.next().ok_or("Missing method")?;
    let path = parts
        .next()
        .ok_or("Missing path")?
        .split('?')
        .next()
        .ok_or("Empty path")?;
    let mut header = String::new();
    loop {
        header.clear();
        if reader.read_line(&mut header)? == 0 || header.trim().is_empty() {
            break;
        }
    }
    let Ok(file) = local(root, path) else {
        stream.write_all(
            b"HTTP/1.1 404 Not Found\r\nConnection: close\r\nContent-Length: 0\r\n\r\n",
        )?;
        return Ok(());
    };
    let mime = match file.extension().and_then(|s| s.to_str()).unwrap_or("") {
        "wasm" => "application/wasm",
        "html" => "text/html; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "js" | "mjs" => "application/javascript; charset=utf-8",
        "json" => "application/json; charset=utf-8",
        "png" => "image/png",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        _ => "application/octet-stream",
    };
    let mut data = fs::File::open(file)?;
    write!(
        stream,
        "HTTP/1.1 200 OK\r\nContent-Type: {mime}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        data.metadata()?.len()
    )?;
    if method != "HEAD" {
        std::io::copy(&mut data, &mut stream)?;
    }
    Ok(())
}
pub(super) fn start(root: &Path) -> Result<u16> {
    let listener = TcpListener::bind(("127.0.0.1", 0))?;
    let port = listener.local_addr()?.port();
    let dir = root.to_owned();
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let root = dir.clone();
            thread::spawn(move || {
                let _ = serve(stream, &root);
            });
        }
    });
    Ok(port)
}
