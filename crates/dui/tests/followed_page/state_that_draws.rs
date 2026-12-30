//! Which state the card of a followed page shows while the default one draws nothing.

use super::developer_server::{Server, Viewer, is_current, next};

/// A page that draws nothing until its server says who is there, or that nobody can be asked.
/// `at_once` runs before.
fn asking(at_once: &str) -> String {
    format!(
        "new EventSource('/events').onmessage = ({{ data }}) =>
  data === 'saved' ? location.reload() : import(data);
globalThis.show = (text) => {{
  const note = document.createElement('p');
  note.textContent = text;
  document.querySelector('main').replaceChildren(note);
}};
{at_once}
fetch('/api/me').then(() => show('welcome'), () => show('nobody answers'));"
    )
}

const NAME: &str = r#""shownState":{"name":"default@error","reason":"it draws nothing while it waits for GET /api/me"}"#;

#[test]
fn the_card_of_a_page_that_waits_shows_the_first_state_that_draws() {
    let server = Server::default();
    let viewer = Viewer::open(&server, &asking(""));
    let first = viewer.until("another state shows", is_current);
    let picture = viewer.picture(&first);
    assert!(picture.contains("nobody answers"), "{picture}");
    assert!(picture.contains(NAME), "{picture}");

    // An update that the open page takes in keeps the name.
    server.wait_for_the_open_page();
    server.update("/part.js?t=1", "show('nobody answers yet');");
    let updated = next(&viewer, "the update shows", &first);
    let picture = viewer.picture(&updated);
    assert!(picture.contains("nobody answers yet"), "{picture}");
    assert!(picture.contains(NAME), "{picture}");

    // The default state draws something by now.
    server.save(Some(asking("show('one moment');")));
    let own = viewer.until("the default state shows", |card| {
        is_current(card) && viewer.picture(card).contains("one moment")
    });
    assert!(!viewer.picture(&own).contains("shownState"));

    // It does not any more, while the page is open.
    server.wait_for_the_open_page();
    server.update(
        "/part.js?t=2",
        "document.querySelector('main').textContent = '';",
    );
    let other = next(&viewer, "another state shows again", &own);
    assert!(viewer.picture(&other).contains(NAME));
}

#[test]
fn a_page_that_broke_shows_its_error_and_no_other_state() {
    let server = Server::default();
    let viewer = Viewer::open(&server, &asking("show('one moment');"));
    let good = viewer.until("the page opens", is_current);
    let broken = asking("fetch('/api/me');")
        .replace("fetch('/api/me').then", "throw new Error('no notes');\n//");
    server.save(Some(broken));
    let failed = viewer.until("the error shows", |card| card.condition == "failed");
    assert!(failed.reason.contains("no notes"), "{failed:?}");
    assert_eq!(failed.picture, good.picture);
}

/// The first thing the page shows is a fixed box of its own, before it has an answer.
fn with_corner_button(then: &str) -> String {
    asking(
        "const button = document.body.appendChild(document.createElement('button'));
button.style.cssText = 'position: fixed; right: 12px; bottom: 12px; width: 40px; height: 40px';",
    )
    .replace("() => show('nobody answers')", then)
}

#[test]
fn a_page_with_only_a_corner_button_shows_its_error_screen() {
    let server = Server::default();
    let viewer = Viewer::open(&server, &with_corner_button("() => show('nobody answers')"));
    let first = viewer.until("another state shows", is_current);
    let picture = viewer.picture(&first);
    assert!(picture.contains("nobody answers"), "{picture}");
    assert!(picture.contains(
        r#""shownState":{"name":"default@error","reason":"it draws only pieces at the edge of the window while it waits for GET /api/me"}"#
    ), "{picture}");
}

#[test]
fn a_page_with_only_a_corner_button_in_every_state_says_so() {
    let server = Server::default();
    let viewer = Viewer::open(&server, &with_corner_button("() => {}"));
    let card = viewer.until("the reason shows", |card| card.condition == "failed");
    assert!(
        card.reason.contains(
            "it draws only pieces at the edge of the window while it waits for GET /api/me"
        ),
        "{card:?}"
    );
}
