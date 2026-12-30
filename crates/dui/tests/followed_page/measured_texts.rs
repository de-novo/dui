//! A page that measures one text after another in an element of its own and draws only what it has
//! a size for, as a chart does with the labels of its axis.

use super::developer_server::{
    Card, EACH_LOAD, LONGER_EACH_LOAD, PATIENCE, Server, Viewer, is_current, next,
};
use serde_json::json;
use std::{
    thread,
    time::{Duration, Instant},
};

const PAGE: &str = "<!doctype html><html><head><title>Axis</title></head><body><main></main><button id=\"more\">More</button>\
                    <script type=\"module\" src=\"/main.js\"></script></body></html>";
/// Every mark names its text, how wide that was and how many updates came before.
const SCRIPT: &str = "import { labels } from '/labels.js';
const ruler = document.createElement('span');
ruler.style.cssText = 'position:absolute;top:-10000px;left:0px;white-space:pre';
document.body.appendChild(ruler);
let updates = 0;
globalThis.draw = (names, size) => {
  ruler.style.fontSize = size;
  const main = document.querySelector('main');
  main.replaceChildren();
  for (const name of names) {
    ruler.textContent = name;
    const width = Math.ceil(ruler.getBoundingClientRect().width);
    if (!(width > 0)) continue;
    const mark = main.appendChild(document.createElement('p'));
    mark.style.width = width + 'px';
    mark.textContent = `${name} ${width} after ${updates};`;
  }
  updates += 1;
};
draw(labels, '16px');
new EventSource('/events').onmessage = ({ data }) => {
  if (data === 'saved') location.reload();
  else import(data);
};
document.querySelector('button').onclick = () => draw(['November'], '32px');";

fn labels(names: &str) -> String {
    format!("export const labels = '{names}'.split(' ');")
}

fn opened(files: &[(&str, &str)]) -> (Server, Viewer) {
    let server = Server::default();
    server.give("/", Some(PAGE.to_owned()));
    server.give("/main.js", Some(SCRIPT.to_owned()));
    server.give("/labels.js", Some(labels("Jan December")));
    let page = [("index.html", PAGE), ("main.js", SCRIPT)];
    let viewer = Viewer::over(&server, &[&page, files].concat());
    (server, viewer)
}

/// How wide the text `name` is in the picture that shows `updates` updates.
fn width(shown: &str, name: &str, updates: u32) -> u32 {
    let (_, rest) = shown
        .split_once(&format!("{name} "))
        .unwrap_or_else(|| panic!("no {name} in {shown}"));
    let (width, _) = rest
        .split_once(&format!(" after {updates};"))
        .expect("the updates");
    let number = width.parse();
    number.unwrap_or_else(|_| panic!("{name} is {width}"))
}

/// How long nothing may happen. A page that opens again and again does so within a few seconds.
const REST: Duration = Duration::from_secs(5);

/// The page runs once more to stay open and, with steps, to compare them. After that not again,
/// however long a slow machine takes for these runs.
fn rests(server: &Server, viewer: &Viewer) -> Card {
    viewer.until("the page shows", is_current);
    let now = || (viewer.card(), server.worker_requests("/main.js"));
    let started = Instant::now();
    let mut last = now();
    let mut since = Instant::now();
    while since.elapsed() < REST {
        assert!(
            started.elapsed() < PATIENCE,
            "it comes to no rest: {last:?}"
        );
        thread::sleep(Duration::from_millis(50));
        let next = now();
        if next != last || !is_current(&next.0) {
            last = next;
            since = Instant::now();
        }
    }
    last.0
}

#[test]
fn a_page_at_rest_starts_no_new_run_and_measures_again_after_a_change() {
    let (server, viewer) = opened(&[]);
    let card = rests(&server, &viewer);
    let shown = viewer.picture(&card);
    let first = width(&shown, "December", 0);

    // The same text in the same element, in the page that stayed open.
    server.update("/update.js?1", "draw(['December'], '32px');");
    let card = next(&viewer, "the update shows", &card);
    let shown = viewer.picture(&card);
    let second = width(&shown, "December", 1);
    assert!(second.abs_diff(2 * first) <= 1, "{first} and {second}");

    server.give("/labels.js", Some(labels("Jan November")));
    server.tell("saved");
    let card = next(&viewer, "the save shows", &card);
    assert!(width(&viewer.picture(&card), "November", 0) > first);
}

