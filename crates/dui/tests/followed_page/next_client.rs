//! The client part of a page of `next dev`. In development Next.js lets React take over the HTML
//! of the server only when it has read all debug data of the page, which come over the connection
//! of the hot reload. Until then the page looks complete, and no effect and no click works.
//!
//! This server only says what Next.js 16.4 says. A later Next.js can say something else, and these
//! tests do not notice that.

use super::developer_server::{Card, Server, Viewer};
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
/// The same order as in `web-socket.js`, `debug-channel.js` and `app-index.js` of Next.js.
const CLIENT: &str = "(() => {
  const pairs = new Map();
  const pairOf = (name) => {
    if (!pairs.has(name)) {
      const { readable, writable } = new TransformStream();
      pairs.set(name, { readable, writer: writable.getWriter() });
    }
    return pairs.get(name);
  };
  const socket = new WebSocket(`ws://${location.host}/_next/hmr?id=${self.__next_r}`);
  socket.binaryType = 'arraybuffer';
  socket.onmessage = ({ data }) => {
    if (!(data instanceof ArrayBuffer)) return void JSON.parse(data);
    const view = new DataView(data);
    if (view.getUint8(0) !== 0) throw new Error('another message');
    const start = 2 + view.getUint8(1);
    const { writer } = pairOf(new TextDecoder().decode(new Uint8Array(data, 2, start - 2)));
    const chunk = data.byteLength > start ? new Uint8Array(data, start) : null;
    writer.ready.then(() => (chunk ? writer.write(chunk) : writer.close()));
  };
  const takeOver = () => {
    let count = 0;
    const button = document.querySelector('#count');
    button.onclick = () => { button.textContent = `Count ${++count}`; };
    document.querySelector('h1').textContent = 'Good afternoon';
  };
  const reader = pairOf(self.__next_r).readable.getReader();
  const read = ({ done }) => (done ? takeOver() : reader.read().then(read));
  reader.read().then(read);
})();";

/// What the first card shows that is not `loading` any more, after these `steps`.
fn first_card(steps: &serde_json::Value) -> String {
    let (_server, viewer, card) = opened(steps, PAGE);
    viewer.picture(&card)
}

fn opened(steps: &serde_json::Value, page: &str) -> (Server, Viewer, Card) {
    let server = Server::default();
    server.speak_as_next_dev();
    server.give("/", Some(page.to_owned()));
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

fn report(name: &str, steps: &serde_json::Value, page: &str) {
    let (server, viewer, _) = opened(steps, page);
    let watch = |what: &str, seconds: u64| {
        let (started, before) = (std::time::Instant::now(), server.questions("/"));
        let mut last = None;
        while started.elapsed().as_secs() < seconds {
            let card = viewer.card();
            if last.as_ref() != Some(&card) {
                println!("{name} {what} {:.2} s {} {:?} documents +{}", started.elapsed().as_secs_f32(), card.condition, card.picture, server.questions("/") - before);
                last = Some(card);
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        println!("{name} {what} end documents +{}", server.questions("/") - before);
    };
    watch("opening", 6);
    for word in ["first", "second"] {
        server.tell_next(r#"{"type":"isrManifest","data":{}}"#);
        watch(word, 6);
    }
}

#[test]
fn trial_report() {
    let same = PAGE.replace("{{number}}", "same");
    let click = json!([{"kind": "click", "targetId": "count"}]);
    report("click/new-id", &click, PAGE);
    report("click/same-id", &click, &same);
    report("plain/new-id", &json!(null), PAGE);
    report("plain/same-id", &json!(null), &same);
}
