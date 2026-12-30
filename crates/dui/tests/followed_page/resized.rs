//! What an open page hears of an element that it watches with a `ResizeObserver`. A page that
//! opens again is told of no update, so their count shows that the page stayed open.

use super::developer_server::{Card, Server, Viewer, is_current, next};

/// The callback writes beside the watched element, so it changes no size that it watches.
const SCRIPT: &str = r#"
const main = document.querySelector('main');
const [box, told, aside, note] = [0, 0, 0, 0].map(() => main.appendChild(document.createElement('div')));
box.style.cssText = 'width:160px;height:24px';
let updates = 0;
const sizes = [];
globalThis.write = () => {
  told.textContent = `Told ${sizes.join(' ')} after ${updates} updates`;
};
new ResizeObserver(([{ contentRect }]) => {
  sizes.push(`${contentRect.width}x${contentRect.height}`);
  write();
}).observe(box);
globalThis.update = (width, text) => {
  updates += 1;
  box.style.width = `${width}px`;
  aside.textContent = text;
  write();
};
globalThis.listens = (text) => {
  note.textContent = text;
};
new EventSource('/events').onmessage = ({ data }) => import(data);
"#;

/// The page as soon as it listens, and its picture. No update has come to it yet.
fn opened(script: &str) -> (Server, Viewer, Card) {
    let page = "<!doctype html><html><head><title>Size</title></head><body><main></main>\
                <script type=\"module\" src=\"/main.js\"></script></body></html>";
    let server = Server::default();
    server.give("/", Some(page.to_owned()));
    server.give("/main.js", Some(script.to_owned()));
    let viewer = Viewer::over(&server, &[("index.html", page), ("main.js", script)]);
    let card = viewer.until_it_listens(&server, ["listens('once');", "listens('twice');"]);
    let shown = viewer.picture(&card);
    assert!(shown.contains("Told 160x24 after 0 updates"), "{shown}");
    (server, viewer, card)
}

/// Sends the update number `count` once and gives the picture that it leads to.
fn update(server: &Server, viewer: &Viewer, card: &mut Card, count: u32, script: &str) -> String {
    server.update_once(&format!("/update.js?{count}"), script);
    *card = next(viewer, "the update shows", card);
    viewer.picture(card)
}

#[test]
fn a_watched_element_that_an_update_resizes_is_told_again() {
    let (server, viewer, mut card) = opened(SCRIPT);
    for (count, width, told) in [
        (1, 240, "Told 160x24 240x24 after 1 updates"),
        (2, 300, "Told 160x24 240x24 300x24 after 2 updates"),
    ] {
        let script = format!("update({width}, 'Save {count}');");
        let shown = update(&server, &viewer, &mut card, count, &script);
        assert!(shown.contains(told), "{shown}");
        assert!(!shown.contains("layout-read-unknown"), "{shown}");
    }
}

#[test]
fn a_watched_element_that_keeps_its_size_is_not_told_again() {
    let (server, viewer, mut card) = opened(SCRIPT);
    for count in [1, 2] {
        let script = format!("update(160, 'Save {count}');");
        let shown = update(&server, &viewer, &mut card, count, &script);
        assert!(shown.contains(&format!("Save {count}")), "{shown}");
        let told = format!("Told 160x24 after {count} updates");
        assert!(shown.contains(&told), "{shown}");
    }
}

#[test]
fn a_watched_element_that_is_let_go_is_not_told_again() {
    let script = SCRIPT.replace(
        "sizes.push(`${contentRect.width}x${contentRect.height}`);",
        "sizes.push(`${contentRect.width}x${contentRect.height}`); watcher.disconnect();",
    );
    let script = script.replace("new ResizeObserver", "const watcher = new ResizeObserver");
    let script = script.replace("}).observe(box);", "});\nwatcher.observe(box);");
    let (server, viewer, mut card) = opened(&script);
    for (count, width) in [(1, 240), (2, 300)] {
        let script = format!("update({width}, 'Save {count}');");
        let shown = update(&server, &viewer, &mut card, count, &script);
        let told = format!("Told 160x24 after {count} updates");
        assert!(shown.contains(&told), "{shown}");
    }
}

/// The size that a page read once was right at that time, and nobody asks a browser again.
#[test]
fn a_size_that_was_read_at_the_opening_does_not_end_the_page() {
    let script = SCRIPT.replace(
        "new ResizeObserver(([{ contentRect }]) => {",
        "const contentRect = box.getBoundingClientRect();\n{",
    );
    let script = script.replace("}).observe(box);", "}");
    let (server, viewer, mut card) = opened(&script);
    for (count, width) in [(1, 240), (2, 300)] {
        let script = format!("update({width}, 'Save {count}');");
        let shown = update(&server, &viewer, &mut card, count, &script);
        let told = format!("Told 160x24 after {count} updates");
        assert!(shown.contains(&told), "{shown}");
    }
}

/// All sizes are gathered before the first callback, which can change the page.
#[test]
fn every_observer_of_a_page_hears_of_the_same_change() {
    let script = SCRIPT.replace(
        "globalThis.update =",
        "const second = main.appendChild(document.createElement('div'));
         new ResizeObserver(([{ contentRect }]) => {
           second.textContent = `Second ${contentRect.width}`;
         }).observe(main);
         new ResizeObserver(([{ contentRect }]) => {
           aside.title = `third ${contentRect.width}`;
         }).observe(box);
         globalThis.update =",
    );
    let script = script.replace(
        "box.style.width = `${width}px`;",
        "box.style.width = `${width}px`; main.style.width = `${width + 100}px`;",
    );
    let (server, viewer, mut card) = opened(&script);
    let shown = update(&server, &viewer, &mut card, 1, "update(240, 'Save 1');");
    for told in [
        "Told 160x24 240x24 after 1 updates",
        "Second 340",
        "third 240",
    ] {
        assert!(shown.contains(told), "{told}: {shown}");
    }
}

/// An observer that changes what it watches would never end. Its page opens afresh then.
#[test]
fn an_observer_that_goes_on_resizing_ends_its_page_at_the_limit() {
    let script = SCRIPT.replace(
        "  write();\n}).observe(box);",
        "  if (updates) box.style.width = `${contentRect.width + 10}px`;
           write();\n}).observe(box);",
    );
    let (server, viewer, card) = opened(&script);
    server.update_once("/update.js?1", "update(240, 'Save 1');");
    let limited = next(&viewer, "the update shows", &card);
    let shown = viewer.picture(&limited);
    let told = "Told 160x24 240x24 250x24 260x24 270x24 after 1 updates";
    assert!(shown.contains(told), "{shown}");
    let live = viewer.live();
    let reason = live["screens"][0]["picture"]["times"]["layoutRefutes"].as_str();
    let reason = reason.unwrap_or_default();
    assert!(
        reason.starts_with("round-limit: ResizeObserver of /html[1]"),
        "{reason}"
    );
    viewer.until("the page opens again", |card| {
        is_current(card)
            && card.picture != limited.picture
            && viewer.picture(card).contains("Told 160x24 after 0 updates")
    });
}
