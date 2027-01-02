//! The client part of a page of `next dev`. In development Next.js lets React take over the HTML
//! of the server only when it has read all debug data of the page, which come over the connection
//! of the hot reload. Until then the page looks complete, and no effect and no click works.
//!
//! This server only says what Next.js 16.4 says. A later Next.js can say something else, and these
//! tests do not notice that.

use super::developer_server::{Card, PATIENCE, Server, Viewer, is_current, next};
use serde_json::json;
use std::{
    thread,
    time::{Duration, Instant},
};

const SOURCE: &str = "'use client';
import { useEffect, useState } from 'react';
export default function Page() {
  const [greeting, setGreeting] = useState('Welcome back');
  const [count, setCount] = useState(0);
  useEffect(() => setGreeting('Good afternoon'), []);
  return <main><h1>{greeting}</h1><button id=\"count\" onClick={() => setCount(count + 1)}>Count {count}</button><p>Open today</p></main>;
}";
const SCRIPT: &str = "/_next/static/chunks/main.js";
/// What the server makes of it. Every document has its own name.
const PAGE: &str = "<!doctype html><html lang=\"en\"><head><title>Shop</title>\
    <script>self.__next_r = 'document-{{id}}';</script></head>\
    <body><main><h1>Welcome back</h1><button id=\"count\">Count 0</button><p>Open today</p></main>\
    <script src=\"/_next/static/chunks/main.js\" async></script></body></html>";
/// The server sends binary messages: a 0, the length of the document's name, the name, and debug
/// data. One without data is the last. Only then the page takes over: its effect runs and its
/// button works.
const CLIENT: &str =
    "const socket = new WebSocket(`ws://${location.host}/_next/hmr?id=${self.__next_r}`);
socket.binaryType = 'arraybuffer';
socket.onmessage = ({ data }) => {
  if (typeof data === 'string') return;
  const [kind, length, ...rest] = new Uint8Array(data);
  const name = String.fromCharCode(...rest.slice(0, length));
  if (kind === 0 && name === self.__next_r && rest.length === length) takeOver();
};
function takeOver() {
  let count = 0;
  const button = document.querySelector('#count');
  button.onclick = () => { button.textContent = `Count ${++count}`; };
  document.querySelector('h1').textContent = 'Good afternoon';
}";

/// What the first card shows that is not `loading` any more, after these `steps`.
fn first_card(steps: &serde_json::Value) -> String {
    let (_server, viewer, card) = opened(steps);
    viewer.picture(&card)
}

/// The viewer with that card.
fn opened(steps: &serde_json::Value) -> (Server, Viewer, Card) {
    opened_with_page(steps, PAGE.to_owned())
}

fn opened_with_page(steps: &serde_json::Value, page: String) -> (Server, Viewer, Card) {
    let server = Server::default();
    server.speak_as_next_dev();
    server.give("/", Some(page));
    server.give(SCRIPT, Some(CLIENT.to_owned()));
    let (viewer, card) = open_on(&server, steps);
    (server, viewer, card)
}

fn open_on(server: &Server, steps: &serde_json::Value) -> (Viewer, Card) {
    let profile = json!({"sourceInputs": {"defaultState": "default", "states": {"default": {
        "execution": {"replay": {"id": "count", "steps": steps}}
    }}}});
    let profile = if steps.is_null() {
        "{}".to_owned()
    } else {
        profile.to_string()
    };
    let viewer = Viewer::over(
        server,
        &[
            (
                "package.json",
                r#"{"name":"shop","private":true,"dependencies":{"next":"16.4.6","react":"19.3.0"}}"#,
            ),
            (
                "app/layout.tsx",
                "export default function Layout({ children }: { children: React.ReactNode }) {
  return <html lang=\"en\"><body>{children}</body></html>;
}",
            ),
            ("app/page.tsx", SOURCE),
            ("dui.json", &profile),
        ],
    );
    let card = viewer.until("the first card", |card| card.condition != "loading");
    assert_eq!(card.condition, "current", "{card:?}");
    (viewer, card)
}

