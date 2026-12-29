//! What the navigation rules refuse. bridge/navigation_proof.rs has the results of the rules.
use super::*;
use serde_json::{Value as Json, json};

fn acted(op: &str, read: Json, rule: Json, given: Json) -> Result<(Json, Json), String> {
    let found = marked(&json!({"slots":{},"children":[]}));
    let context = marked(&json!({"rule":rule,"given":given}));
    let made = added(op, &found, &marked(&read), &context);
    made.map(|(found, answer)| (found.json(), answer.json()))
}

#[test]
fn a_page_control_draws_each_picture_and_refuses_too_many_pages() {
    let pages = |count: f64| {
        let given = json!({"count":count,"index":1,"preferredIndicatorImage":{"type":"I"},
            "currentPageIndicatorImages":[{"at":1,"value":{"type":"Now"}}]});
        let rule = json!({"pagePictures":{"count":"count","index":"index"}});
        acted("pagePictures", json!(null), rule, given)
    };
    let (found, answer) = pages(3.).expect("three pages");
    let content = found["slots"]["content"].as_array().expect("pages");
    let kinds: Vec<_> = content.iter().map(|page| page["type"].clone()).collect();
    assert_eq!(
        (kinds, answer),
        (["I", "stack", "I"].map(Json::from).to_vec(), json!(null))
    );
    let (found, _) = pages(-1.).expect("no page");
    assert_eq!(found["slots"], json!({}));
    let expected = "RangeError: 65537 pages are too many";
    assert_eq!(pages(65_537.).expect_err("a page too many"), expected);
}

#[test]
fn expanded_items_that_are_no_list_are_an_error_only_when_there_is_a_row() {
    let outline = |rows: Json| {
        let read = json!({"arguments":{"rows":rows,"open":{"a":1}}});
        let rule = json!({"outline":"rows","expanded":"open"});
        acted("outline", read, rule, json!({}))
    };
    assert!(outline(json!([])).is_ok());
    let expected = "TypeError: the expanded items are not a list";
    let failed = outline(json!([{"item":"a","cell":"a"}]));
    assert_eq!(failed.expect_err("a row"), expected);
}
