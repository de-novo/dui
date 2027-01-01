//! A server that tells every open page of a file that it refuses, whenever somebody asks for the
//! file: dui's own questions make it speak.

use super::{
    developer_server::{Card, PATIENCE, Server, is_current},
    routes::{OTHERS, PAGE, open_with, part, wait_until},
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

/// A single-file component that only the shown screen loads.
const COMPONENT: &str = "/pages/home.vue";

/// The page is slower than dui's next question, which makes the server speak again.
#[test]
fn a_page_that_is_slow_to_take_a_refused_component_in_shows_the_error() {
    let server = Server::default();
    // Each word of the server makes the page ask for more before it is at rest, as a client that
    // loads the changed styles again does.
    let slow = CLIENT.replace(
        "document.body.append(refused);",
        "document.body.append(refused);
  import(`/styles.js?${(globalThis.words = (globalThis.words ?? 0) + 1)}`).catch(() => {});",
    );
    server.give("/client.js", Some(slow));
    for word in 1..200 {
        let styles = format!("/styles.js?{word}");
        server.give(&styles, Some(String::new()));
        server.delay(&styles, Duration::from_millis(1500));
    }
    server.give(COMPONENT, Some(String::new()));
    let own = format!("if (location.pathname === '/') await import('{COMPONENT}');");
    server.give("/part.js", Some(format!("{own}\n{}", part("three notes"))));
    let viewer = open_with(&server, MAIN);
    viewer.until_all("the map fills", is_current);
    server.wait_for_the_open_page();
    let good = viewer.card();

    server.is_loud.store(true, Ordering::SeqCst);
    server.give(COMPONENT, None);
    let (saved, before) = (Instant::now(), server.questions(COMPONENT));
    server.tell(COMPONENT);
    let broken = viewer.until("the error shows", |card| card.condition == "failed");
    let time = saved.elapsed();
    println!("the error shows after {time:?}");
    assert!(broken.reason.contains(COMPONENT), "{broken:?}");
    assert_eq!(broken.picture, good.picture, "the last good picture stays");
    let asked = server.questions(COMPONENT) - before;
    assert!(asked <= 6, "the refused file was asked for {asked} times");
}

/// A server that names what it has rendered whenever that changes, as `next dev` does. Hardly any
/// message comes twice: each one is another selection in another order. dui asks for
/// the documents to know what a word changed, so each question would lead to the next one.
#[test]
fn a_server_that_speaks_of_each_document_holds_no_screen_back() {
    let server = Server::default();
    let listens = "new EventSource('/events').onmessage = () => {};\nimport('/part.js');";
    server.give("/part.js", Some(part("three notes")));
    for path in OTHERS.iter().chain(&["/"]) {
        server.delay(path, Duration::from_millis(300));
    }
    server.name_rendered_ones();
    let viewer = open_with(&server, listens);
    viewer.until_all("the map fills without a save", is_current);

    // Saves that the shown screen does not show still reach the others, also one that goes back,
    // when the server says the same of each.
    for text in ["four", "five", "four"] {
        let own =
            part("few notes").replace("few", &format!("${{name === 'Home' ? 'three' : '{text}'}}"));
        server.give("/part.js", Some(own));
        server.name_rendered(|_| {});
        let saved = Instant::now();
        let shown = |card: &&Card| {
            is_current(card) && viewer.picture(card).contains(&format!("{text} notes"))
        };
        while viewer.cards().values().filter(shown).count() < OTHERS.len() {
            assert!(saved.elapsed() < PATIENCE, "{text}: {:?}", viewer.cards());
            thread::sleep(Duration::from_millis(100));
        }
        println!("the others show {text} after {:?}", saved.elapsed());
    }
}

/// How often anybody asked `server` for anything.
pub(super) fn all_questions(server: &Server) -> usize {
    server.asked.lock().expect("asked").values().sum()
}

/// The same server while nobody has opened any page before: it says something new for each one.
#[test]
fn a_map_that_fills_asks_for_no_screen_again_because_another_one_opened() {
    let server = Server::default();
    server.give("/part.js", Some(part("three notes")));
    server.name_rendered_ones();
    server.hold(&OTHERS);
    let listens = "new EventSource('/events').onmessage = () => {};\nimport('/part.js');";
    let viewer = open_with(&server, listens);
    viewer.until("the selected screen opens", is_current);
    server.wait_for_the_open_page();
    let mut waiting = OTHERS.to_vec();
    let next = |waiting: &[&str]| waiting.iter().position(|path| server.questions(path) > 0);
    let mut asked = Vec::new();
    while !waiting.is_empty() {
        wait_until("another one loads", || next(&waiting).is_some());
        let path = waiting.remove(next(&waiting).expect("one that loads"));
        // Longer than a look at all screens needs.
        thread::sleep(Duration::from_secs(3));
        asked.push(server.questions("/"));
        server.release(path);
    }
    println!("the selected screen was asked for: {asked:?}");
    // Two load at once. Both can have begun before the open page listened, and each is checked then.
    let [_, _, before, last] = asked[..] else {
        panic!("{asked:?}");
    };
    assert_eq!(last, before, "others load still");
    viewer.until_all("the map fills", is_current);
    let looks = server.questions("/") - before;
    println!("the selected screen was asked for {looks} times");
    assert!(looks <= 4, "{looks} times");
}

/// A save in that time is one of the project's files, and the words about it are not the first.
#[test]
fn a_save_while_the_map_fills_reaches_the_screens_that_are_open_already() {
    let server = Server::default();
    server.give("/part.js", Some(part("three notes")));
    server.name_rendered_ones();
    server.hold(&OTHERS);
    let listens = "new EventSource('/events').onmessage = () => {};\nimport('/part.js');";
    let viewer = open_with(&server, listens);
    viewer.until("the selected screen opens", is_current);
    server.wait_for_the_open_page();
    let is_asked = |path: &&&str| server.questions(path) > 0;
    wait_until("one loads", || OTHERS.iter().any(|path| is_asked(&path)));
    let open = *OTHERS.iter().find(is_asked).expect("one that loads");
    server.release(open);
    let shows = |text: &str| {
        let cards = viewer.cards();
        let card = cards.get(&format!("route:{open}"));
        card.is_some_and(|card| is_current(card) && viewer.picture(card).contains(text))
    };
    wait_until("it is there", || shows("three notes"));

    // The others still load, so dui asks all the time.
    server.give(
        "/part.js",
        Some(part("few notes").replace("few", "${name === 'Home' ? 'three' : 'four'}")),
    );
    viewer.save_file(
        "src/pages.tsx",
        &format!("{}\n// four", viewer.file("src/pages.tsx")),
    );
    server.name_rendered(|rendered| rendered.push("four".to_owned()));
    let saved = Instant::now();
    wait_until("the others load on", || {
        let questions = |path: &&&str| server.questions(path) > 0;
        OTHERS.iter().filter(questions).count() >= 2
    });
    wait_until("dui sees that it is old", || !shows("three notes"));
    let time = saved.elapsed();
    println!("it is no longer current after {time:?}");
    // A save does not wait for the screens that load, as the answers to dui do.
    assert!(time < Duration::from_secs(20), "{time:?}");
    for path in OTHERS {
        server.release(path);
    }
    let shown = |card: &&Card| is_current(card) && viewer.picture(card).contains("four notes");
    wait_until("all others have the save", || {
        viewer.cards().values().filter(shown).count() == OTHERS.len()
    });
}

/// Nobody sees a save of a file that git ignores, such as a generated one. Its message looks like one
/// more answer to dui.
#[test]
fn a_generated_file_that_changes_while_the_map_fills_shows_by_itself() {
    let server = Server::default();
    server.give("/part.js", Some(part("three notes")));
    server.name_rendered_ones();
    server.hold(&OTHERS);
    let listens = "new EventSource('/events').onmessage = () => {};\nimport('/part.js');";
    let viewer = open_with(&server, listens);
    viewer.until("the selected screen opens", is_current);
    server.wait_for_the_open_page();
    let is_asked = |path: &&&str| server.questions(path) > 0;
    wait_until("one loads", || OTHERS.iter().any(|path| is_asked(&path)));
    let open = *OTHERS.iter().find(is_asked).expect("one that loads");
    server.release(open);
    let shows = |text: &str| {
        let cards = viewer.cards();
        let card = cards.get(&format!("route:{open}"));
        card.is_some_and(|card| is_current(card) && viewer.picture(card).contains(text))
    };
    wait_until("it is there", || shows("three notes"));

    let own = part("few notes").replace("few", "${name === 'Home' ? 'three' : 'four'}");
    server.give("/part.js", Some(own));
    server.name_rendered(|rendered| rendered.push("four".to_owned()));
    let changed = Instant::now();
    // The others are held, so the map does not become full in that time.
    wait_until("dui sees that it is old", || !shows("three notes"));
    let time = changed.elapsed();
    println!("it is no longer current after {time:?}");
    assert!(time < Duration::from_secs(45), "{time:?}");
    for path in OTHERS {
        server.release(path);
    }
    let shown = |card: &&Card| is_current(card) && viewer.picture(card).contains("four notes");
    wait_until("all others have the change", || {
        viewer.cards().values().filter(shown).count() == OTHERS.len()
    });
}

/// A card of a refused page names no file that could be compared. It gets another turn when
/// something was saved, and not because dui looked at all screens.
#[test]
fn dui_asks_for_nothing_at_rest_also_with_a_page_that_the_server_refuses() {
    const REFUSED: &str = "/d";
    let server = Server::default();
    server.give("/part.js", Some(part("three notes")));
    server.hold(&[REFUSED]);
    server.name_rendered_ones();
    let listens = "new EventSource('/events').onmessage = () => {};\nimport('/part.js');";
    let viewer = open_with(&server, listens);
    server.give(REFUSED, None);
    server.release(REFUSED);
    let cards = viewer.until_all("all end", |card| card.condition != "loading");
    assert_eq!(cards[&format!("route:{REFUSED}")].condition, "failed");

    // The last look comes a while after the last word.
    let rests = || {
        let before = all_questions(&server);
        thread::sleep(Duration::from_secs(8));
        all_questions(&server) == before
    };
    wait_until("dui asks for nothing any more", rests);
    assert!(rests(), "it stays like that");

    // The repair is announced as any save is. The shown page does nothing with its messages.
    server.give(REFUSED, Some(PAGE.to_owned()));
    let own = part("few notes").replace("few", "${name === 'Home' ? 'three' : 'four'}");
    server.give("/part.js", Some(own));
    server.tell("saved");
    let shown = |card: &&Card| is_current(card) && viewer.picture(card).contains("four notes");
    wait_until("the others show the save", || {
        viewer.cards().values().filter(shown).count() == OTHERS.len()
    });
}

/// A page whose own server is not running tries again for ever, each time after a longer while. In
/// a page whose clock does not wait, that while is over at once.
#[test]
fn a_connection_that_never_opens_holds_no_screen_back() {
    const CONNECTS: &str = "const connect = (path, wait) => {
  const socket = new WebSocket(`ws://${location.host}${path}`);
  socket.onclose = () => setTimeout(() => connect(path, Math.min(2 * wait, 30000)), wait);
};
connect('/feed', 1000);
const first = new WebSocket(`ws://${location.host}/first`);
first.onclose = () => connect('/second', 1000);";
    let server = Server::default();
    server.give(
        "/part.js",
        Some(format!("{}\n{CONNECTS}", part("three notes"))),
    );
    let viewer = open_with(
        &server,
        "new EventSource('/events').onmessage = () => {};\nimport('/part.js');",
    );
    viewer.until_all("the map fills", is_current);
    server.wait_for_the_open_page();
    assert!(server.questions("/feed") > 0);
    assert!(
        server.questions("/second") > 0,
        "another address does not wait"
    );

    // The open page asks after 1, 2 and 4 seconds, and then every 4 seconds.
    let (before, time) = (server.questions("/feed"), Duration::from_secs(5));
    thread::sleep(time);
    let asked = server.questions("/feed") - before;
    println!("it tried again {asked} times in {time:?}");
    assert!(asked <= 10, "{asked} times in {time:?}");
    // It does not give up either: the backend can start later.
    let since = Instant::now();
    while server.questions("/feed") == before {
        assert!(
            since.elapsed() < Duration::from_secs(20),
            "it never asks again"
        );
        thread::sleep(Duration::from_millis(50));
    }
    viewer.until_all("all are at rest", is_current);
}