#[test]
fn a_card_is_current_only_with_what_the_effect_draws() {
    let shown = first_card(&json!(null));
    assert!(shown.contains("Good afternoon"), "{shown}");
    assert!(!shown.contains("Welcome back"), "{shown}");
}

#[test]
fn a_click_on_a_button_of_the_client_part_works() {
    let shown = first_card(&json!([{"kind": "click", "targetId": "count"}]));
    assert!(shown.contains("Good afternoon"), "{shown}");
    assert!(shown.contains("Count 1"), "{shown}");
}

/// The cards that show until the server was asked for no document for two seconds.
fn until_rest(server: &Server, viewer: &Viewer) -> Vec<Card> {
    let (mut cards, mut asked, mut since) = (vec![viewer.card()], 0, Instant::now());
    let started = Instant::now();
    while since.elapsed() < Duration::from_secs(2) {
        assert!(started.elapsed() < PATIENCE, "no rest: {cards:?}");
        thread::sleep(Duration::from_millis(10));
        let card = viewer.card();
        if cards.last() != Some(&card) {
            cards.push(card);
        }
        if server.questions("/") != asked {
            (asked, since) = (server.questions("/"), Instant::now());
        }
    }
    cards
}

/// `next dev` speaks to every page when it renders any other one.
#[test]
fn a_word_that_changes_nothing_leaves_a_clicked_page_open() {
    let (server, viewer, _) = opened(&json!([{"kind": "click", "targetId": "count"}]));
    let opening = until_rest(&server, &viewer);
    let card = opening.last().expect("a card");
    assert!(is_current(card), "{opening:?}");
    for _ in 0..2 {
        let before = server.questions("/");
        server.tell_as_next_dev();
        let cards = until_rest(&server, &viewer);
        assert!(server.questions("/") > before, "nobody took the word in");
        assert_eq!(cards, std::slice::from_ref(card));
    }
    assert!(viewer.picture(card).contains("Count 1"));
}

#[test]
fn a_server_message_does_not_scroll_the_clicked_page_again() {
    let server = Server::default();
    server.speak_as_next_dev();
    server.give("/", Some(PAGE.to_owned()));
    let script = format!(
        "{CLIENT}\n{}",
        r#"const main = document.querySelector('main');
main.style.height = '1600px';
new IntersectionObserver(() => {}).observe(main);
socket.addEventListener('message', ({data}) => {
  if (typeof data === 'string' && JSON.parse(data).type === 'isrManifest') {
    document.addEventListener('scroll', () => { main.dataset.scrolled = 'yes'; });
  }
});"#
    );
    server.give(SCRIPT, Some(script));
    let (viewer, first) = open_on(&server, &json!([{"kind":"click","targetId":"count"}]));
    assert!(viewer.picture(&first).contains("Count 1"));
    assert_eq!(until_rest(&server, &viewer), std::slice::from_ref(&first));
    for _ in 0..2 {
        let before = server.questions("/");
        server.tell_as_next_dev();
        let cards = until_rest(&server, &viewer);
        assert!(server.questions("/") > before, "the update was not checked");
        assert_eq!(cards, std::slice::from_ref(&first));
    }
}

fn client_with_transient_mutation() -> String {
    CLIENT.replace(
        "if (typeof data === 'string') return;",
        r#"if (typeof data === 'string') {
    if (JSON.parse(data).type === 'isrManifest') {
      const main = document.querySelector('main');
      main.setAttribute('data-loading', 'true');
      main.removeAttribute('data-loading');
    }
    return;
  }"#,
    )
}

