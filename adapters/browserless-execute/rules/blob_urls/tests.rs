use super::*;

const ORIGIN: &str = "https://dui.invalid\0";
fn job(seed: u32) -> Store {
    let mut store = Store::default();
    assert_eq!(store.register(0, false, seed, ORIGIN), Some(1));
    store
}

#[test]
fn generated_codes_bind_header_guards_and_only_allow_same_origin_build_inputs() {
    let codes: BTreeMap<_, _> = CODES.iter().copied().collect();
    assert_eq!(codes.len(), CODES.len());
    let mut store = job(9);
    let mut call = |action: &str, facts: &str, blocked: bool| {
        let mut text = facts.as_bytes().to_owned();
        store.step(
            [codes[action], 1, 0],
            f64::from(blocked),
            text.len(),
            &mut text,
            &mut [0.; 3],
        )
    };
    assert_eq!(call("RANGE_GUARD", "no-cors", false), 1);
    assert_eq!(call("RANGE_GUARD", "cors", false), 0);
    let same = "https:\0https://dui.invalid";
    assert_eq!(call("BUILD_ORIGIN", same, false), codes["OK"]);
    assert_eq!(
        call("REFERRER_ORIGIN", "https://dui.invalid", false),
        codes["OK"]
    );
    assert_eq!(
        call("REFERRER_ORIGIN", "https://other.invalid", false),
        codes["FAILED"]
    );
    assert_eq!(call("REFERRER_ORIGIN", "null", false), codes["FAILED"]);
    for (input, blocked) in [
        (same, true),
        ("https:\0https://other.invalid", false),
        ("blob:\0https://dui.invalid", false),
        ("file:\0null", false),
    ] {
        assert_eq!(call("BUILD_ORIGIN", input, blocked), codes["FAILED"]);
    }
}

#[test]
fn fresh_names_replay_from_the_job_seed_but_never_transfer_the_entry() {
    let mut first = job(17);
    let mut replay = job(17);
    let mut other = job(18);
    for i in 1..=ENTRIES {
        let (id, name) = first.create(1, 0, 0).expect("registration");
        assert_eq!(id as usize, i);
        assert_eq!(first.names.len(), i);
        assert_eq!(replay.acquire(1, &name), None);
        assert_eq!(replay.create(1, 0, 0), Some((id, name.clone())));
        assert_ne!(other.create(1, 0, 0), Some((id, name)));
    }
    assert!(first.create(1, 0, 0).is_none());
}

#[test]
fn dispose_kills_only_the_creators_names_and_keeps_existing_reads() {
    let mut s = job(4);
    let frame = s.register(1, false, 0, "null\0about:blank").expect("frame");
    let worker = s.register(frame, true, 0, "").expect("worker");
    let foreign = s
        .register(1, false, 0, "https://else.invalid\0")
        .expect("frame");
    let (id, url) = s.create(frame, 3, 0).expect("url");
    let (_, other) = s.create(1, 2, 0).expect("other");
    assert_eq!(s.acquire(foreign, &url), None);
    assert_eq!(s.revoke(foreign, &url), None);
    assert_eq!(s.acquire(worker, &url), Some(id));
    assert_eq!(s.acquire(1, &format!("{url}#fragment")), Some(id));
    assert_eq!(s.acquire(1, &format!("{url}?query")), None);
    assert_eq!(s.revoke(1, &format!("{url}#fragment")), None);
    assert_eq!(s.acquire(1, &url), Some(id));
    s.dispose(frame);
    s.dispose(frame);
    assert_eq!(s.acquire(1, &url), None);
    assert!(s.authorized(worker, id).is_some());
    assert!(s.authorized(foreign, id).is_none());
    assert!(s.authorized(frame, id).is_none());
    assert!(s.create(frame, 0, 0).is_none());
    assert!(s.revoke(frame, &other).is_none());
    assert!(s.revoke(worker, &other).is_some());
    assert!(s.revoke(1, &other).is_none());
}

#[test]
fn same_serialization_does_not_equate_unrelated_opaque_keys() {
    let mut s = job(7);
    let a = s.register(1, false, 0, "null\0data:").expect("opaque");
    let b = s.register(1, false, 0, "null\0data:").expect("opaque");
    let c = s
        .register(a, false, 0, "null\0about:srcdoc")
        .expect("inherited");
    let w = s.register(a, true, 0, "").expect("worker");
    let sandbox = s
        .register(1, false, 0, "null\0about:blank\0allow-scripts")
        .expect("sandbox");
    let (id, name) = s.create(a, 12, 0).expect("url");
    assert!(name.starts_with("blob:null/"));
    for owner in [1, b, sandbox, 0, u32::MAX] {
        assert_eq!(s.acquire(owner, &name), None);
        assert_eq!(s.revoke(owner, &name), None);
    }
    for owner in [a, c, w] {
        assert_eq!(s.acquire(owner, &name), Some(id));
    }
    let allowed = s
        .register(
            1,
            false,
            0,
            "null\0about:blank\0ALLOW-SAME-ORIGIN allow-scripts",
        )
        .expect("frame");
    assert_eq!(s.key(allowed), s.key(1));
}

