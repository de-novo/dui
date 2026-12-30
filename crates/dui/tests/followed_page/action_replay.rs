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

/// The page that stays open heard `/hello.js?t=1` while it opened and loaded that for it. Gives how
/// many pages the next word opens, which changes nothing, after `change`. The page that it is
/// compared with hears nothing of the first word.
fn openings_after_a_word_of_the_opening(change: impl FnOnce(&Server)) -> usize {
    let server = Server::default();
    server.give("/hello.js?t=1", Some(String::new()));
    *server.greeting.lock().expect("greeting") = vec!["/hello.js?t=1".to_owned()];
    let (viewer, _) = replayed(&server);
    let first = viewer.until("the first replay", is_current);
    assert!(viewer.picture(&first).contains("Plum"));
    server.wait_for_the_open_page();
    assert!(
        server.questions("/hello.js?t=1") > 0,
        "nobody heard the word"
    );
    server.greeting.lock().expect("greeting").clear();
    change(&server);
    let before = server.openings();
    server.tell("heartbeat");
    wait_until("the heartbeat is compared", || server.openings() > before);
    server.wait_for_the_open_page();
    server.openings() - before
}

#[test]
fn a_word_of_the_opening_does_not_open_a_replayed_page_again() {
    assert_eq!(openings_after_a_word_of_the_opening(|_| {}), 1);
}

#[test]
fn a_file_of_such_a_word_that_has_changed_opens_the_page_again() {
    let opened = openings_after_a_word_of_the_opening(|server| {
        server.give("/hello.js?t=1", Some("// newer".to_owned()));
    });
    assert!(opened > 1, "the page kept a file that is old");
}

#[test]
fn a_handler_only_edit_replays_the_case_from_its_start() {
    let server = Server::default();
    let (viewer, script) = replayed(&server);
    let first = viewer.until("the first replay", is_current);
    let original = viewer.picture(&first);
    assert!(original.contains("Plum"), "{original}");
    assert!(original.contains("check-retry"), "missing replay evidence");
    // The pages for the picture are gone before the one that stays open starts, but not always
    // when the picture is there. One that takes in a word shows that this one is open, and only
    // pages for a comparison are newer.
    server.update("/hello.js?t=1", "");
    let page = server.pages()[0];
    let stays = || server.pages().contains(&page);
    // A word that changes nothing has the replay run once more in a fresh page. The page's own
    // connection can be such a word too, or belong to the opening. So the first comparison is one
    // for either, and the heartbeat that is told while it waits is the next word.
    server.set_gate(Some("/main.js"));
    let since = Instant::now();
    while server.arrived() == 0 {
        assert!(since.elapsed() < PATIENCE, "missing bounded replay check");
        server.tell("heartbeat");
        thread::sleep(Duration::from_millis(500));
    }
    server.tell("heartbeat");
    server.let_one_through();
    wait_until("the heartbeat is compared", || server.arrived() == 2);
    // One fresh comparison must leave both the picture and the subscription alone.
    assert!(stays(), "the page connected again");
    assert_eq!(viewer.card().picture, first.picture);
    server.let_one_through();
    // The module edits only the handler, never the text of the already
    // clicked control. A clean run at the new revision shows a new value.
    server.give("/main.js", Some(script.replace("Plum", "Apple")));
    server.update("/handler.js?t=1", "const b = document.querySelector('button'); b.onclick = () => { b.textContent = 'Apple'; };");
    wait_until("the edit is compared", || server.arrived() == 3);
    assert!(stays(), "the heartbeat opened the page again");
    server.let_one_through();
    // That one differs, so the next page is the first one of a new opening.
    wait_until("the page is opened again", || server.arrived() >= 4);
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