#[test]
fn a_transient_mutation_keeps_the_first_picture_but_not_an_edited_handler() {
    let server = Server::default();
    server.speak_as_next_dev();
    server.give("/", Some(PAGE.to_owned()));
    let script = client_with_transient_mutation();
    assert_ne!(script, CLIENT, "the fixture must mutate on an update");
    server.give(SCRIPT, Some(script.clone()));
    let (viewer, first) = open_on(&server, &json!([{"kind":"click","targetId":"count"}]));
    assert!(viewer.picture(&first).contains("Count 1"));
    assert_eq!(until_rest(&server, &viewer), std::slice::from_ref(&first));
    let before = server.questions("/");
    server.tell_as_next_dev();
    let later = until_rest(&server, &viewer);
    assert!(server.questions("/") > before, "the update was not checked");
    assert_eq!(later, std::slice::from_ref(&first));

    let edited = script.replace("`Count ${++count}`", "`Total ${++count}`");
    server.give(SCRIPT, Some(edited));
    server.tell_as_next_dev();
    let changed = next(&viewer, "the edited handler", &first);
    assert!(viewer.picture(&changed).contains("Total 1"), "{changed:?}");
    server.give(SCRIPT, Some(script));
    server.tell_as_next_dev();
    let restored = viewer.until("the restored handler", |card| {
        is_current(card)
            && card.picture != changed.picture
            && card.picture != first.picture
            && viewer.picture(card).contains("Count 1")
    });
    let final_cards = until_rest(&server, &viewer);
    assert_eq!(final_cards, std::slice::from_ref(&restored));
    let content = viewer.picture(&restored);
    assert!(content.contains("Count 1") && !content.contains("Total 1"));
}

/// What the click shows after `change` and the next word. Every document has its own name too.
fn click_after(change: impl FnOnce(&Server)) -> String {
    let (server, viewer, _) = opened(&json!([{"kind": "click", "targetId": "count"}]));
    let opening = until_rest(&server, &viewer);
    change(&server);
    server.tell_as_next_dev();
    let card = next(&viewer, "the new click", opening.last().expect("a card"));
    viewer.picture(&card)
}

#[test]
fn a_saved_handler_shows_what_the_click_does_now() {
    let saved = CLIENT.replace("`Count ${++count}`", "`Total ${++count}`");
    let shown = click_after(|server| server.give(SCRIPT, Some(saved)));
    assert!(shown.contains("Total 1"), "{shown}");
}

#[test]
fn restoring_the_handler_as_soon_as_its_edit_appears_replays_the_click_again() {
    let (server, viewer, _) = opened(&json!([{"kind": "click", "targetId": "count"}]));
    let opening = until_rest(&server, &viewer);
    let first = opening.last().expect("the open page");
    assert!(is_current(first), "{opening:?}");
    assert!(viewer.picture(first).contains("Count 1"));

    let before = server.questions("/");
    server.tell_as_next_dev();
    let quiet = until_rest(&server, &viewer);
    assert!(server.questions("/") > before, "the word was not checked");
    assert_eq!(quiet, std::slice::from_ref(first));

    let edited = CLIENT.replace("`Count ${++count}`", "`Total ${++count}`");
    server.give(SCRIPT, Some(edited));
    server.tell_as_next_dev();
    let changed = next(&viewer, "the edited click", first);
    assert!(viewer.picture(&changed).contains("Total 1"), "{changed:?}");

    // The first picture can appear before the page is listening. Do not
    // wait for the server to fall silent between the edit and its undo.
    server.give(SCRIPT, Some(CLIENT.to_owned()));
    server.tell_as_next_dev();
    viewer.until("the restored click", |card| {
        is_current(card)
            && card.picture != changed.picture
            && card.picture != first.picture
            && viewer.picture(card).contains("Count 1")
    });
    let settled = until_rest(&server, &viewer);
    let last = settled.last().expect("the clicked page at rest");
    assert!(is_current(last), "{settled:?}");
    let picture = viewer.picture(last);
    assert!(
        picture.contains("Count 1") && !picture.contains("Total 1"),
        "{settled:?}"
    );
}

