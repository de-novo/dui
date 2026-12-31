//! When dui asks again for the page of the open screen that the server refuses. A small server stands
//! for the developer's.

use super::{
    developer_server::{PAGE, Server, Viewer, is_current},
    routes::wait_until,
};
use std::{
    thread,
    time::{Duration, Instant},
};

const SCRIPT: &str =
    "new EventSource('/events').onmessage = ({ data }) => data === 'saved' && location.reload();
document.querySelector('main').textContent = 'three notes'";

/// Longer than the pause between two questions while dui still expects another answer.
const REST: Duration = Duration::from_secs(10);

/// How many questions for the page come in `time`, while the viewer is open.
fn questions_in(server: &Server, viewer: &Viewer, time: Duration) -> usize {
    let (start, before) = (Instant::now(), server.questions("/"));
    while start.elapsed() < time {
        viewer.card();
        thread::sleep(Duration::from_millis(250));
    }
    server.questions("/") - before
}

/// The viewer over a page that the server refuses since the last save.
fn open_refused(server: &Server) -> Viewer {
    let viewer = Viewer::open(server, SCRIPT);
    viewer.until("the page opens", is_current);
    server.wait_for_the_open_page();
    server.give("/", None);
    viewer.save_file("main.ts", "// broken");
    server.tell("saved");
    let card = viewer.until("the refusal shows", |card| card.condition == "failed");
    assert!(card.reason.contains("answered 500"), "{card:?}");
    assert_eq!(viewer.live()["screens"][0]["refused"], true);
    viewer
}

#[test]
fn a_refused_page_rests_until_a_save_or_another_try() {
    let server = Server::default();
    let viewer = open_refused(&server);
    let asked = questions_in(&server, &viewer, Duration::from_secs(12));
    // The look at all screens for the save asks for the same document.
    println!("asked {asked} times after the save");
    assert!(asked > 0, "the server can still build");
    assert_eq!(questions_in(&server, &viewer, REST), 0);

    // The server still builds when it is asked first.
    let before = server.questions("/");
    viewer.save_file("main.ts", "// repaired");
    wait_until("the save is a reason", || server.questions("/") > before);
    assert_eq!(viewer.card().condition, "failed");
    server.give("/", Some(PAGE.to_owned()));
    let repaired = Instant::now();
    viewer.until("the repair shows", is_current);
    println!("the repair showed after {:?}", repaired.elapsed());

    // Something that is no file of the project can be wrong as well.
    server.wait_for_the_open_page();
    server.give("/", None);
    server.tell("saved");
    viewer.until("the refusal shows", |card| card.condition == "failed");
    questions_in(&server, &viewer, Duration::from_secs(12));
    server.give("/", Some(PAGE.to_owned()));
    assert_eq!(questions_in(&server, &viewer, REST), 0);
    let again = viewer.try_again();
    assert_eq!(again["screens"][0]["condition"], "loading", "{again}");
    viewer.until("the page is there again", is_current);
}

#[test]
fn a_refused_page_is_asked_for_when_the_server_starts_again() {
    let server = Server::default();
    let viewer = open_refused(&server);
    questions_in(&server, &viewer, Duration::from_secs(12));
    let address = server.address();
    server.stop();
    // The port is looked at every few seconds.
    assert_eq!(questions_in(&server, &viewer, REST), 0);
    assert_eq!(viewer.card().condition, "failed");
    server.give("/", Some(PAGE.to_owned()));
    server.start_at(&address);
    viewer.until("the page is there again", is_current);
}

#[test]
fn a_refused_page_outside_a_repository_is_asked_for_a_few_times_only() {
    let server = Server::default();
    server.give("/", None);
    let viewer = Viewer::open_without_repository(&server, SCRIPT);
    let card = viewer.until("the card says that nobody sees saves", |card| {
        card.reason.contains("no saved files")
    });
    assert!(card.reason.contains("answered 500"), "{card:?}");
    assert!(card.reason.contains("Try again"), "{card:?}");
    let asked = server.questions("/");
    assert!((6..=8).contains(&asked), "{asked}");
    assert_eq!(questions_in(&server, &viewer, REST), 0);
    server.give("/", Some(PAGE.to_owned()));
    viewer.try_again();
    viewer.until("the page is there", is_current);
}
