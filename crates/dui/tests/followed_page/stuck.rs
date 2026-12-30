//! What the card says of a page that never comes to rest after a change, and that the repair
//! brings it back.

use super::{
    developer_server::{PATIENCE, Server, Viewer, is_current, next},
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

#[test]
fn a_change_with_an_endless_loop_ends_the_page_until_the_repair() {
    let server = Server::default();
    server.give("/part.js", Some(text("four notes")));
    let viewer = Viewer::open(&server, SCRIPT);
    let good = viewer.until("the page opens", is_current);
    assert!(viewer.picture(&good).contains("four notes"));
    // Before that, the loop is a save that the page did not hear of, and it opens again.
    let good = viewer.until_it_listens(&server, [&text("no notes"), &text("many notes")]);

    // The page imported this address already, so a query asks for another version.
    server.give("/part.js?2", Some(LOOP.to_owned()));
    server.give("/part.js", Some(LOOP.to_owned()));
    server.tell("/part.js?2");
    let computing = viewer.until("the card says it computes", |card| !is_current(card));
    assert_eq!(computing.condition, "computing", "{computing:?}");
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

    // A slow computer can be the reason as well, so somebody can have the page opened again.
    assert_eq!(viewer.live()["screens"][0]["timeLimitMs"], 10000);
    let again = viewer.try_again();
    assert_eq!(again["screens"][0]["condition"], "loading", "{again}");
    let started = Instant::now();
    while !is_computing() {
        assert!(started.elapsed() < PATIENCE, "the page is not opened again");
        thread::sleep(Duration::from_millis(20));
    }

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
    server.wait_for_the_open_page();
    server.give("/part.js", Some(LOOP.to_owned()));
    server.give("/part.js?2", Some(LOOP.to_owned()));
    server.tell("/part.js?2");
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
    server.wait_for_the_open_page();
    server.give("/part.js", Some(LOOP.to_owned()));
    server.give("/part.js?2", Some(LOOP.to_owned()));
    server.tell("/part.js?2");
    thread::sleep(Duration::from_secs(1));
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
fn a_page_whose_process_ends_while_it_takes_a_change_in_is_opened_again() {
    let server = Server::default();
    server.give("/part.js", Some(text("four notes")));
    let viewer = Viewer::open(&server, SCRIPT);
    let good = viewer.until("the page opens", is_current);
    server.wait_for_the_open_page();
    // Wait for the worker to request the loop. A single message can arrive
    // before the new stream listens. A page that opens afresh has no loop.
    server.update("/part.js?2", LOOP);
    viewer.until("the card says it computes", |card| {
        card.condition == "computing"
    });
    server.give("/part.js", Some(text("five notes")));
    let workers = workers_in(&viewer.temporary());
    assert!(
        !workers.is_empty(),
        "the computing worker must still be alive"
    );
    for process in workers {
        let number = process.split_whitespace().next().expect("a number");
        let ended = Command::new("kill").args(["-9", number]).status();
        assert!(ended.expect("kill").success(), "{process}");
    }
    let good = next(&viewer, "the page is opened again", &good);
    assert!(viewer.picture(&good).contains("five notes"));
}

#[test]
fn a_repair_overtakes_a_loop_while_the_page_opens() {
    let server = Server::default();
    server.give("/part.js", Some(text("four notes")));
    let viewer = Viewer::open(&server, SCRIPT);
    let good = viewer.until("the page opens", is_current);
    server.wait_for_the_open_page();

    // A full reload forces the loop into the opening, before the first result.
    // The marker is requested only by the new module, after it has loaded.
    server.give("/entered.js", Some("export {};".to_owned()));
    server.give(
        "/part.js",
        Some(format!("await import('/entered.js'); {LOOP}")),
    );
    server.tell("saved");
    viewer.until("the new page enters the module", |_| {
        server.questions("/entered.js") > 0
    });
    server.give("/part.js", Some(text("five notes")));
    let repaired = Instant::now();
    let card = viewer.until("the repair shows", |card| {
        card.condition == "failed" || is_current(card) && card.picture != good.picture
    });
    println!("the opening repair showed after {:?}", repaired.elapsed());
    assert!(is_current(&card), "the limit was waited for: {card:?}");
    assert!(viewer.picture(&card).contains("five notes"));
}