#[test]
fn a_saved_handler_within_the_document_shows_what_the_click_does_now() {
    let inline = "<script>addEventListener('click', () => { document.body.append('Sold'); });</script></body>";
    let shown = click_after(|server| server.give("/", Some(PAGE.replace("</body>", inline))));
    assert!(shown.contains("Sold"), "{shown}");
}

#[test]
fn a_saved_word_of_the_document_shows() {
    let saved = PAGE.replace("Open today", "Open tomorrow");
    let shown = click_after(|server| server.give("/", Some(saved)));
    assert!(shown.contains("Open tomorrow"), "{shown}");
}

fn id_page(display: &str) -> String {
    let script = "<script>self.__next_r = 'document-{{id}}';</script>";
    PAGE.replace(script, "")
        .replace(
            "</head>",
            &format!("<style>main > script {{ display: {display} }}</style></head>"),
        )
        .replace("<main>", &format!("<main>{script}"))
}

fn displayed_id(viewer: &Viewer, card: &Card) -> String {
    use serde_json::Value;

    fn find(node: &Value) -> Option<&Value> {
        let children = node["children"].as_array()?;
        if node["tag"] == "main" {
            return children.iter().find(|child| child["tag"] == "script");
        }
        children.iter().find_map(find)
    }

    let picture = viewer.picture(card);
    assert!(picture.contains("Good afternoon"), "{picture}");
    assert!(picture.contains("Count 1"), "{picture}");
    let model = dui_core::source_model::unshare_styles(
        serde_json::from_str(&picture).expect("picture JSON"),
    )
    .expect("expanded styles");
    let script = model["components"]
        .as_array()
        .expect("components")
        .iter()
        .find_map(|component| find(&component["root"]))
        .unwrap_or_else(|| panic!("no script in main: {}", model["components"]));
    assert!(
        script["style"]
            .as_array()
            .expect("style")
            .iter()
            .any(|d| { d["property"] == "display" && d["value"]["value"] == "block" }),
        "{script}"
    );
    let text = script["children"][0]["parts"][0]["value"]
        .as_str()
        .unwrap_or_else(|| panic!("script text missing: {script}"));
    let id = text
        .strip_prefix("self.__next_r = 'document-")
        .and_then(|s| s.strip_suffix("';"))
        .expect("the document name");
    assert_eq!(id.len(), 16);
    assert!(id.bytes().all(|b| b.is_ascii_hexdigit()));
    id.to_owned()
}

#[test]
fn a_word_replaces_a_clicked_picture_only_when_its_id_is_displayed() {
    for display in ["none", "block"] {
        let (server, viewer, _) = opened_with_page(
            &json!([{"kind": "click", "targetId": "count"}]),
            id_page(display),
        );
        let opening = until_rest(&server, &viewer);
        let mut card = opening.last().expect("a card").clone();
        assert!(is_current(&card), "{opening:?}");
        assert!(viewer.picture(&card).contains("Count 1"));

        for _ in 0..2 {
            let old_id = (display == "block").then(|| displayed_id(&viewer, &card));
            let before = server.questions("/");
            server.tell_as_next_dev();
            let cards = until_rest(&server, &viewer);
            assert!(server.questions("/") > before, "nobody took the word in");

            if let Some(old_id) = old_id {
                let current = cards.last().expect("a card");
                assert!(is_current(current), "{cards:?}");
                assert_ne!(current.picture, card.picture, "{cards:?}");
                assert_ne!(displayed_id(&viewer, current), old_id);
                card = current.clone();
            } else {
                assert_eq!(cards, std::slice::from_ref(&card));
                assert!(viewer.picture(&card).contains("Count 1"));
            }
        }
    }
}

