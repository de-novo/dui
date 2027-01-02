//! What an open page is told when a save makes it measure an element that it already had.

use super::developer_server::{Card, Server, Viewer, is_current, next};

/// The first load has 160px. Only an update counts, and a page that opens again is told of none of
/// them, so the second count shows that the page stayed open.
const SCRIPT: &str = r#"
const box = document.createElement('div');
document.querySelector('main').appendChild(box);
globalThis.measure = (width, count) => {
  box.style.width = width;
  box.style.height = '24px';
  const { width: measured, height } = box.getBoundingClientRect();
  box.textContent = `Measured ${measured}x${height} after ${count} updates`;
};
let updates = 0;
globalThis.update = (width) => measure(width, ++updates);
measure('160px', 0);
new EventSource('/events').onmessage = ({ data }) => import(data);
"#;
const UNRELATED: &str = "aside{color:rgb(1, 2, 3)}";

fn page(head: &str) -> String {
    format!(
        "<!doctype html><html><head><title>Size</title>{head}</head><body><main></main>\
         <script type=\"module\" src=\"/main.js\"></script></body></html>"
    )
}

fn opened(head: &str, script: &str) -> (Server, Viewer) {
    let server = Server::default();
    let page = page(head);
    server.give("/", Some(page.clone()));
    server.give("/main.js", Some(script.to_owned()));
    server.give("/site.css", Some(UNRELATED.to_owned()));
    let files = [
        ("index.html", page.as_str()),
        ("main.js", script),
        ("site.css", UNRELATED),
    ];
    let viewer = Viewer::over(&server, &files);
    (server, viewer)
}

/// Follows one page through `widths`. Each update gives one to its element and measures that.
fn measures_again(head: &str, widths: &[&str]) {
    let (server, viewer) = opened(head, SCRIPT);
    let mut card = viewer.until("the page opens", is_current);
    let shown = viewer.picture(&card);
    assert!(shown.contains("Measured 160x24 after 0 updates"), "{shown}");
    server.wait_for_the_open_page();
    for (count, width) in widths.iter().enumerate() {
        let count = count + 1;
        server.update(
            &format!("/update.js?{count}"),
            &format!("update('{width}px');"),
        );
        card = next(&viewer, "the update shows", &card);
        let shown = viewer.picture(&card);
        assert!(
            shown.contains(&format!("Measured {width}x24 after {count} updates")),
            "{shown}"
        );
        assert!(!shown.contains("layout-read-unknown"), "{shown}");
    }
}

#[test]
fn an_update_measures_the_new_width_beside_an_unrelated_sheet() {
    measures_again(
        "<link rel=\"stylesheet\" href=\"/site.css\">",
        &["240", "300"],
    );
}

#[test]
fn an_update_measures_the_new_width_without_a_sheet() {
    measures_again("", &["240", "300"]);
}

#[test]
fn an_update_measures_an_unchanged_width_again() {
    measures_again(
        "<link rel=\"stylesheet\" href=\"/site.css\">",
        &["160", "160"],
    );
}

/// Sends one update whose module is `script`, and gives the picture that it leads to.
fn updated(script: &str) -> String {
    let (server, viewer) = opened("", SCRIPT);
    let card = viewer.until("the page opens", is_current);
    server.wait_for_the_open_page();
    server.update("/update.js?1", script);
    let card = next(&viewer, "the update shows", &card);
    viewer.picture(&card)
}

#[test]
fn each_answer_is_of_the_document_at_its_read() {
    let shown = updated(
        "const box = document.querySelector('main div');
         const widths = [200, 260, 200].map((width) => {
           box.style.width = `${width}px`;
           return box.getBoundingClientRect().width + '/' + box.offsetWidth;
         });
         box.textContent = `Widths ${widths.join(' ')}`;",
    );
    assert!(shown.contains("Widths 200/200 260/260 200/200"), "{shown}");
}

#[test]
fn an_element_in_the_place_of_another_has_its_own_size() {
    let shown = updated(
        "const old = document.querySelector('main div');
         const box = document.createElement('div');
         box.style.cssText = 'width:90px;height:30px';
         old.replaceWith(box);
         const { width, height } = box.getBoundingClientRect();
         const gone = old.getBoundingClientRect().width;
         box.textContent = `New ${width}x${height}, old ${gone}`;",
    );
    assert!(shown.contains("New 90x30, old 0"), "{shown}");
}

#[test]
fn more_layouts_than_an_update_may_have_leave_the_rest_unknown() {
    let shown = updated(
        "const box = document.querySelector('main div');
         const widths = [];
         for (let width = 101; width <= 120; width += 1) {
           box.style.width = `${width}px`;
           widths.push(box.getBoundingClientRect().width);
         }
         box.style.width = '160px';
         const known = widths.filter((width, at) => width === 101 + at).length;
         const unknown = widths.filter(Number.isNaN).length;
         box.textContent = `Known ${known > 0} unknown ${unknown > 0} all ${known + unknown}`;",
    );
    assert!(shown.contains("Known true unknown true all 20"), "{shown}");
    assert!(shown.contains("layout-read"), "{shown}");
}

