//! When the page is opened afresh, because the modules of its updates fill the memory.
use super::{
    Server, json,
    live::{Page, result},
};
use std::{thread, time::Duration};

const FIRST: &str = "new EventSource('/events').onmessage = async ({ data }) => {
  document.querySelector('p').textContent = (await import('/' + data + '.js')).default;
};";

#[test]
fn page_that_its_updates_have_half_filled_is_opened_afresh_once_it_is_quiet() {
    let server = Server::new(
        r#"<!doctype html><p>0</p><script type="module" src="/first.js"></script>"#,
        &[("/first.js", "text/javascript", FIRST)],
    );
    let cap = (240 * 1024 * 1024).to_string();
    let mut page = Page::follow(server, &["--heap-cap-bytes".into(), cap.into()]);
    let memory = &page.opened()["memory"];
    let last = memory["checkpoints"]
        .as_array()
        .and_then(|all| all.last())
        .expect("checkpoint");
    // Garbage would open the page afresh too early.
    assert_eq!(last["collected"], true, "{memory}");
    assert_eq!(memory["checkpoints"][0]["collected"], false, "{memory}");
    let bytes = |value: &super::Value| value.as_u64().expect("bytes");
    let room = bytes(&memory["capBytes"]) - bytes(&last["measuredBytes"]);
    // Three updates of a fifth of the room each: two are not half of it, three are.
    let filler = " ".repeat(usize::try_from(room / 5).expect("room"));
    for number in 1..=3 {
        page.server.set(
            &format!("/{number}.js"),
            "text/javascript",
            &format!("export default {number}; //{filler}"),
        );
        page.server.send(&number.to_string());
        let report = result(&page.expect("changed"));
        let html = report["html"].as_str().expect("html");
        assert!(html.contains(&format!("<p>{number}</p>")), "{html}");
    }
    assert_eq!(
        page.next(),
        json!({"follow": "reload", "because": "memory"})
    );
    page.ended();
}

#[test]
fn garbage_of_an_update_does_not_open_the_page_afresh() {
    let server = Server::new(
        r#"<!doctype html><p>0</p><script type="module" src="/first.js"></script>"#,
        &[("/first.js", "text/javascript", FIRST)],
    );
    let cap = (240 * 1024 * 1024).to_string();
    let page = Page::follow(server, &["--heap-cap-bytes".into(), cap.into()]);
    let opened = page.opened();
    let memory = &opened["memory"];
    let last = memory["checkpoints"]
        .as_array()
        .and_then(|all| all.last())
        .expect("checkpoint");
    let bytes = |value: &super::Value| value.as_u64().expect("bytes");
    let room = bytes(&memory["capBytes"]) - bytes(&last["measuredBytes"]);
    // 47 of 100 parts of the room stay in use. The second update counts twice until V8 has collected
    // garbage once more, which would be more than half.
    for (number, part) in [(1, 35), (2, 12), (3, 0)] {
        let filler = " ".repeat(usize::try_from(room * part / 100).expect("room"));
        page.server.set(
            &format!("/{number}.js"),
            "text/javascript",
            &format!("export default {number}; //{filler}"),
        );
        let report = page.change(&number.to_string());
        let html = report["html"].as_str().expect("html");
        assert!(html.contains(&format!("<p>{number}</p>")), "{html}");
        if number == 2 {
            // A page that is more than half full is opened afresh after two quiet seconds.
            thread::sleep(Duration::from_millis(2500));
        }
    }
}
