//! A page that cannot take a change in alone tells its server so, and gets a wider one.

use super::{
    developer_server::{Card, Server, Viewer, is_current},
    routes::wait_until,
};

const MAIN: &str = "
  globalThis.show = (text) => {
    document.querySelector('main').innerHTML = '<p>' + text + '</p>';
  };
  show('first');
  globalThis.live = new WebSocket('ws://' + location.host + '/live');
  live.onmessage = ({ data }) => show(data);
  new EventSource('/events').onmessage = ({ data }) => import(data);";

fn asking() -> (Server, Viewer) {
    let server = Server::default();
    let answers = [("alone".to_owned(), "whole".to_owned())];
    server.replies.lock().expect("replies").extend(answers);
    let viewer = Viewer::open(&server, MAIN);
    viewer.until("opens", is_current);
    server.wait_for_the_open_page();
    (server, viewer)
}

fn shows(viewer: &Viewer, text: &str) -> impl Fn(&Card) -> bool {
    move |card| is_current(card) && viewer.picture(card).contains(text)
}

#[test]
fn a_server_that_answers_late_keeps_no_picture_back_for_ever() {
    let (server, viewer) = asking();
    server.hold(&["alone"]);
    server.update("/change.js", "show('half'); live.send('alone');");
    let half = viewer.until("the change without its answer", shows(&viewer, "half"));
    server.release("alone");
    let whole = viewer.until("the late answer", shows(&viewer, "whole"));
    assert!(whole.picture > half.picture);
}

#[test]
fn a_message_after_the_picture_draws_nothing_when_it_changes_nothing() {
    let (server, viewer) = asking();
    server.update("/change.js", "show('new');");
    let new = viewer.until("the change", shows(&viewer, "new"));
    // The page draws the same again, and tells the server when it did.
    server.update("/same.js", "show('new'); live.send('drawn');");
    wait_until("the page drew the same", || server.questions("drawn") > 0);
    server.update("/next.js", "show('next');");
    let next = shows(&viewer, "next");
    // No other picture comes up between the two.
    viewer.until("the next change", |card| {
        assert!(card.picture == new.picture || next(card), "{card:?}");
        next(card)
    });
}
