//! A server that tells every open page of a file that it refuses, whenever somebody asks for the
//! file: dui's own questions make it speak.

use super::{
    developer_server::{Server, is_current},
    routes::{OTHERS, open_with, part, wait_until},
};
use std::{
    sync::atomic::Ordering,
    thread,
    time::{Duration, Instant},
};

/// A file that only the shown screen loads.
const OWN: &str = "/only-home.js";
/// The first script loads the server's own client, which shows over the page what is refused.
const MAIN: &str = "import '/client.js';\nimport('/part.js');";
const CLIENT: &str = "new EventSource('/events').onmessage = ({ data }) => {
  if (data === 'saved') return;
  document.querySelector('#refused')?.remove();
  const refused = document.createElement('div');
  refused.id = 'refused';
  refused.style = 'position:fixed;inset:0';
  refused.textContent = data;
  document.body.append(refused);
};";

/// The file that only the screen at `path` waits for before it draws.
fn slow(path: &str) -> String {
    format!("/slow{path}.js")
}

#[test]
fn screens_that_finish_one_after_the_other_while_a_file_is_broken_are_no_news() {
    let server = Server::default();
    server.give("/client.js", Some(CLIENT.to_owned()));
    server.give(OWN, Some(String::new()));
    let own = format!("if (location.pathname === '/') await import('{OWN}');");
    server.give("/part.js", Some(format!("{own}\n{}", part("three notes"))));
    let viewer = open_with(&server, MAIN);
    viewer.until_all("the map fills", is_current);
    server.wait_for_the_open_page();

    // The file breaks that only the shown screen uses.
    server.is_loud.store(true, Ordering::SeqCst);
    server.give(OWN, None);
    server.tell(OWN);
    let broken = viewer.until("the error shows", |card| card.condition == "failed");
    assert!(broken.reason.contains(OWN), "{broken:?}");
    // All others change after it, and finish one after the other.
    let files = OTHERS.map(slow);
    for file in &files {
        server.give(file, Some(String::new()));
    }
    server.hold(&files.each_ref().map(String::as_str));
    let wait = "if (location.pathname !== '/') await import(`/slow${location.pathname}.js`);";
    let four = format!("{own}\n{wait}\n{}", part("four notes"));
    server.give("/part.js", Some(four));
    server.tell("saved");
    let mut waiting = files.to_vec();
    let next = |waiting: &[String]| waiting.iter().position(|file| server.questions(file) > 0);
    wait_until("the others load again", || next(&waiting).is_some());

    let (started, before) = (Instant::now(), server.questions(OWN));
    while !waiting.is_empty() {
        wait_until("another one loads", || next(&waiting).is_some());
        let file = waiting.remove(next(&waiting).expect("one that loads"));
        thread::sleep(Duration::from_millis(1500));
        server.release(&file);
    }
    viewer.until_all("all others are there", |card| {
        is_current(card) || card.condition == "failed"
    });
    let (time, asked) = (started.elapsed(), server.questions(OWN) - before);
    println!("the broken file was asked for {asked} times in {time:?}");
    assert_eq!(viewer.card(), broken, "it is still broken");
    // A look at all screens after each echo that is old enough, and one after the last screen. The
    // file is asked for as a script and as a text.
    let looks = time.as_secs_f64() / 5.0 + 2.0;
    assert!(asked as f64 <= 2.0 * looks, "{asked} times in {time:?}");
}