#[test]
fn a_second_requested_click_uses_the_current_handler() {
    let server = Server::default();
    server.speak_as_next_dev();
    server.give("/", Some(PAGE.to_owned()));

    let handler = |word: &str| {
        CLIENT.replace(
            "`Count ${++count}`",
            &format!("++count === 1 ? 'Count 1' : '{word} ' + count"),
        )
    };
    server.give(SCRIPT, Some(handler("Old")));

    let click = json!({"kind": "click", "targetId": "count"});
    let (viewer, _) = open_on(&server, &json!([click]));
    let opening = until_rest(&server, &viewer);
    let first = opening.last().expect("first clicked card");
    assert!(is_current(first), "{opening:?}");
    assert!(viewer.picture(first).contains("Count 1"));

    let before = server.questions("/");
    server.tell_as_next_dev();
    let cards = until_rest(&server, &viewer);
    assert!(server.questions("/") > before);
    assert_eq!(cards, std::slice::from_ref(first));
    assert!(viewer.picture(first).contains("Count 1"));

    server.give(SCRIPT, Some(handler("New")));
    drop(viewer);
    let before = server.questions("/");
    let (second_viewer, second) = open_on(&server, &json!([click, click]));
    assert!(server.questions("/") > before);
    assert!(is_current(&second), "{second:?}");
    let shown = second_viewer.picture(&second);
    assert!(shown.contains("Good afternoon"), "{shown}");
    assert!(shown.contains("New 2"), "{shown}");
    assert!(!shown.contains("Old 2"), "{shown}");
}

/// Pause the second bounded replay after it has asked for its script. Its document
/// still differs only by name, but the click must use the script saved in between.
#[test]
fn saving_a_handler_during_the_second_comparison_changes_the_picture() {
    let (server, viewer, _) = opened(&json!([{"kind": "click", "targetId": "count"}]));
    let opening = until_rest(&server, &viewer);
    let first = opening.last().expect("first card");
    assert!(is_current(first), "{opening:?}");
    assert!(viewer.picture(first).contains("Count 1"));

    server.set_gate(Some(SCRIPT));
    server.tell_as_next_dev();
    let started = Instant::now();
    for step in 1..=2 {
        while !server.has_one_waiting() {
            if started.elapsed() >= PATIENCE {
                let report = server.gate_report();
                server.set_gate(None);
                panic!("comparison {step} did not read the script: {report}");
            }
            thread::sleep(Duration::from_millis(5));
        }
        if step == 1 {
            server.let_one_through();
        }
    }
    let during = viewer.card();
    let saved = CLIENT.replace("`Count ${++count}`", "`Total ${++count}`");
    server.give(SCRIPT, Some(saved));
    server.set_gate(None);
    assert_eq!(&during, first, "a heartbeat must leave the picture alone");
    let new = next(&viewer, "the click after the save", first);
    assert!(viewer.picture(&new).contains("Total 1"));
    let final_cards = until_rest(&server, &viewer);
    let last = final_cards.last().expect("settled");
    assert!(is_current(last), "{final_cards:?}");
    assert!(viewer.picture(last).contains("Total 1"));
}

#[test]
fn a_word_conserves_both_clicks_across_a_fragment_change() {
    let server = Server::default();
    server.speak_as_next_dev();
    server.give("/", Some(PAGE.to_owned()));
    let client = CLIENT.replace(
        "button.textContent = `Count ${++count}`;",
        "if (++count === 1) history.pushState(null, '', '#first');
         else button.textContent = 'After ' + location.hash + ' click ' + count;",
    );
    server.give(SCRIPT, Some(client));
    let click = json!({"kind":"click","targetId":"count"});
    let (viewer, _) = open_on(&server, &json!([click, click]));
    let opening = until_rest(&server, &viewer);
    let first = opening.last().expect("clicked twice");
    assert!(is_current(first), "{opening:?}");
    assert!(viewer.picture(first).contains("After #first click 2"));
    for _ in 0..2 {
        let before = server.worker_requests(SCRIPT);
        server.tell_as_next_dev();
        let cards = until_rest(&server, &viewer);
        assert!(
            server.worker_requests(SCRIPT) > before,
            "no replay after the word"
        );
        assert_eq!(cards, std::slice::from_ref(first));
        assert!(viewer.picture(first).contains("After #first click 2"));
    }
}

