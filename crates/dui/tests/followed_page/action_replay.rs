//! A followed build can change the next click without changing the open DOM.

use super::{
    developer_server::{PATIENCE, Server, Viewer, is_current, next},
    routes::wait_until,
};
use serde_json::json;
use std::{
    thread,
    time::{Duration, Instant},
};

/// A page whose replay clicks its only button, over a server that has it already.
fn replayed(server: &Server) -> (Viewer, &'static str) {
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
    server.give("/", Some(page.to_owned()));
    server.give("/main.js", Some(script.to_owned()));
    let profile = json!({"sourceInputs": inputs}).to_string();
    let files = [
        ("index.html", page),
        ("main.js", script),
        ("main.ts", ""),
        ("dui.json", profile.as_str()),
    ];
    (Viewer::over(server, &files), script)
}

/// The page that stays open, and how many pages came to the gate of `/main.js` so far. The last of
/// them waits there and is for a comparison. A page of the opening can still be connected when
/// this one comes, so it counts only when it was there for a whole comparison already.
fn page_that_was_compared(server: &Server) -> (usize, usize) {
    server.set_gate(Some("/main.js"));
    let (mut arrived, mut only) = (0, None);
    loop {
        let since = Instant::now();
        while server.arrived() == arrived {
            assert!(since.elapsed() < PATIENCE, "missing bounded replay check");
            server.tell("heartbeat");
            thread::sleep(Duration::from_millis(500));
        }
        arrived += 1;
        let before = only;
        only = match server.pages()[..] {
            [page] => Some(page),
            _ => None,
        };
        if let Some(page) = only.filter(|_| only == before) {
            return (page, arrived);
        }
        assert!(arrived < 12, "no page stays open after a comparison");
        server.let_one_through();
    }
}

/// A page that heard `/hello.js?t=1` while it opened and loaded that for it. The pages that it is
/// compared with hear that too, until the greeting is over.
fn greeted() -> (Server, Viewer) {
    let server = Server::default();
    server.give("/hello.js?t=1", Some(String::new()));
    *server.greeting.lock().expect("greeting") = vec!["/hello.js?t=1".to_owned()];
    let (viewer, _) = replayed(&server);
    let first = viewer.until("the first replay", is_current);
    assert!(viewer.picture(&first).contains("Plum"));
    (server, viewer)
}

/// Whether the open page stays when a word that changes nothing comes after `change`, and the page
/// that it is compared with hears nothing of what this one heard while it opened.
fn stays_after_a_word_of_the_opening(change: impl FnOnce(&Server)) -> bool {
    let (server, _viewer) = greeted();
    let (page, arrived) = page_that_was_compared(&server);
    assert!(
        server.questions("/hello.js?t=1") > 0,
        "nobody heard the word"
    );
    server.greeting.lock().expect("greeting").clear();
    change(&server);
    // The next page that comes is there for this word, or opens the page again.
    server.tell("heartbeat");
    server.let_one_through();
    wait_until("the comparison ends", || server.arrived() > arrived);
    let stays = server.pages().contains(&page);
    server.set_gate(None);
    stays
}

#[test]
fn a_word_of_the_opening_does_not_open_a_replayed_page_again() {
    assert!(
        stays_after_a_word_of_the_opening(|_| {}),
        "the page opened again"
    );
}

#[test]
fn a_file_of_such_a_word_that_has_changed_opens_the_page_again() {
    let stays = stays_after_a_word_of_the_opening(|server| {
        server.give("/hello.js?t=1", Some("// newer".to_owned()));
    });
    assert!(!stays, "the page kept a file that is old");
}

#[test]
fn a_handler_only_edit_replays_the_case_from_its_start() {
    let server = Server::default();
    let (viewer, script) = replayed(&server);
    let first = viewer.until("the first replay", is_current);
    let original = viewer.picture(&first);
    assert!(original.contains("Plum"), "{original}");
    assert!(original.contains("check-retry"), "missing replay evidence");
    server.update("/hello.js?t=1", "");
    // A word that changes nothing has the replay run once more in a fresh page. The heartbeat that
    // is told while that waits is the next word.
    let (page, arrived) = page_that_was_compared(&server);
    let stays = || server.pages().contains(&page);
    server.tell("heartbeat");
    server.let_one_through();
    wait_until("the heartbeat is compared", || {
        server.arrived() == arrived + 1
    });
    // One fresh comparison must leave both the picture and the subscription alone.
    assert!(stays(), "the page connected again");
    assert_eq!(viewer.card().picture, first.picture);
    server.let_one_through();
    // The module edits only the handler, never the text of the already
    // clicked control. A clean run at the new revision shows a new value.
    server.give("/main.js", Some(script.replace("Plum", "Apple")));
    server.update("/handler.js?t=1", "const b = document.querySelector('button'); b.onclick = () => { b.textContent = 'Apple'; };");
    wait_until("the edit is compared", || server.arrived() == arrived + 2);
    assert!(stays(), "the heartbeat opened the page again");
    server.let_one_through();
    // That one differs, so the next page is the first one of a new opening.
    wait_until("the page is opened again", || {
        server.arrived() >= arrived + 3
    });
    assert!(!stays(), "a word was compared more than once");
    server.set_gate(None);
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
