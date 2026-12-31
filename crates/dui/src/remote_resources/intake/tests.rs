use super::super::runtime::read_requests;
use super::*;
use std::cell::RefCell;

const BASE: &str = "https://app.example/";

fn image(url: &str) -> Value {
    json!({"type":"img","url":url})
}

fn response(url: &str, bytes: usize) -> remote::RemoteResource {
    remote::RemoteResource {
        url: url.into(),
        final_url: url.into(),
        status: 200,
        content_type: Some("image/png".into()),
        access_control_allow_origin: None,
        request_origin: None,
        sha256: format!("sha of {url}"),
        bytes: vec![0; bytes],
        fetched_at: "2026-12-25T00:00:00Z".into(),
        replayed: false,
    }
}

/// What the document gets and the lists that the source was asked for.
fn read(
    pending: &[Value],
    state: &Value,
    answer: impl Fn(&str) -> Result<remote::RemoteResource, String>,
) -> (RemoteDocumentResources, Vec<Vec<String>>) {
    let lists = RefCell::new(Vec::new());
    let out = read_requests(pending, false, BASE, state, (&[], &[]), &|wanted, take| {
        let urls = wanted.iter().map(|one| one.url.to_owned()).collect();
        lists.borrow_mut().push(urls);
        for (index, one) in wanted.iter().enumerate() {
            if !take(index, answer(one.url)) {
                return;
            }
        }
    });
    (out, lists.into_inner())
}

#[test]
fn everything_is_asked_for_together_and_once() {
    let urls = ["https://b.example/2", "https://a.example/1"];
    let twice: Vec<_> = urls.iter().chain(&urls).map(|url| image(url)).collect();
    let (out, lists) = read(&twice, &json!({}), |url| Ok(response(url, 1)));
    // The order of the model is the order of the requests to the source.
    assert_eq!(lists, [["https://a.example/1", "https://b.example/2"]]);
    let recorded: Vec<_> = out.records.iter().map(|record| &record.url).collect();
    assert_eq!(recorded, ["https://a.example/1", "https://b.example/2"]);
    assert_eq!(out.worker.len(), 2);
    assert!(out.unavailable.is_empty());
}

#[test]
fn pictures_are_asked_for_as_dui_and_everything_else_as_a_browser() {
    use remote::AskAs::{Browser, Dui};
    let kinds = [
        ("img", Dui),
        ("svg-image", Dui),
        ("svg-use", Dui),
        ("icon", Dui),
        ("font", Browser),
        ("fetch", Browser),
        ("XMLHttpRequest", Browser),
    ];
    for (kind, name) in kinds {
        let pending = [json!({"type": kind, "url": "https://a.example/1"})];
        let asked = RefCell::new(Vec::new());
        read_requests(
            &pending,
            false,
            BASE,
            &json!({}),
            (&[], &[]),
            &|wanted, _| {
                asked.borrow_mut().extend(wanted.iter().map(|one| one.name));
            },
        );
        assert_eq!(asked.into_inner(), [name], "{kind}");
    }
}

#[test]
fn a_refused_picture_is_missing_with_its_reason_and_not_asked_for_again() {
    let url = "https://a.example/1";
    let (out, lists) = read(&[image(url)], &json!({}), |_| Err("HTTP 403".into()));
    assert_eq!(lists, [[url]]);
    assert_eq!(out.unavailable, [format!("{url}: HTTP 403")]);
    let state = json!({"environment": {"remoteResources": out.worker}});
    let (_, lists) = read(&[image(url)], &state, |_| panic!("asked again"));
    assert!(lists.is_empty());
}

#[test]
fn an_answer_of_an_earlier_round_is_not_asked_for_again() {
    let (old, new) = ("https://a.example/1", "https://a.example/2");
    let state = json!({"environment":{"remoteResources":{old:{"status":"fetched","sha256":"s"}}}});
    let (out, lists) = read(&[image(old), image(new)], &state, |url| {
        Ok(response(url, 1))
    });
    assert_eq!(lists, [[new]]);
    assert_eq!(out.records.len(), 2);
    assert_eq!(out.worker.len(), 1);
}

#[test]
fn a_failed_file_leaves_its_place_to_the_next() {
    let urls: Vec<_> = (0..MAX_RUNTIME_RESOURCES + 5)
        .map(|index| format!("https://a.example/{index:03}"))
        .collect();
    let pending: Vec<_> = urls.iter().map(|url| image(url)).collect();
    let (out, lists) = read(&pending, &json!({}), |url| {
        if url.ends_with("001") || url.ends_with("002") {
            Err("no answer".into())
        } else {
            Ok(response(url, 1))
        }
    });
    let sizes: Vec<_> = lists.iter().map(Vec::len).collect();
    assert_eq!(sizes, [MAX_RUNTIME_RESOURCES, 2]);
    assert_eq!(out.records.len(), MAX_RUNTIME_RESOURCES);
    assert_eq!(
        out.unavailable,
        [
            "https://a.example/001: no answer".to_owned(),
            "https://a.example/002: no answer".to_owned(),
            format!("https://a.example/098: {COUNT_EXCEEDED}"),
            format!("https://a.example/099: {COUNT_EXCEEDED}"),
            format!("https://a.example/100: {COUNT_EXCEEDED}"),
        ]
    );
}

#[test]
fn the_bytes_of_the_files_before_decide_what_still_fits() {
    let whole = usize::try_from(MAX_TOTAL_RUNTIME_RESOURCE_BYTES).expect("size");
    let sizes = [whole - 10, 11, 10, 1];
    let urls: Vec<_> = (0..sizes.len())
        .map(|index| format!("https://a.example/{index}"))
        .collect();
    let pending: Vec<_> = urls.iter().map(|url| image(url)).collect();
    let (out, _) = read(&pending, &json!({}), |url| {
        let index = urls.iter().position(|one| one == url).expect("asked for");
        Ok(response(url, sizes[index]))
    });
    let recorded: Vec<_> = out.records.iter().map(|record| &record.url).collect();
    assert_eq!(recorded, [&urls[0], &urls[2]]);
    assert_eq!(
        out.unavailable,
        [
            format!("{}: {BYTES_EXCEEDED}", urls[1]),
            format!("{}: {COUNT_EXCEEDED}", urls[3]),
        ]
    );
}