fn across_a_move(page: String, first: &str, second: &str, changed: bool) {
    let first = format!("{first} history.pushState(null, '', '#first');");
    across_clicks(page, &first, second, "#first", changed);
}

fn across_clicks(page: String, first: &str, second: &str, fragment: &str, changed: bool) {
    let result = format!("After {fragment} click 2");
    let server = Server::default();
    server.speak_as_next_dev();
    server.give("/", Some(page));
    let client = CLIENT.replace(
        "button.textContent = `Count ${++count}`;",
        &format!(
            "if (++count === 1) {{ {first} button.textContent = 'Count 1'; }}
         else {{ {second} button.textContent = 'After ' + location.hash + ' click ' + count; }}"
        ),
    );
    server.give(SCRIPT, Some(client));
    let click = json!({"kind":"click","targetId":"count"});
    if changed {
        let (previous, _) = open_on(&server, &json!([click]));
        let start = until_rest(&server, &previous);
        let shown = start.last().expect("clicked once");
        assert!(is_current(shown), "{start:?}");
        assert!(!displayed_id(&previous, shown).is_empty());
        drop(previous);
    }
    let (viewer, _) = open_on(&server, &json!([click, click]));
    let opening = until_rest(&server, &viewer);
    let shown = opening.last().expect("clicked twice");
    assert!(is_current(shown), "{opening:?}");
    assert!(viewer.picture(shown).contains(&result));
    let before = server.worker_requests(SCRIPT);
    server.tell_as_next_dev();
    let cards = until_rest(&server, &viewer);
    assert!(
        server.worker_requests(SCRIPT) > before,
        "no replay after the word"
    );
    let last = cards.last().expect("a card");
    assert!(is_current(last), "{cards:?}");
    assert!(viewer.picture(last).contains(&result));
    if changed {
        assert_ne!(
            shown.picture, last.picture,
            "visible intermediate text changed: {cards:?}"
        );
    } else {
        assert_eq!(cards, std::slice::from_ref(shown));
    }
}

#[test]
fn moved_name_with_later_language_change() {
    across_a_move(
        PAGE.to_owned(),
        "",
        "document.documentElement.setAttribute('lang','ko');",
        false,
    );
}

#[test]
fn moved_name_shown_only_between_the_two_clicks() {
    across_a_move(
        id_page("none"),
        "const style = document.createElement('style');
        style.id = 'early-style'; style.textContent = 'main > script { display:block }';
        document.head.appendChild(style);",
        "document.querySelector('#early-style').remove();",
        true,
    );
}

#[test]
fn moved_name_with_an_inserted_sibling() {
    across_a_move(
        id_page("none"),
        "",
        "const title = document.createElement('span');
        title.textContent = 'Second click'; const main = document.querySelector('main');
        main.insertBefore(title, main.firstChild);",
        false,
    );
}

#[test]
fn moved_name_with_changed_script_attributes() {
    across_a_move(
        id_page("none"),
        "",
        "document.querySelector('main > script').setAttribute('data-phase','done');",
        false,
    );
}

#[test]
fn moved_name_while_kept_inside_main() {
    across_a_move(id_page("none"), "", "", false);
}

#[test]
fn a_script_shown_by_an_adopted_sheet_between_clicks_counts() {
    across_a_move(
        id_page("none"),
        "const sheet = new CSSStyleSheet();
         sheet.insertRule('main > script { display:block }', 0);
         document.adoptedStyleSheets = [sheet];",
        "document.adoptedStyleSheets = [];",
        true,
    );
}

#[test]
fn moved_name_past_a_new_script() {
    across_a_move(
        id_page("none"),
        "",
        "const script = document.createElement('script');
         const main = document.querySelector('main');
         main.insertBefore(script, main.firstChild);",
        false,
    );
}

