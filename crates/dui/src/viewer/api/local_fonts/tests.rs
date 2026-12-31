use super::{Files, MAX_FILE, MAX_FILES, Request, Response, serve};
use std::collections::BTreeMap;

fn request() -> Request {
    Request {
        method: "GET".into(),
        path: "/api/live/fonts".into(),
        query: BTreeMap::from([("number".into(), "7".into()), ("slot".into(), "0".into())]),
        headers: BTreeMap::from([("host".into(), "127.0.0.1:7777".into())]),
        body: Vec::new(),
        local_addr: Some("127.0.0.1:7777".parse().expect("local address")),
    }
}

#[test]
fn a_stale_picture_cannot_use_even_a_cached_file() {
    assert!(serve(&request(), || Err(Response::empty(404))).is_err());
}

#[test]
fn an_undeclared_slot_never_yields_a_file() {
    let mut files = Files::default();
    assert_eq!(files.add(b"one"), Some(0));
    assert!(files.response("0").is_ok());
    for slot in ["1", "-1", "Arial", "../foo.ttf"] {
        assert!(files.response(slot).is_err());
    }
    let mut q = request();
    q.query.insert("path".into(), "foo.ttf".into());
    assert!(serve(&q, || panic!("read model")).is_err());
}

#[test]
fn reject_a_nonlocal_listener_even_if_host_matches() {
    let mut q = request();
    q.local_addr = Some("192.0.2.1:7777".parse().expect("address"));
    q.headers.insert("host".into(), "192.0.2.1:7777".into());
    assert!(serve(&q, || panic!("read model")).is_err());
}

#[test]
fn reject_another_origin_before_discovering_fonts() {
    let mut q = request();
    q.headers
        .insert("origin".into(), "https://example.org".into());
    assert!(serve(&q, || panic!("read model")).is_err());
}

#[test]
fn bound_unique_files_and_total_bytes_and_never_send_a_collection() {
    let mut files = Files::default();
    assert_eq!(files.add(b"ttcf1234"), None);
    for i in 0..MAX_FILES {
        assert_eq!(files.add(&[i as u8]), Some(i));
    }
    assert_eq!(files.add(b"another"), None);
    assert_eq!(files.add(&[0]), Some(0));
    let mut files = Files::default();
    assert_eq!(files.add(&vec![0; MAX_FILE + 1]), None);
    for i in 0..3 {
        assert_eq!(files.add(&vec![i as u8; MAX_FILE]), Some(i));
    }
    assert_eq!(files.add(b"another"), None);
}
