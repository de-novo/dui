use super::*;

#[test]
fn replay_needs_a_plain_public_get() {
    let reasons = [
        "the request URL is not http(s)",
        "the request method is not GET",
        "the request carries a body",
        "the request sets author headers or its headers could not be read",
        "the request is same-origin to the executed document",
        "the request would carry credentials",
    ];
    for mask in 0_u32..64 {
        let request = Replay {
            http: mask & 1 == 0,
            get: mask & 2 == 0,
            body: mask & 4 != 0,
            author_headers: mask & 8 != 0,
            same_origin: mask & 16 != 0,
            credentials: mask & 32 != 0,
        };
        let first = (mask != 0).then(|| reasons[mask.trailing_zeros() as usize]);
        assert_eq!(request.refusal(), first);
    }
}

#[test]
fn query_evidence_has_stable_precedence() {
    let error = |variables, extensions| {
        let query = Query {
            object: true,
            present: true,
            text: true,
            operation: true,
            variables,
            extensions,
        };
        query.error()
    };
    assert_eq!(duplicate_field(1), "duplicate-operationName-parameter");
    assert_eq!(QUERY_FIELDS[1], "operationName");
    assert_eq!(
        error(Part::NotObject, Part::NotJson),
        Some("variables-not-an-object")
    );
    assert_eq!(
        error(Part::NotJson, Part::NotObject),
        Some("variables-not-json")
    );
    assert_eq!(
        error(Part::Fine, Part::NotJson),
        Some("extensions-not-json")
    );
    assert_eq!(error(Part::Fine, Part::Fine), None);
    let parts = [
        "not-an-object",
        "query-missing",
        "query-not-a-string",
        "operationName-not-a-string",
    ];
    for (count, name) in parts.into_iter().enumerate() {
        let query = Query {
            object: count > 0,
            present: count > 1,
            text: count > 2,
            operation: false,
            variables: Part::NotJson,
            extensions: Part::NotJson,
        };
        assert_eq!(query.error(), Some(name));
    }
}

#[test]
fn a_state_only_holds_back_declared_backend_answers() {
    use Entry::{Failed, Missing, Other, Unknown, Written};
    for entry in [Failed, Unknown, Written, Other] {
        assert_eq!(known(true, Mode::Waiting, entry), Known::Held);
        assert_eq!(known(true, Mode::Failed, entry), Known::Failed("state"));
    }
    for mode in [Mode::Answered, Mode::Waiting, Mode::Failed] {
        assert_eq!(known(false, mode, Written), Known::Written);
        assert_eq!(known(false, mode, Failed), Known::Failed("declared"));
        assert_eq!(known(false, mode, Unknown), Known::Unknown);
        assert_eq!(known(true, mode, Missing), Known::Missing);
        assert_eq!(known(false, mode, Other), Known::Missing);
    }
    assert_eq!(known(true, Mode::Answered, Written), Known::Written);
}

#[test]
fn bodiless_responses() {
    for code in [204.0, 205.0, 304.0] {
        assert_eq!(entity(Some(code), true, false), Entity::None);
    }
    assert_eq!(entity(Some(200.0), true, true), Entity::Hidden);
    assert_eq!(entity(Some(404.0), true, false), Entity::Sent);
    assert_eq!(entity(None, true, false), Entity::Sent);
    assert_eq!(entity(Some(200.0), false, false), Entity::None);
}

#[test]
fn an_entity_has_a_type_and_an_empty_one_differs_from_none() {
    for entity in [Entity::None, Entity::Hidden, Entity::Sent] {
        assert_eq!(
            default_content_type(entity, Some("text/plain")),
            Some("text/plain")
        );
    }
    for entity in [Entity::Hidden, Entity::Sent] {
        assert_eq!(default_content_type(entity, None), Some("application/json"));
        assert_eq!(default_content_type(entity, Some("")), Some(""));
    }
    assert_eq!(default_content_type(Entity::None, None), None);
    assert_eq!(default_content_type(Entity::None, Some("")), None);
}

#[test]
fn only_an_element_with_credentials_asks_for_them() {
    assert_eq!(element_request(None), ("no-cors", "include", false));
    for value in ["", "anonymous", "other"] {
        let expected = ("cors", "same-origin", false);
        assert_eq!(element_request(Some(value)), expected);
    }
    let expected = ("cors", "include", true);
    assert_eq!(element_request(Some("Use-Credentials")), expected);
}

#[test]
fn a_recording_only_answers_eligible_build_requests() {
    for served in [true, false] {
        assert_eq!(rest(true, true, true, true, served), Rest::Fail);
        assert_eq!(rest(true, false, true, true, served), Rest::Wait);
        assert_eq!(rest(false, false, true, true, served), Rest::Reject);
        let expected = if served { Rest::Wait } else { Rest::Recording };
        assert_eq!(rest(false, false, false, true, served), expected);
        assert_eq!(rest(false, true, true, false, served), expected);
    }
}

#[test]
fn only_admitted_inline_requests_spend_the_budget() {
    let mut inline = Inline::default();
    assert_eq!(
        inline.refusal(false, BODY_LIMIT),
        Some("unsupported inline request")
    );
    let over = Some("inline request byte limit");
    assert_eq!(inline.refusal(true, BODY_LIMIT + 1), over);
    for _ in 0..8 {
        assert_eq!(inline.refusal(true, BODY_LIMIT), None);
    }
    assert_eq!(inline.refusal(true, 1), over);
}

#[test]
fn only_the_latest_aborted_request_of_an_address_stays() {
    let mut aborted = Aborted::default();
    let mut keep = |id: u32, kind: &str, method: &str, url: &str| {
        aborted.keep(&id, [kind.into(), method.into(), url.into()])
    };
    for (id, kind, method, url) in [
        (1, "fetch", "GET", "/a"),
        (2, "fetch", "POST", "/a"),
        (3, "XMLHttpRequest", "GET", "/a"),
        (4, "fetch", "GET", "/b"),
        (5, "fetch", "", "/a"),
        (1, "fetch", "GET", "/a"),
    ] {
        assert_eq!(keep(id, kind, method, url), None);
    }
    assert_eq!(keep(7, "fetch", "GET", "/a"), Some(1));
    assert_eq!(keep(8, "fetch", "", "/a"), Some(5));
    assert_eq!(aborted.0.len(), 5);
}