#[test]
fn moved_name_still_counts_when_shown_before_a_script_was_inserted() {
    across_a_move(
        id_page("none"),
        "const style = document.createElement('style');
         style.id = 'early-style'; style.textContent = 'main > script { display:block }';
         document.head.appendChild(style);",
        "document.querySelector('#early-style').remove();
         const main = document.querySelector('main');
         main.insertBefore(document.createElement('script'), main.firstChild);",
        true,
    );
}

#[test]
fn unchanged_url_shown_only_between_the_two_clicks() {
    across_clicks(
        id_page("none"),
        "const style = document.createElement('style');
         style.id = 'early-style'; style.textContent = 'main > script { display:block }';
         document.head.appendChild(style);",
        "document.querySelector('#early-style').remove();",
        "",
        true,
    );
}

#[test]
fn unchanged_url_stays_on_the_same_two_clicks() {
    across_clicks(id_page("none"), "", "", "", false);
}

#[test]
fn unchanged_url_with_later_language_change() {
    across_clicks(
        PAGE.to_owned(),
        "",
        "document.documentElement.setAttribute('lang','ko');",
        "",
        false,
    );
}

/// An ID drawn on a canvas is visible even though the script itself is hidden.
fn clicked_canvas(steps: usize, visible: bool) {
    let server = Server::default();
    server.speak_as_next_dev();
    let page = id_page("none").replace(
        "</main>",
        "<canvas width=\"300\" height=\"80\"></canvas></main>",
    );
    server.give("/", Some(page));
    let client = CLIENT.replace(
        "button.textContent = `Count ${++count}`;",
        &format!(
            "const c = document.querySelector('canvas');
            if (++count === 1) c.getContext('2d').fillText({}, 10, 20);
            if (count === 2) c.remove();
            button.textContent = 'Clicked ' + count;",
            if visible { "self.__next_r" } else { "'Static'" }
        ),
    );
    server.give(SCRIPT, Some(client));
    let clicks = vec![json!({"kind":"click","targetId":"count"}); steps];
    let (viewer, _) = open_on(&server, &json!(clicks));
    let opening = until_rest(&server, &viewer);
    let first = opening.last().expect("a clicked page");
    let picture = viewer.picture(first);
    let expected = format!("Clicked {steps}");
    assert!(
        is_current(first) && picture.contains(&expected),
        "{opening:?}"
    );
    fn frame(value: &serde_json::Value) -> Option<&serde_json::Value> {
        match value {
            serde_json::Value::Array(items) => items.iter().find_map(frame),
            serde_json::Value::Object(object) => object
                .get("data-dui-canvas-frame")
                .map(|p| &p["value"]["commands"])
                .or_else(|| object.values().find_map(frame)),
            _ => None,
        }
    }
    let model: serde_json::Value = serde_json::from_str(&picture).expect("model");
    if steps == 1 {
        let commands = frame(&model).expect("canvas commands");
        let name = commands[0][1].as_str().expect("text");
        assert_eq!(commands[0][0], "fillText");
        assert!(
            name.starts_with("document-") && name.len() == "document-".len() + 16,
            "{commands}"
        );
    } else {
        assert!(frame(&model).is_none(), "the canvas was removed");
    }
    let before = server.worker_requests(SCRIPT);
    server.tell_as_next_dev();
    let changed = until_rest(&server, &viewer);
    let after = changed.last().expect("card");
    assert!(
        server.worker_requests(SCRIPT) > before
            && is_current(after)
            && viewer.picture(after).contains(&expected),
        "{changed:?}"
    );
    if visible {
        assert_ne!(
            first.picture, after.picture,
            "the canvas text changed after the replay: {changed:?}"
        );
        if steps == 1 {
            let next: serde_json::Value =
                serde_json::from_str(&viewer.picture(after)).expect("model");
            assert_ne!(frame(&model), frame(&next));
        }
    } else {
        assert_eq!(changed, std::slice::from_ref(first));
    }
}
#[test]
fn canvas_id_on_the_final_page_changes_the_picture() {
    clicked_canvas(1, true);
}
#[test]
fn canvas_id_on_the_first_of_three_clicks_changes_the_picture() {
    clicked_canvas(3, true);
}
#[test]
fn canvas_with_fixed_text_between_clicks_keeps_the_picture() {
    clicked_canvas(3, false);
}

