//! What the card of a followed page says when a save breaks the page while it runs, and that the
//! repair brings the page back. A small server stands for the developer's.

use super::developer_server::{PAGE, Server, Viewer, is_current, next};
use std::{thread, time::Duration};

/// The same page with a link to a second one, which runs the same script.
const FIRST: &str = r#"<!doctype html><html><head><title>Notes</title></head>
<body><main></main><a href="about.html">About</a><script type="module" src="/main.js"></script></body></html>"#;
/// The third line of the script is line 5, column 3 of `main.ts`.
const MAP: &str = r#"{"version":3,"sources":["main.ts"],"names":[],"mappings":";;AAIE"}"#;

/// The script of the page as the server gives it: `before` runs on its third line, before
/// anything is drawn, and `after` at its end.
fn script(before: &str, after: &str) -> String {
    let map: String = MAP.bytes().map(|byte| format!("%{byte:02x}")).collect();
    format!(
        "new EventSource('/events').onmessage = ({{ data }}) =>
  data === 'saved' ? location.reload() : import(data);
{before};
const note = document.createElement('p');
note.textContent = 'three notes';
document.querySelector('main').append(note);
{after};
//# sourceMappingURL=data:application/json,{map}"
    )
}

#[test]
fn an_error_before_anything_is_drawn_stands_over_the_last_picture_until_the_repair() {
    let server = Server::default();
    let viewer = Viewer::open(&server, &script("", ""));
    let good = viewer.until("the page opens", is_current);
    assert!(viewer.picture(&good).contains("three notes"));

    server.save(Some(script("throw new Error('no notes')", "")));
    let broken = viewer.until("the error shows", |card| card.condition == "failed");
    assert!(broken.reason.contains("no notes"), "{broken:?}");
    assert!(broken.reason.contains("main.ts:5"), "{broken:?}");
    assert_eq!(broken.picture, good.picture, "the last good picture stays");
    // Nothing changes while the error lasts, although the page can be tried again.
    thread::sleep(Duration::from_millis(1500));
    assert_eq!(viewer.card(), broken);

    // The next save does not compile: the old error is over.
    server.save(None);
    let refused = viewer.until("the refusal shows", |card| {
        card.condition == "failed" && card.reason != broken.reason
    });
    assert!(refused.reason.contains("/main.js"), "{refused:?}");

    server.save(Some(script("", "")));
    let repaired = viewer.until("the repair shows", is_current);
    assert!(viewer.picture(&repaired).contains("three notes"));
}

#[test]
fn a_shared_script_that_breaks_opens_each_screen_once_and_the_next_fault_has_its_own_words() {
    let server = Server::default();
    let viewer = Viewer::over(
        &server,
        &[("index.html", FIRST), ("about.html", PAGE)],
        &script("", ""),
    );
    let good = viewer.until_all("the pages open", is_current);
    assert_eq!(good.len(), 2);

    server.save(Some(script("throw new Error('no notes')", "")));
    let broken = viewer.until_all("the error shows", |card| card.reason.contains("no notes"));
    for (name, card) in &broken {
        assert!(card.reason.contains("main.ts:5"), "{name}: {card:?}");
        assert_eq!(card.picture, good[name].picture, "the last good picture");
    }
    thread::sleep(Duration::from_millis(500));
    let openings = server.openings();
    thread::sleep(Duration::from_millis(3000));
    assert_eq!(server.openings(), openings, "nothing opens them again");
    assert_eq!(viewer.cards(), broken);

    server.save(None);
    let refused = viewer.until_all("the refusal shows", |card| card.reason.contains("/main.js"));
    for (name, card) in &refused {
        assert!(!card.reason.contains("no notes"), "{name}: {card:?}");
        assert_eq!(card.picture, good[name].picture, "the last good picture");
    }

    server.save(Some(script("", "")));
    viewer.until_all("the repair shows", is_current);
}

#[test]
fn a_late_error_leaves_the_page_and_is_listed_until_the_repair() {
    let server = Server::default();
    let viewer = Viewer::open(&server, &script("", ""));
    let mut last = viewer.until("the page opens", is_current);
    for fault in [
        "Promise.reject(new Error('too late'))",
        "setTimeout(() => { throw new Error('too late') }, 20)",
    ] {
        server.save(Some(script("", fault)));
        let broken = next(&viewer, "the page with the error shows", &last);
        let picture = viewer.picture(&broken);
        assert!(picture.contains("three notes"), "{fault}");
        assert!(picture.contains("The first: Error: too late"), "{fault}");
        server.save(Some(script("", "")));
        last = next(&viewer, "the repair shows", &broken);
        let picture = viewer.picture(&last);
        assert!(picture.contains("three notes"), "{fault}");
        assert!(!picture.contains("too late"), "{fault}");
    }
}

/// A part that draws `drawing` in place of the page and asks how high the first element is then.
fn part(drawing: &str) -> String {
    format!(
        "const main = document.querySelector('main');
main.innerHTML = '{drawing}';
main.title = main.firstElementChild.getBoundingClientRect().height;"
    )
}

#[test]
fn a_page_that_draws_an_error_itself_stays_open_for_the_repair() {
    let server = Server::default();
    let viewer = Viewer::open(&server, &script("", ""));
    let good = part("<p style=\"height:40px\">three notes</p>");
    server.give("/part.js", Some(good.clone()));
    let first = viewer.until("the page opens", is_current);
    server.save(Some(script("", "import('/part.js')")));
    let drawn = next(&viewer, "the page with its part shows", &first);
    assert!(viewer.picture(&drawn).contains("three notes"));

    server.wait_for_the_open_page();
    let caught = "console.error(new Error('no notes'));";
    let sorry = part("<h1 style=\"height:90px\">sorry</h1>");
    server.update("/part.js?t=1", &format!("{sorry}\n{caught}"));
    let broken = next(&viewer, "the page with its own error shows", &drawn);
    let picture = viewer.picture(&broken);
    assert!(picture.contains("sorry"));
    assert!(picture.contains("The first: Error: no notes"));

    let openings = server.openings();
    server.update("/part.js?t=2", &good);
    let repaired = next(&viewer, "the repair shows", &broken);
    let picture = viewer.picture(&repaired);
    assert!(picture.contains("three notes"));
    assert!(!picture.contains("no notes"));
    thread::sleep(Duration::from_millis(1500));
    assert_eq!(server.openings(), openings, "it is the same page");
    assert_eq!(viewer.card(), repaired);
}