/// The page keeps trying, and no server says anything of that. A failed card beside it stays as it is.
#[test]
fn a_connection_that_never_opens_makes_dui_ask_for_nothing() {
    const REFUSED: &str = "/d";
    const CONNECTS: &str = "const connect = () => {
  new WebSocket(`ws://${location.host}/feed`).onclose = () => setTimeout(connect, 1000);
};
connect();";
    let server = Server::default();
    let page = format!("{}\n{CONNECTS}", part("three notes"));
    server.give("/part.js", Some(page));
    server.hold(&[REFUSED]);
    let listens = "new EventSource('/events').onmessage = () => {};\nimport('/part.js');";
    let viewer = open_with(&server, listens);
    server.give(REFUSED, None);
    server.release(REFUSED);
    viewer.until_all("all end", |card| card.condition != "loading");
    let others = || all_questions(&server) - server.questions("/feed");
    // It tries once a second. A look can still be due 5 seconds after the last word of the server,
    // so a shorter pause says nothing.
    let rests = || {
        let (before, tries) = (others(), server.questions("/feed"));
        wait_until("it tries again", || server.questions("/feed") >= tries + 8);
        others() == before
    };
    assert!((0..4).any(|_| rests()), "dui asks for more after each try");
    assert!(rests(), "it stays like that");
}
