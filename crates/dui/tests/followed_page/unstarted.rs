//! What the card says of a page that its scripts never took over.

use super::developer_server::{Server, Viewer};

const PAGE: &str = "<!doctype html><html><head><title>Orders</title></head>
<body><main><h1>Orders</h1><button>Add</button></main>
<script type=\"module\" src=\"/main.js\"></script></body></html>";

fn card(script: &str) -> (String, String, bool) {
    let server = Server::default();
    server.give("/", Some(PAGE.to_owned()));
    server.give("/main.js", Some(script.to_owned()));
    server
        .greeting
        .lock()
        .expect("greeting")
        .push("connected".to_owned());
    let files = [("index.html", PAGE), ("main.js", script)];
    let viewer = Viewer::over(&server, &files);
    let card = viewer.until("the page shows", |card| {
        card.picture.is_some() && card.condition != "loading"
    });
    (card.condition, card.reason, card.picture.is_some())
}

#[test]
fn a_page_that_waits_for_its_server_says_so_beside_its_picture() {
    let waits = "const connect = () => {
  const stream = new EventSource('/events');
  stream.onmessage = () => { stream.close(); connect(); };
};
connect();";
    let (condition, reason, has_picture) = card(waits);
    assert_eq!(condition, "unstarted", "{reason}");
    assert!(
        reason.contains("No script took over") && reason.contains("/events"),
        "{reason}"
    );
    assert!(has_picture);
}

/// A static page is whole when a script beside it fails, and looks like one that did not start.
/// The words of its card are true for both.
#[test]
fn a_page_with_a_failed_script_names_it_and_does_not_say_that_it_did_not_start() {
    // The error of a module that ends with it leaves the card without a picture.
    let logs = "console.error(new Error('no statistics'));";
    let (condition, reason, has_picture) = card(logs);
    assert_eq!(condition, "unstarted", "{reason}");
    let words = "No script took over the server's HTML.\nThe script /main.js reported an error.";
    assert_eq!(reason, words);
    assert!(has_picture);
}

#[test]
fn a_static_site_stays_current_also_beside_a_server_for_updates() {
    for script in ["", "new EventSource('/events').onmessage = () => {};"] {
        let (condition, reason, _) = card(script);
        assert_eq!(condition, "current", "{script}: {reason}");
    }
}
