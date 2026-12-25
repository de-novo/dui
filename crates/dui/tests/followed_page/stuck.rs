//! What the card says of a page that never comes to rest after a change, and that the repair
//! brings it back.

use super::{
    developer_server::{Card, PATIENCE, Server, Viewer, is_current, next},
    ended::processes_in,
};
use std::{
    path::Path,
    process::Command,
    thread,
    time::{Duration, Instant},
};

/// Takes in each part that the server names, and one part when it opens.
const SCRIPT: &str = "new EventSource('/events').onmessage = ({ data }) =>
  data === 'saved' ? location.reload() : import(data);
document.querySelector('main').textContent = 'three notes';
await import('/part.js');";
const LOOP: &str = "for (;;);";

fn text(notes: &str) -> String {
    format!("document.querySelector('main').textContent = '{notes}';")
}

/// The processes that run a page.
fn workers_in(folder: &Path) -> Vec<String> {
    let mut processes = processes_in(folder);
    processes.retain(|process| process.contains("/worker.js"));
    processes
}

/// Has the page that stays open take in a loop. Another page gave the first picture and is closed
/// by now, and nobody sees from outside when this one listens, which is late on a busy computer:
/// the server speaks until the page computes.
fn hang(server: &Server, viewer: &Viewer) -> Card {
    server.give("/part.js?2", Some(LOOP.to_owned()));
    let started = Instant::now();
    loop {
        server.tell("/part.js?2");
        let told = Instant::now();
        while told.elapsed() < Duration::from_secs(3) {
            let card = viewer.card();
            if card.condition == "computing" {
                return card;
            }
            assert!(is_current(&card), "it says that it computes: {card:?}");
            thread::sleep(Duration::from_millis(50));
        }
        assert!(started.elapsed() < PATIENCE, "the page never computes");
    }
}

#[test]
fn a_change_with_an_endless_loop_ends_the_page_until_the_repair() {
    let server = Server::default();
    server.give("/part.js", Some(text("four notes")));
    let viewer = Viewer::open(&server, SCRIPT);
    let good = viewer.until("the page opens", is_current);
    assert!(viewer.picture(&good).contains("four notes"));

    // The page imported this address already, so a query asks for another version.
    let computing = hang(&server, &viewer);
    server.give("/part.js", Some(LOOP.to_owned()));
    assert_eq!(
        computing.picture, good.picture,
        "the last good picture stays"
    );
    let stuck = viewer.until("the loop shows", |card| card.condition != "computing");
    assert_eq!(stuck.condition, "failed", "{stuck:?}");
    assert!(stuck.reason.contains("did not come to rest"), "{stuck:?}");
    assert_eq!(stuck.picture, good.picture, "the last good picture stays");

    // The page that opens instead hangs as well, and no other one after it.
    let temporary = viewer.temporary();
    let is_computing = || !workers_in(&temporary).is_empty();
    let started = Instant::now();
    while started.elapsed() < Duration::from_secs(2) || is_computing() {
        assert!(started.elapsed() < PATIENCE, "the page is not ended");
        thread::sleep(Duration::from_millis(100));
    }
    for _ in 0..40 {
        thread::sleep(Duration::from_millis(100));
        assert!(!is_computing(), "{:?}", workers_in(&temporary));
    }
    let still = viewer.card();
    assert_eq!(still.condition, "failed", "{still:?}");
    assert_eq!(still.picture, good.picture);

    server.give("/part.js", Some(text("five notes")));
    let repaired = Instant::now();
    let good = next(&viewer, "the repair shows", &good);
    println!("the repair showed after {:?}", repaired.elapsed());
    assert!(viewer.picture(&good).contains("five notes"));
}

#[test]
fn a_repair_is_not_kept_waiting_by_the_page_that_hangs() {
    let server = Server::default();
    server.give("/part.js", Some(text("four notes")));
    let viewer = Viewer::open(&server, SCRIPT);
    let good = viewer.until("the page opens", is_current);
    hang(&server, &viewer);
    server.give("/part.js", Some(LOOP.to_owned()));
    viewer.until("the loop shows", |card| card.condition == "failed");
    // The next page has just begun to compute for as long again.
    thread::sleep(Duration::from_secs(1));
    server.give("/part.js", Some(text("five notes")));
    let repaired = Instant::now();
    let good = next(&viewer, "the repair shows", &good);
    println!("the repair showed after {:?}", repaired.elapsed());
    assert!(viewer.picture(&good).contains("five notes"));
}

#[test]
fn a_repair_ends_the_page_that_computes_since_the_save_before() {
    let server = Server::default();
    server.give("/part.js", Some(text("four notes")));
    let viewer = Viewer::open(&server, SCRIPT);
    let good = viewer.until("the page opens", is_current);
    hang(&server, &viewer);
    // A server that names files by their version gives the present one at each address.
    server.give("/part.js", Some(text("five notes")));
    server.give("/part.js?2", Some(text("five notes")));
    let repaired = Instant::now();
    // How long that takes depends on what else the computer does. A page that was ended at its limit
    // says so before anything else.
    let next = viewer.until("the repair shows", |card| {
        card.condition == "failed" || is_current(card) && card.picture != good.picture
    });
    println!("the repair showed after {:?}", repaired.elapsed());
    assert!(is_current(&next), "the limit was waited for: {next:?}");
    assert!(viewer.picture(&next).contains("five notes"));
}

#[test]
fn a_repair_ends_the_page_that_computes_while_it_opens() {
    let server = Server::default();
    // One page gives the first picture, and the one that stays open is saved into a loop.
    server.give_once("/part.js", text("four notes"), LOOP);
    let viewer = Viewer::open(&server, SCRIPT);
    let good = viewer.until("the first picture shows", is_current);
    assert!(viewer.picture(&good).contains("four notes"));
    let started = Instant::now();
    while server.questions("/part.js") < 2 {
        assert!(started.elapsed() < PATIENCE, "no page stays open");
        thread::sleep(Duration::from_millis(50));
    }
    let computing = viewer.until("the card says it computes", |card| !is_current(card));
    assert_eq!(computing.condition, "computing", "{computing:?}");
    assert_eq!(computing.picture, good.picture);

    server.give("/part.js", Some(text("five notes")));
    let next = viewer.until("the repair shows", |card| {
        card.condition == "failed" || is_current(card) && card.picture != good.picture
    });
    assert!(is_current(&next), "the limit was waited for: {next:?}");
    assert!(viewer.picture(&next).contains("five notes"));
}

#[test]
fn a_page_whose_process_ends_while_it_takes_a_change_in_is_opened_again() {
    let server = Server::default();
    server.give("/part.js", Some(text("four notes")));
    let viewer = Viewer::open(&server, SCRIPT);
    let good = viewer.until("the page opens", is_current);
    // Only this address has the loop: a page that opens afresh has none.
    hang(&server, &viewer);
    server.give("/part.js", Some(text("five notes")));
    for process in workers_in(&viewer.temporary()) {
        let number = process.split_whitespace().next().expect("a number");
        let ended = Command::new("kill").args(["-9", number]).status();
        assert!(ended.expect("kill").success(), "{process}");
    }
    let good = next(&viewer, "the page is opened again", &good);
    assert!(viewer.picture(&good).contains("five notes"));
}
