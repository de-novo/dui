//! A page whose last size is another one with each answer. Its picture shows, and only one whose
//! sizes agree with its layout is called current.

use super::developer_server::{Card, Server, Viewer, is_current};

const PAGE: &str = "<!doctype html><html><head><title>Sizes</title></head><body><h1>Notes</h1>\
                    <main></main><script type=\"module\" src=\"/main.js\"></script></body></html>";
/// Fewer layouts than one run of a page may ask for, and more than all its runs together may.
const FEW: usize = 3;
const TOO_MANY: usize = 200;

/// Asks for the size of a box with `count` widths, one after the other. After too many of them it
/// also makes another box wider than it was told: the answer is that of the run before then, so
/// that box never has the size that the page was told.
fn script(words: &str, count: usize) -> String {
    let more = if count == TOO_MANY { 10 } else { 0 };
    format!(
        "new EventSource('/events').onmessage = () => location.reload();
const box = document.createElement('div');
box.textContent = '{words}';
document.querySelector('main').append(box);
let sum = 0;
for (let width = 101; width <= 100 + {count}; width += 1) {{
  box.style.width = `${{width}}px`;
  sum += box.getBoundingClientRect().width;
}}
box.title = `${{sum}}`;
const late = document.createElement('div');
late.style.cssText = 'width:50px;height:30px';
document.querySelector('main').append(late);
late.style.width = `${{(late.getBoundingClientRect().width || 50) + {more}}}px`;"
    )
}

fn opened(count: usize) -> (Server, Viewer) {
    let server = Server::default();
    let script = script("one", count);
    server.give("/", Some(PAGE.to_owned()));
    server.give("/main.js", Some(script.clone()));
    let files = [("index.html", PAGE), ("main.js", script.as_str())];
    let viewer = Viewer::over(&server, &files);
    (server, viewer)
}

fn save(server: &Server, viewer: &Viewer, words: &str, count: usize) {
    server.wait_for_the_open_page();
    let script = script(words, count);
    server.give("/main.js", Some(script.clone()));
    viewer.save_file("main.js", &script);
    server.tell("saved");
}

/// The card with a picture of these words, which it says are not final.
fn not_final(viewer: &Viewer, words: &str) -> Card {
    let card = viewer.until("the picture shows as one that is not final", |card| {
        assert!(
            !(is_current(card) && viewer.picture(card).contains(words)),
            "{card:?}"
        );
        card.reason.contains("did not agree") && viewer.picture(card).contains(words)
    });
    assert_eq!(card.condition, "failed", "{card:?}");
    assert!(card.partial, "{card:?}");
    card
}

fn current(viewer: &Viewer, words: &str) -> Card {
    let card = viewer.until("the final picture shows", |card| {
        is_current(card) && viewer.picture(card).contains(words)
    });
    assert!(!card.partial, "{card:?}");
    card
}

#[test]
fn a_first_picture_whose_sizes_do_not_agree_is_shown_and_not_called_current() {
    let (server, viewer) = opened(TOO_MANY);
    not_final(&viewer, "one");
    save(&server, &viewer, "two", FEW);
    current(&viewer, "two");
}

#[test]
fn a_later_picture_whose_sizes_do_not_agree_takes_the_place_and_not_the_name() {
    let (server, viewer) = opened(FEW);
    let first = current(&viewer, "one");
    save(&server, &viewer, "two", TOO_MANY);
    let second = not_final(&viewer, "two");
    assert_ne!(second.picture, first.picture);
    save(&server, &viewer, "three", FEW);
    current(&viewer, "three");
}

fn complete(card: &Card) -> bool {
    assert!(!card.reason.contains("did not agree"), "{card:?}");
    card.picture.is_some() && !card.partial
}

#[test]
fn the_next_picture_does_not_make_the_loading_picture_complete() {
    use super::developer_server::card;
    use serde_json::json;

    let early =
        json!({"condition": "loading", "picture": {"number": 9, "times": {"partial": true}}});
    let final_picture = json!({"condition": "current", "picture": {"number": 10, "times": {}}});
    let first = [&early, &final_picture]
        .into_iter()
        .map(card)
        .find(complete)
        .expect("a complete picture");
    assert_eq!(first.picture, Some(10));
    assert!(is_current(&first));

    // A complete picture still marked loading must reach the assertion in the test below.
    let mut loading = first;
    loading.condition = "loading".into();
    assert!(complete(&loading));
}

#[test]
fn a_page_whose_sizes_agree_is_current_with_its_first_complete_picture() {
    let (_server, viewer) = opened(FEW);
    let card = viewer.until("the complete picture shows", complete);
    assert!(is_current(&card), "{card:?}");
}

#[test]
fn an_unsettled_clicked_picture_keeps_listening_for_the_repair() {
    let server = Server::default();
    let page = PAGE.replace("<main>", "<button id='try'>Try</button><main>");
    let profile = serde_json::json!({"sourceInputs":{"defaultState":"default","states":{
        "default":{"execution":{"replay":{"id":"try","steps":[{"kind":"click","targetId":"try"}]}}}
    }}})
    .to_string();
    let clicked = |words, count| {
        format!(
            "{}\ndocument.querySelector('button').onclick = event => event.target.textContent = 'Clicked';",
            script(words, count)
        )
    };
    let first = clicked("one", TOO_MANY);
    server.give("/", Some(page.clone()));
    server.give("/main.js", Some(first.clone()));
    let viewer = Viewer::over(
        &server,
        &[
            ("index.html", &page),
            ("main.js", &first),
            ("dui.json", &profile),
        ],
    );
    let partial = not_final(&viewer, "one");
    assert!(viewer.picture(&partial).contains("Clicked"));
    server.wait_for_the_open_page();
    let repaired = clicked("two", FEW);
    server.give("/main.js", Some(repaired.clone()));
    viewer.save_file("main.js", &repaired);
    server.tell("saved");
    let final_card = current(&viewer, "two");
    assert!(viewer.picture(&final_card).contains("Clicked"));
}
