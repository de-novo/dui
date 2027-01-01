//! The client part of a page of `next dev`. In development Next.js lets React take over the HTML
//! of the server only when it has read all debug data of the page, which come over the connection
//! of the hot reload. Until then the page looks complete, and no effect and no click works.
//!
//! This server only says what Next.js 16.4 says. A later Next.js can say something else, and these
//! tests do not notice that.

use super::developer_server::{Server, Viewer};
use serde_json::json;

const SOURCE: &str = "'use client';
import { useEffect, useState } from 'react';
export default function Page() {
  const [greeting, setGreeting] = useState('Welcome back');
  const [count, setCount] = useState(0);
  useEffect(() => setGreeting('Good afternoon'), []);
  return <main><h1>{greeting}</h1><button id=\"count\" onClick={() => setCount(count + 1)}>Count {count}</button></main>;
}";
/// What the server makes of it. Every document has its own name.
const PAGE: &str = "<!doctype html><html lang=\"en\"><head><title>Shop</title>\
    <script>self.__next_r = 'document-{{number}}';</script></head>\
    <body><main><h1>Welcome back</h1><button id=\"count\">Count 0</button></main>\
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
    let server = Server::default();
    server.speak_as_next_dev();
    server.give("/", Some(PAGE.to_owned()));
    server.give("/_next/static/chunks/main.js", Some(CLIENT.to_owned()));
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
    viewer.picture(&card)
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