/// The limit of layouts leaves the new element without an answer. A fresh page reads the script of
/// the server again, and the gate keeps it from that until the card was looked at.
#[test]
fn what_a_page_draws_without_an_answer_takes_no_place_of_a_complete_picture() {
    let (server, viewer) = opened("", SCRIPT);
    let card = viewer.until("the page opens", is_current);
    server.wait_for_the_open_page();
    // The page that stays open is opened after the card is current. On a slow machine that takes
    // longer than the wait, and at the gate it would never listen. One that takes in a word is past
    // that.
    server.update("/listens.js?1", "");
    server.set_gate(Some("/main.js"));
    server.update(
        "/update.js?1",
        "const box = document.querySelector('main div');
         for (let width = 101; width <= 160; width += 1) {
           box.style.width = `${width}px`;
           box.getBoundingClientRect();
         }
         const late = document.createElement('div');
         late.style.cssText = 'width:90px;height:30px';
         document.querySelector('main').append(late);
         late.textContent = `Late ${late.getBoundingClientRect().width}`;",
    );
    let shown = viewer.until("a fresh page is opened", |card| card.condition == "loading");
    assert_eq!(shown.picture, card.picture);
    server.set_gate(None);
    // It comes to the same picture, which can keep its number.
    let shown = viewer.picture(&viewer.until("the fresh page shows", is_current));
    assert!(shown.contains("Measured 160x24 after 0 updates"), "{shown}");
    assert!(!shown.contains("Late"), "{shown}");
}

/// The open page cannot hear of the second save while it waits for the layouts of the first one.
/// Their limits end that wait, and each message has its own.
#[test]
fn a_newer_save_shows_after_the_limited_wait_of_the_one_before() {
    let (server, viewer) = opened("", SCRIPT);
    let card = viewer.until("the page opens", is_current);
    server.wait_for_the_open_page();
    server.update(
        "/update.js?1",
        "const box = document.querySelector('main div');
         for (let width = 101; width <= 160; width += 1) {
           box.style.width = `${width}px`;
           globalThis.unanswered = Number.isNaN(box.getBoundingClientRect().width);
         }
         box.textContent = `Older ${unanswered}`;",
    );
    server.update(
        "/update.js?2",
        "const box = document.querySelector('main div');
         box.style.width = '180px';
         const { width } = box.getBoundingClientRect();
         box.textContent = `Newer ${width} after unanswered ${unanswered}`;",
    );
    let newest = |card: &Card| {
        is_current(card)
            && viewer
                .picture(card)
                .contains("Newer 180 after unanswered true")
    };
    let shown = viewer.until("the newer save shows", newest);
    assert_ne!(shown.picture, card.picture);
}

#[test]
fn a_fresh_page_measures_the_width_of_the_update() {
    let script = SCRIPT.replace("measure('160px', 0)", "measure('240px', 0)");
    for head in ["", "<link rel=\"stylesheet\" href=\"/site.css\">"] {
        let (_server, viewer) = opened(head, &script);
        let shown = viewer.picture(&viewer.until("the page opens", is_current));
        assert!(shown.contains("Measured 240x24 after 0 updates"), "{shown}");
    }
}

/// The page draws in its box only once it knows the size of that. No proof holds inside
/// `content-visibility: auto`, and the save takes it away.
#[test]
fn a_page_is_no_longer_said_to_be_incomplete_once_a_save_makes_its_size_provable() {
    const DRAWS: &str = "
const title = document.createElement('h1');
title.textContent = 'Report';
const box = document.createElement('div');
box.className = 'chart';
document.querySelector('main').append(title, box);
const draw = () => {
  box.textContent = box.getBoundingClientRect().width > 0 ? 'Sales' : '';
};
draw();
globalThis.update = (css) => {
  document.querySelector('style').textContent = css;
  draw();
};
new EventSource('/events').onmessage = ({ data }) => import(data);
";
    let size = ".chart{width:300px;height:100px}";
    let unproven = format!("<style>{size}.chart{{content-visibility:auto}}</style>");
    let (server, viewer) = opened(&unproven, DRAWS);
    let card = viewer.until("the page opens", is_current);
    let shown = viewer.picture(&card);
    assert!(shown.contains("unproven-size"), "{shown}");
    server.wait_for_the_open_page();
    server.update("/update.js?1", &format!("update('{size}');"));
    let card = next(&viewer, "the save shows", &card);
    let shown = viewer.picture(&card);
    assert!(shown.contains("Sales"), "{shown}");
    assert!(!shown.contains("unproven-size"), "{shown}");
}