#[test]
fn a_click_that_opens_something_with_new_sizes_measures_it() {
    let inputs = json!({"defaultState":"default","states":{"default":{"execution":{
        "replay":{"id":"open-more","steps":[{"kind":"click","targetId":"more"}]}
    }}}});
    let profile = json!({ "sourceInputs": inputs }).to_string();
    let (server, viewer) = opened(&[("main.ts", ""), ("dui.json", &profile)]);
    let card = rests(&server, &viewer);
    let clicked = width(&viewer.picture(&card), "November", 1);

    let larger = SCRIPT.replace("32px", "48px");
    server.give("/main.js", Some(larger));
    server.tell("saved");
    let card = next(&viewer, "the save shows", &card);
    let saved = width(&viewer.picture(&card), "November", 1);
    assert!(
        saved.abs_diff(clicked * 3 / 2) <= 2,
        "{clicked} and {saved}"
    );
}

/// The page as a server sends it that writes a new id into a script of each document. Another
/// script is displayed, as the one that holds the tools of `next dev`.
fn page_with_an_id(head: &str, words: &str) -> String {
    let id = format!(
        "<p>{words}</p><div><script>self.request = '{EACH_LOAD}';</script></div>\
         <script class=\"tools\" type=\"text/plain\">Tools of {words}</script>"
    );
    let head = &format!("<style>.tools {{ display: inline-block }}</style>{head}");
    let page = PAGE.replace("<body>", &format!("<body>{id}"));
    page.replace("</head>", &format!("{head}</head>"))
}

#[test]
fn a_new_id_in_a_script_of_each_load_keeps_the_sizes() {
    let (server, viewer) = opened(&[]);
    let card = rests(&server, &viewer);
    let plain = width(&viewer.picture(&card), "December", 0);

    server.give("/", Some(page_with_an_id("", "Sales")));
    server.tell("saved");
    viewer.until("the save shows", |card| {
        is_current(card) && viewer.picture(card).contains("Sales")
    });
    let card = rests(&server, &viewer);
    assert_eq!(width(&viewer.picture(&card), "December", 0), plain);
}

#[test]
fn a_page_with_a_new_id_measures_again_after_a_change_beside_it() {
    let (server, viewer) = opened(&[]);
    server.give("/", Some(page_with_an_id("", "Sales")));
    server.tell("saved");
    viewer.until("the first save shows", |card| {
        is_current(card) && viewer.picture(card).contains("Sales")
    });
    let card = rests(&server, &viewer);
    let first = width(&viewer.picture(&card), "December", 0);

    let wide = "<style>span { letter-spacing: 10px }</style>";
    server.give("/", Some(page_with_an_id(wide, "Costs")));
    server.tell("saved");
    viewer.until("the second save shows", |card| {
        is_current(card) && viewer.picture(card).contains("Costs")
    });
    let card = rests(&server, &viewer);
    let wider = width(&viewer.picture(&card), "December", 0);
    assert!(wider.abs_diff(first + 80) <= 1, "{first} and {wider}");
}

/// The page that stays open has another text in its displayed script than the run before it, so
/// it may not get the width of that one.
#[test]
fn a_displayed_script_that_differs_in_each_load_has_its_own_size() {
    let (server, viewer) = opened(&[]);
    let measured = SCRIPT.replace(
        "\nnew EventSource",
        "\nconst tools = document.querySelector('.tools');
const shelf = Math.ceil(tools.getBoundingClientRect().width);
document.querySelector('main').append(`Shelf ${shelf} after 0; Letters ${tools.textContent.length} after 0;`);
new EventSource",
    );
    server.give("/main.js", Some(measured));
    let after = |words: &str| {
        let page = page_with_an_id("", words);
        let page = page.replace(&format!("Tools of {words}"), LONGER_EACH_LOAD);
        server.give("/", Some(page));
        server.tell("saved");
        viewer.until("the save shows", |card| {
            is_current(card) && viewer.picture(card).contains(words)
        });
        let shown = viewer.picture(&rests(&server, &viewer));
        (width(&shown, "Shelf", 0), width(&shown, "Letters", 0))
    };
    let (first, letters) = after("Sales");
    let (second, more) = after("Costs");
    assert!(more > letters, "{letters} and {more}");
    // Every letter is as wide as the others.
    assert!(
        (first * more).abs_diff(second * letters) <= letters + more,
        "{first} for {letters} and {second} for {more}"
    );
}