fn width_of_connection(after: bool, edit: bool) {
    let document = PAGE
        .replace("document-{{id}}", "document-{{varying_id}}")
        .replace("Shop", "가게")
        .replace("self.__next_r = ", "self.__next_r =\r\n")
        .replace("';</script>", "';\r</script>");
    let style = "<style>button{color:red}</style>";
    let page = if after {
        document.replace("</head>", &format!("{style}</head>"))
    } else {
        document.replace("<head>", &format!("<head>{style}"))
    };
    let (server, viewer, _) =
        opened_with_page(&json!([{"kind":"click","targetId":"count"}]), page.clone());
    let opening = until_rest(&server, &viewer);
    let first = opening.last().expect("first");
    assert!(is_current(first) && viewer.picture(first).contains("Count 1"));
    if edit {
        server.give("/", Some(page.replace("color:red", "color:blue")));
    }
    let before = server.worker_requests(SCRIPT);
    server.tell_as_next_dev();
    let later = until_rest(&server, &viewer);
    let last = later.last().expect("last");
    assert!(
        server.worker_requests(SCRIPT) > before
            && is_current(last)
            && viewer.picture(last).contains("Count 1"),
        "{later:?}"
    );
    if edit {
        assert_ne!(first.picture, last.picture);
    } else {
        assert_eq!(later, std::slice::from_ref(first));
    }
}
#[test]
fn connection_length_before_the_stylesheet_keeps_the_picture() {
    width_of_connection(true, false);
}
#[test]
fn connection_length_after_the_stylesheet_keeps_the_picture() {
    width_of_connection(false, false);
}
#[test]
fn connection_length_must_not_hide_a_stylesheet_edit() {
    width_of_connection(true, true);
}

#[test]
fn reading_styles_and_canvases_must_not_change_the_next_click() {
    let server = Server::default();
    server.speak_as_next_dev();
    server.give(
        "/",
        Some(id_page("none").replace("</main>", "<canvas></canvas></main>")),
    );
    server.give(
        SCRIPT,
        Some(CLIENT.replace(
            "button.textContent = `Count ${++count}`;",
            r#"
        const c = document.querySelector('canvas');
        if (++count === 1) {
          const style = document.querySelector('style');
          for (const key of ['sheet', 'localName', 'baseURI', 'textContent']) {
            const value = style[key];
            Object.defineProperty(style, key, {get() { button.read = key; return value; }});
          }
          for (const key of ['getAttribute', 'closest']) {
            const access = style[key];
            style[key] = function(...args) { button.read = key; return access.apply(this, args); };
          }
          const select = document.querySelectorAll;
          document.querySelectorAll = function(selector) {
            if (selector === 'canvas' || selector === 'style, link') button.read = selector;
            return select.call(this, selector);
          };
          for (const [key, size] of [['width', 300], ['height', 150], ['isConnected', true]]) {
            Object.defineProperty(c, key, {
              get() { button.read = key; return size; }
            });
          }
        } else {
          button.textContent = button.read ? 'Observed ' + button.read : 'Untouched';
          c.remove();
        }
        "#,
        )),
    );
    let clicks = vec![json!({"kind":"click","targetId":"count"}); 2];
    let (viewer, _) = open_on(&server, &json!(clicks));
    let opening = until_rest(&server, &viewer);
    let shown = opening.last().expect("clicked");
    assert!(is_current(shown), "{opening:?}");
    let picture = viewer.picture(shown);
    assert!(
        picture.contains("Untouched") && !picture.contains("Observed"),
        "{picture}"
    );
}
