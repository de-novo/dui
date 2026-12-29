//! A followed build can change the next click without changing the open DOM.

use super::developer_server::{PATIENCE, Server, Viewer, is_current, next};
use serde_json::json;
use std::{
    thread,
    time::{Duration, Instant},
};

#[test]
fn a_handler_only_edit_replays_the_case_from_its_start() {
    let page = r#"<!doctype html><html><head><title>Orders</title></head>
<body><main></main><script type="module" src="/main.js"></script></body></html>"#;
    let script = r#"
const button = document.createElement('button');
button.id = 'retry';
button.textContent = 'Busy';
document.querySelector('main').append(button);
button.onclick = () => { button.textContent = 'Plum'; };
new EventSource('/events').onmessage = ({data}) => { if (data !== 'heartbeat') import(data); };
"#;
    let inputs = json!({"defaultState":"default","states":{"default":{"execution":{
        "replay":{"id":"check-retry","steps":[{"kind":"click","targetId":"retry"}]}
    }}}});
    let server = Server::default();
    server.give("/", Some(page.to_owned()));
    server.give("/main.js", Some(script.to_owned()));
    let profile = json!({"sourceInputs": inputs}).to_string();
    let viewer = Viewer::over(
        &server,
        &[
            ("index.html", page),
            ("main.js", script),
            ("main.ts", ""),
            ("dui.json", &profile),
        ],
    );
    let first = viewer.until("the first replay", is_current);
    let original = viewer.picture(&first);
    assert!(original.contains("Plum"), "{original}");
    assert!(original.contains("check-retry"), "missing replay evidence");
    server.wait_for_the_open_page();
    // One fresh comparison for a heartbeat must leave both the picture
    // and the subscription alone. A permanent reconnect would repeat it.
    let before = server.openings();
    server.tell("heartbeat");
    let since = Instant::now();
    while server.openings() == before {
        assert!(since.elapsed() < PATIENCE, "missing bounded replay check");
        thread::sleep(Duration::from_millis(25));
    }
    server.wait_for_the_open_page();
    assert_eq!(viewer.card().picture, first.picture);
    assert_eq!(server.openings(), before + 1);
    // The module edits only the handler, never the text of the already
    // clicked control. A clean run at the new revision shows a new value.
    server.give("/main.js", Some(script.replace("Plum", "Apple")));
    server.update("/handler.js?t=1", "const b = document.querySelector('button'); b.onclick = () => { b.textContent = 'Apple'; };");
    let revised = next(&viewer, "the new click result", &first);
    let observed = viewer.picture(&revised);
    assert!(observed.contains("Apple"), "{observed}");
    assert!(observed.contains("check-retry"));
}

#[test]
fn a_followed_page_stays_on_the_screen_that_its_replay_leaves() {
    let page = r#"<!doctype html><html><head><title>Orders</title></head>
<body><main></main><a href="other.html">Other</a><script type="module" src="/main.js"></script></body></html>"#;
    let script = r#"
const main = document.querySelector('main');
main.innerHTML = '<button id="buy">Busy</button><button id="leave">Leave</button>';
main.onclick = ({ target }) => {
  if (target.id === 'buy') target.textContent = 'Plum';
  if (target.id !== 'leave') return;
  history.pushState(null, '', '/other.html');
  main.innerHTML = '<p>Quince</p>';
};
new EventSource('/events').onmessage = ({ data }) => { if (data !== 'heartbeat') import(data); };
"#;
    let click = |id: &str| json!({"kind":"click","targetId":id});
    let inputs = json!({"defaultState":"default","states":{"default":{"execution":{
        "replay":{"id":"check-leave","steps":[click("buy"), click("leave")]}
    }}}});
    let server = Server::default();
    server.give("/", Some(page.to_owned()));
    server.give("/main.js", Some(script.to_owned()));
    let profile = json!({"sourceInputs": inputs}).to_string();
    let viewer = Viewer::over(
        &server,
        &[
            ("index.html", page),
            (
                "other.html",
                "<!doctype html><title>Other</title><p>Other</p>",
            ),
            ("main.js", script),
            ("main.ts", ""),
            ("dui.json", &profile),
        ],
    );
    let shows = |picture: &str, text: &str| {
        assert!(picture.contains(text), "{picture}");
        assert!(!picture.contains("Quince"), "{picture}");
        assert!(picture.contains("departure"), "{picture}");
    };
    let first = viewer.until("the screen before the departure", is_current);
    shows(&viewer.picture(&first), "Plum");
    server.wait_for_the_open_page();
    // A message that changes nothing runs the steps again and leaves the picture alone.
    let before = server.openings();
    server.tell("heartbeat");
    let since = Instant::now();
    while server.openings() == before {
        assert!(since.elapsed() < PATIENCE, "missing bounded replay check");
        thread::sleep(Duration::from_millis(25));
    }
    server.wait_for_the_open_page();
    assert_eq!(viewer.card().picture, first.picture);
    server.give("/main.js", Some(script.replace("Plum", "Apple")));
    server.update("/handler.js?t=1", "document.title = 'Changed';");
    let revised = next(&viewer, "the changed screen", &first);
    shows(&viewer.picture(&revised), "Apple");
}