#[test]
fn range_metadata_and_slices_agree_on_inclusive_offsets() {
    let mut s = job(0);
    let (id, _) = s.create(1, 10, 0).expect("url");
    for (value, start, end) in [
        ("bytes=0-0", 0, 1),
        ("bytes=0001-0004", 1, 5),
        ("bytes=3-", 3, 10),
        ("bytes=-7", 3, 10),
        ("bytes=-13", 0, 10),
        ("bytes \t=\t 8 \t- 17", 8, 10),
        ("bytes=8-99999999999999999999999999", 8, 10),
    ] {
        let read = s
            .read(1, id, FETCH, Some(&format!("GET\0{value}")), false)
            .expect("valid range");
        assert_eq!(read.status, PARTIAL);
        assert_eq!(read.bytes, start..end);
        assert_eq!(
            read.metadata,
            format!("Partial Content\0bytes {start}-{}/10", end - 1)
        );
    }
    for header in [
        "",
        "Bytes=0-1",
        "bytes=-",
        "bytes=0",
        "bytes=+0-8",
        "bytes=0-1,2-3",
        "bytes=7-3",
        "bytes=10-",
        "bytes=8-1 0",
        "bytes=1--2",
        "bytes=-0",
        "bytes=3-6\n",
        "bytes=9999999999999999999999999-",
        "bytes=１-",
    ] {
        assert!(
            s.read(1, id, FETCH, Some(&format!("GET\0{header}")), false)
                .is_err(),
            "{header}"
        );
    }
    let (empty, _) = s.create(1, 0, 0).expect("url");
    assert_eq!(
        s.read(1, empty, FETCH, Some("GET"), false)
            .expect("empty")
            .bytes,
        0..0
    );
    assert!(
        s.read(1, empty, FETCH, Some("GET\0bytes=0-"), false)
            .is_err()
    );
}

#[test]
fn failed_and_unsupported_reads_cannot_report_success_or_consume_response_bytes() {
    let mut s = job(91);
    let (id, name) = s.create(1, BYTES, 0).expect("maximum");
    for request in [Some("HEAD"), Some("get"), Some("POST"), None] {
        assert!(s.read(1, id, FETCH, request, false).is_err());
    }
    assert!(s.read(1, id, FETCH, Some("GET"), true).is_err());
    assert!(s.read(1, id, SCRIPT, Some("text/plain"), false).is_err());
    assert_eq!(s.delivered, 0);
    s.revoke(1, &name);
    assert!(s.create(1, 1, 0).is_none());
    assert!(s.read(1, id, FETCH, Some("GET\0bytes=0-0"), false).is_ok());
    assert!(
        s.read(1, id, SCRIPT, Some("text/javascript"), false)
            .is_err()
    );
    assert!(s.read(1, id, FETCH, Some("GET\0bytes=1-"), false).is_ok());
    assert_eq!(s.delivered, BYTES);
    let (empty, _) = s.create(1, 0, 0).expect("zero length");
    for _ in s.reads..READS {
        assert!(s.read(1, empty, FETCH, Some("GET"), false).is_ok());
    }
    assert!(s.read(1, empty, FETCH, Some("GET"), false).is_err());
}

#[test]
fn the_binding_fails_closed_for_overlength_tokens_and_invalid_handles() {
    let mut s = job(1);
    let (id, _) = s.create(1, 1, 0).expect("url");
    let mut text = [0; 4096];
    let mut slots = [0.; 3];
    text[..3].copy_from_slice(b"GET");
    assert_eq!(
        s.step([FETCH, 1, id], 0., 4097, &mut text, &mut slots),
        UNAVAILABLE
    );
    assert_eq!(s.step([FETCH, 1, 0], 0., 3, &mut text, &mut slots), FAILED);
    assert_eq!(
        s.step([FETCH, 1, u32::MAX], 0., 3, &mut text, &mut slots),
        FAILED
    );
    assert_eq!(
        s.step([CREATE, 1, 0], f64::NAN, 0, &mut text, &mut slots),
        FAILED
    );
    assert_eq!(
        s.step([CREATE, 1, 0], -1., 0, &mut text, &mut slots),
        FAILED
    );
    assert_eq!(
        s.step([CREATE, 1, 0], 0., 4097, &mut text, &mut slots),
        FAILED
    );
    assert_eq!(s.step([CREATE, 1, 0], 0., 0, &mut text, &mut []), FAILED);
}

#[test]
fn stale_parents_cannot_allocate_documents_or_consume_owner_ids() {
    let mut s = job(11);
    let frame = s.register(1, false, 0, ORIGIN).expect("frame");
    s.dispose(frame);
    for parent in [frame, u32::MAX] {
        for facts in [ORIGIN, "null\0data:", "null\0about:blank\0allow-scripts"] {
            assert_eq!(s.register(parent, false, 0, facts), None);
        }
    }
    for id in frame + 1..=OWNERS as u32 {
        assert_eq!(s.register(1, false, 0, ORIGIN), Some(id));
        s.dispose(id);
    }
    assert_eq!(s.register(1, false, 0, ORIGIN), None);
}

#[test]
fn a_replacement_worker_cannot_rebind_a_retained_read() {
    let mut s = job(12);
    let worker = s.register(1, true, 0, "").expect("worker");
    let (_, url) = s.create(worker, 3, 0).expect("original");
    let held = s.acquire(1, &url).expect("page request");
    s.dispose(worker);
    let next = s.register(1, true, 0, "").expect("replacement");
    let (id, name) = s.create(next, BYTES - 3, 0).expect("remaining budget");
    assert_ne!(id, held);
    assert_ne!(name, url);
    assert_eq!(s.acquire(1, &url), None);
    assert_eq!(s.acquire(worker, &name), None);
    assert_eq!(s.acquire(1, &name), Some(id));
    assert!(s.create(next, 1, 0).is_none());
    assert_eq!(
        s.read(1, held, FETCH, Some("GET"), false)
            .expect("retained read")
            .bytes,
        0..3
    );
}
