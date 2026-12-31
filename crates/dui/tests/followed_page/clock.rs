//! Pages that show the time.

use super::developer_server::{Server, Viewer, is_current};
use std::{thread, time::Duration};

/// How long the page is left alone. No timer of dui that opens pages again is that short.
const REST: Duration = Duration::from_secs(20);

/// The server writes the time into its page, and the client writes it again, as React does. A
/// client that comes to another text says so and draws nothing.
#[test]
fn a_client_writes_the_time_that_its_server_wrote() {
    let page = "<!doctype html><html><head><title>Notes</title></head>
<body><main>{{date}}</main><script type=\"module\" src=\"/main.js\"></script></body></html>";
    let script = "const main = document.querySelector('main');
const now = new Date().toUTCString();
if (main.textContent !== now) throw new Error(`Hydration failed: ${main.textContent}, ${now}`);
main.textContent = `drawn at ${now}`;
new EventSource('/events');";
    let server = Server::default();
    let date = |date: &str| *server.date.lock().expect("date") = Some(date.to_owned());
    server.give("/", Some(page.to_owned()));
    server.give("/main.js", Some(script.to_owned()));
    date("Thu, 31 Dec 2026 04:05:06 GMT");
    let files = [("index.html", page), ("main.js", script), ("main.ts", "")];
    let viewer = Viewer::over(&server, &files);
    let first = viewer.until("the first picture", is_current);
    let picture = viewer.picture(&first);
    assert!(
        picture.contains("drawn at Thu, 31 Dec 2026 04:05:06 GMT"),
        "{picture}"
    );
}

#[test]
fn a_page_with_a_running_clock_is_left_alone_at_rest() {
    let server = Server::default();
    let script = "const note = document.createElement('p');
document.querySelector('main').append(note);
const started = Date.now() - 180_000;
const show = () => {
  const now = new Date();
  note.textContent = `${now.toISOString()}, ${Math.floor((now - started) / 60_000)} minutes ago`;
};
show();
setInterval(show, 1000);
new EventSource('/events');";
    let viewer = Viewer::open(&server, script);
    let first = viewer.until("the first picture", is_current);
    server.wait_for_the_open_page();
    let card = viewer.card();
    let asked = || server.asked.lock().expect("asked").clone();
    let before = asked();
    let picture = viewer.picture(&card);
    assert!(picture.contains("3 minutes ago"), "{picture}");
    thread::sleep(REST);
    assert_eq!(asked(), before, "the server is asked again");
    assert_eq!(viewer.card(), card, "after {first:?}");
}
