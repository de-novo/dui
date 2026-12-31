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
    opened_with(steps, PAGE, CLIENT, None)
}

fn opened_with(
    steps: &serde_json::Value,
    page: &str,
    client: &str,
    date: Option<&str>,
) -> (Server, Viewer, Card) {
    let server = Server::default();
    *server.date.lock().expect("date") = date.map(str::to_owned);
    server.speak_as_next_dev();
    server.give("/", Some(page.to_owned()));
    server.give(SCRIPT, Some(client.to_owned()));
    let profile = json!({"sourceInputs": {"defaultState": "default", "states": {"default": {
        "execution": {"replay": {"id": "count", "steps": steps}}
    }}}});
    let profile = if steps.is_null() {
        "{}".to_owned()
    } else {
        profile.to_string()
    };
    let viewer = Viewer::over(
        &server,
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
    (server, viewer, card)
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

#[test]
fn trial_clock_report() {
    let page = PAGE.replace(
        "<p>Open today</p>",
        "<p>Open today</p><p id=\"day\">{{date}}</p>",
    );
    let clients = [
        ("server only", ""),
        (
            "client writes its own",
            "const day = document.querySelector('#day'); day.textContent = new Date().toUTCString();",
        ),
        (
            "client fails on another text",
            "const day = document.querySelector('#day'); if (day.textContent !== new Date().toUTCString()) throw new Error('Hydration failed');",
        ),
    ];
    for (name, more) in clients {
        let client = CLIENT.replace("let count = 0;", &format!("{more} let count = 0;"));
        let date = |time: &str| format!("Thu, 31 Dec 2026 {time} GMT");
        let (server, viewer, _) = opened_with(
            &json!([{"kind": "click", "targetId": "count"}]),
            &page,
            &client,
            Some(&date("04:05:06")),
        );
        until_rest(&server, &viewer);
        println!("CLOCK {name}: opening {:?}", viewer.card());
        for time in ["04:05:06", "04:08:09", "04:08:09", "04:11:12"] {
            *server.date.lock().expect("date") = Some(date(time));
            let before = server.questions("/");
            server.tell_as_next_dev();
            let cards = until_rest(&server, &viewer);
            let said = cards
                .iter()
                .map(|card| format!("{} {:?} {}", card.condition, card.picture, card.reason))
                .collect::<Vec<_>>();
            println!(
                "CLOCK {name} {time}: documents {} cards {said:?}",
                server.questions("/") - before
            );
        }
    }
}
