//! The parts of its address that a page reads.
use super::run;
use serde_json::{Value, json};

#[track_caller]
fn reads_of(script: &str) -> Value {
    let page = format!("<!doctype html><html><body><script>{script}</script></body></html>");
    run(&page, json!({}))["routing"]["addressReads"].clone()
}

#[test]
fn a_part_of_the_address_counts_once_the_page_reads_it() {
    for (script, hash, pathname) in [
        ("document.title = location.hash", true, false),
        ("document.title = document.location.pathname", false, true),
        ("const { hash, pathname } = location", true, true),
    ] {
        assert_eq!(
            reads_of(script),
            json!({"hash": hash, "pathname": pathname}),
            "{script}"
        );
    }
}

#[test]
fn what_the_worker_does_with_the_address_is_no_read_of_the_page() {
    let script = r##"history.pushState(null, "", "#/a");
    fetch("/items").catch(() => {});
    document.title = new URL("next", location.href).href"##;
    assert_eq!(reads_of(script), json!({"hash": false, "pathname": false}));
}
