//! A page that its framework takes over only after the server has sent the last of its data over the
//! connection for updates, as a development server does.

use super::developer_server::{Server, Viewer, is_current};
use serde_json::json;

/// Has the markup of the server until then, asks for the size of what it draws, and asks its backend.
const SCRIPT: &str = "const main = document.querySelector('main');
const button = document.querySelector('button');
new EventSource('/events').onmessage = ({ data }) => {
  if (data !== 'last') return;
  const chart = document.createElement('p');
  chart.textContent = 'drawn in an effect';
  main.append(chart);
  main.title = `wide ${main.getBoundingClientRect().height > 0}`;
  button.onclick = () => { button.textContent = 'clicked'; };
  fetch('/api/notes');
};";

fn page(title: &str) -> String {
    format!(
        "<!doctype html><html><head><title>{title}</title></head><body>
<a href=\"/about.html\"></a><main><h1>{title}</h1><button id=\"more\">more</button></main>
<script type=\"module\" src=\"/main.js\"></script></body></html>"
    )
}

fn viewer(server: &Server, inputs: &serde_json::Value) -> Viewer {
    let (home, about) = (page("Home"), page("About"));
    server.give("/", Some(home.clone()));
    server.give("/about.html", Some(about.clone()));
    server.give("/main.js", Some(SCRIPT.to_owned()));
    *server.greeting.lock().expect("greeting") = vec!["first".to_owned(), "last".to_owned()];
    let profile = json!({ "sourceInputs": inputs }).to_string();
    let mut files = vec![
        ("index.html", home.as_str()),
        ("about.html", about.as_str()),
        ("main.js", SCRIPT),
    ];
    if !inputs.is_null() {
        files.push(("dui.json", &profile));
    }
    Viewer::over(server, &files)
}

#[test]
fn a_page_that_its_server_starts_is_never_shown_before_that() {
    let server = Server::default();
    let viewer = viewer(&server, &serde_json::Value::Null);
    let is_whole = |card: &super::developer_server::Card| {
        assert_ne!(card.condition, "failed", "{card:?}");
        if card.picture.is_some() {
            let picture = viewer.picture(card);
            assert!(picture.contains("drawn in an effect"), "{card:?}");
        }
        is_current(card)
    };
    viewer.until_all("both pages show", is_whole);
    // The page that stays open agrees with its picture, so none is opened again.
    server.wait_for_the_open_page();
    let openings = server.openings();
    std::thread::sleep(std::time::Duration::from_secs(3));
    assert_eq!(server.openings(), openings, "the page is opened again");
    assert!(is_whole(&viewer.card()));
    assert_eq!(server.questions("/api/notes"), 0);
}

#[test]
fn a_click_reaches_the_page_that_its_server_started() {
    let server = Server::default();
    let click = json!({"id": "more", "steps": [{"kind": "click", "targetId": "more"}]});
    let inputs = json!({"defaultState": "default", "states": {"default": {"execution": {
        "replay": click
    }}}});
    let viewer = viewer(&server, &inputs);
    let card = viewer.until("the click", is_current);
    let picture = viewer.picture(&card);
    assert!(picture.contains("clicked"), "{picture}");
    assert_eq!(server.questions("/api/notes"), 0);
}

/// The first words come later than the 50 ms that a page waits for them.
#[test]
fn a_screen_that_is_not_open_gets_the_late_first_words_of_its_server() {
    let server = Server::default();
    *server.greeting_pause.lock().expect("pause") = std::time::Duration::from_millis(100);
    let viewer = viewer(&server, &serde_json::Value::Null);
    let started = std::time::Instant::now();
    let mut seen = Vec::new();
    while started.elapsed().as_secs() < 40 {
        for (name, card) in viewer.cards() {
            let is_whole =
                card.picture.is_some() && viewer.picture(&card).contains("drawn in an effect");
            let now = (name.clone(), card.condition.clone(), card.picture, is_whole);
            let last = seen
                .iter()
                .rev()
                .find(|(_, it): &&(u128, (String, _, _, _))| it.0 == name);
            if last.is_none_or(|(_, it)| *it != now) {
                seen.push((started.elapsed().as_millis(), now));
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    for (at, it) in &seen {
        println!("SEEN {at} ms {it:?}");
    }
    for (name, card) in viewer.cards() {
        let is_whole = viewer.picture(&card).contains("drawn in an effect");
        assert!(is_whole, "{name} {card:?}");
    }
}
