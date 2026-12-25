//! A server that gives the path as the answer and loses some connections, for tests.

use super::ServedInput;
use std::{
    collections::BTreeMap,
    io::{Read as _, Write as _},
    net::TcpListener,
    thread,
};
use url::Url;

/// `drops` names how many connections for a path are lost before one is answered.
pub(crate) fn dropping(drops: &'static [(&'static str, usize)]) -> Url {
    let listener = TcpListener::bind("127.0.0.1:0").expect("listen");
    let origin = format!("http://{}/", listener.local_addr().expect("address"));
    thread::spawn(move || {
        let mut asked: BTreeMap<String, usize> = BTreeMap::new();
        for stream in listener.incoming() {
            let mut stream = stream.expect("connection");
            let mut head = [0; 2048];
            let length = stream.read(&mut head).expect("request");
            let head = String::from_utf8_lossy(&head[..length]).into_owned();
            let path = head.split(' ').nth(1).expect("path").to_owned();
            let times = asked.entry(path.clone()).or_default();
            *times += 1;
            if drops
                .iter()
                .any(|(it, lost)| *it == path && *times <= *lost)
            {
                continue;
            }
            let length = path.len();
            let answer = format!("HTTP/1.1 200 OK\r\ncontent-length: {length}\r\n\r\n{path}");
            stream.write_all(answer.as_bytes()).expect("answer");
        }
    });
    Url::parse(&origin).expect("origin")
}

pub(crate) fn script(origin: &Url, path: &str) -> ServedInput {
    ServedInput {
        url: origin.join(path).expect("url").to_string(),
        destination: "script".to_owned(),
    }
}
