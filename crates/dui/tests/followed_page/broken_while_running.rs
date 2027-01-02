//! What the card of a followed page says when a save breaks the page while it runs, and that the
//! repair brings the page back. A small server stands for the developer's.

use super::developer_server::{Card, PATIENCE, Server, Viewer, is_current, next};
use std::{
    sync::atomic::Ordering,
    thread,
    time::{Duration, Instant},
};

/// The third line of the script is line 5, column 3 of `main.ts`.
const MAP: &str = r#"{"version":3,"sources":["main.ts"],"names":[],"mappings":";;AAIE"}"#;
/// The script of the page and one that it imports.
const PARTS: [&str; 2] = ["/main.js", "/part.js"];

/// The script of the page as the server gives it: `before` runs on its third line, before
/// anything is drawn, and `after` at its end.
fn script(before: &str, after: &str) -> String {
    let map: String = MAP.bytes().map(|byte| format!("%{byte:02x}")).collect();
    format!(
        "new EventSource('/events').onmessage = ({{ data }}) =>
  data === 'saved' ? location.reload() : import(data);
{before};
const note = document.createElement('p');
note.textContent = 'three notes';
document.querySelector('main').append(note);
{after};
//# sourceMappingURL=data:application/json,{map}"
    )
}

/// How often each of the parts was asked for.
fn asked(server: &Server) -> [usize; 2] {
    let asked = server.asked.lock().expect("asked");
    PARTS.map(|path| asked.get(path).copied().unwrap_or_default())
}

#[test]
fn an_error_before_anything_is_drawn_stands_over_the_last_picture_until_the_repair() {
    let server = Server::default();
    let viewer = Viewer::open(&server, &script("", ""));
    let good = viewer.until("the page opens", is_current);
    assert!(viewer.picture(&good).contains("three notes"));

    server.give("/part.js", Some(String::new()));
    let fault = "import '/part.js'; throw new Error('no notes')";
    server.save(Some(script(fault, "")));
    let broken = viewer.until("the error shows", |card| card.condition == "failed");
    assert!(broken.reason.contains("no notes"), "{broken:?}");
    assert!(broken.reason.contains("main.ts:5"), "{broken:?}");
    assert_eq!(broken.picture, good.picture, "the last good picture stays");
    // Nothing changes while the error lasts, and the open page hears of the repair by itself.
    // The error can be published before the first check for missed saves
    // finishes. Its replies can trigger one more comparison of the scripts.
    let started = Instant::now();
    let before = loop {
        assert!(
            started.elapsed() < PATIENCE,
            "opening checks did not settle"
        );
        let before = asked(&server);
        let busy = server.replying();
        thread::sleep(Duration::from_secs(1));
        if !busy && !server.replying() && before == asked(&server) {
            break before;
        }
    };
    let openings = server.openings();
    thread::sleep(Duration::from_millis(2500));
    assert_eq!(viewer.card(), broken);
    assert_eq!(server.openings(), openings, "the same would fail again");
    assert_eq!(asked(&server), before);

    // The next save does not compile: the old error is over.
    server.save(None);
    let refused = viewer.until("the refusal shows", |card| {
        card.condition == "failed" && card.reason != broken.reason
    });
    assert!(refused.reason.contains("/main.js"), "{refused:?}");
    assert!(!refused.reason.contains("no notes"), "{refused:?}");
    assert_eq!(refused.picture, good.picture, "the last good picture stays");

    server.save(Some(script("", "")));
    let repaired = viewer.until("the repair shows", is_current);
    assert!(viewer.picture(&repaired).contains("three notes"));
}

#[test]
fn a_page_that_broke_before_it_listens_is_repaired_by_what_its_scripts_are() {
    let server = Server::default();
    let viewer = Viewer::open(&server, &script("", ""));
    let good = viewer.until("the page opens", is_current);

    server.give("/part.js", Some(String::new()));
    server.save(Some(
        "import '/part.js';\n\nthrow new Error('no notes')".to_owned(),
    ));
    let broken = viewer.until("the error shows", |card| card.condition == "failed");
    assert!(broken.reason.contains("no notes"), "{broken:?}");
    assert_eq!(broken.picture, good.picture, "the last good picture stays");
    // The look at the other screens after the save ends first.
    thread::sleep(Duration::from_secs(1));
    // Only the script that broke is asked for often.
    let before = asked(&server);
    thread::sleep(Duration::from_millis(3000));
    let after = asked(&server);
    assert_eq!(viewer.card(), broken);
    assert!(after[0] - before[0] >= 4, "{before:?} {after:?}");
    assert!(after[1] - before[1] <= 2, "{before:?} {after:?}");

    server.save(Some(script("", "")));
    let repaired = viewer.until("the repair shows", is_current);
    assert!(viewer.picture(&repaired).contains("three notes"));
}

#[test]
fn a_server_that_speaks_of_each_refusal_is_not_asked_on_and_on() {
    let server = Server::default();
    let viewer = Viewer::open(&server, &script("", ""));
    let first = viewer.until("the page opens", is_current);
    // A page that looks the same would keep the number of its picture.
    let part = "document.querySelector('main').append('and its part')";
    server.give("/part.js", Some(part.to_owned()));
    server.save(Some(script("", "import('/part.js').catch(() => {})")));
    let good = next(&viewer, "the page with its part shows", &first);
    assert!(viewer.picture(&good).contains("and its part"));

    server.wait_for_the_open_page();
    server.is_loud.store(true, Ordering::SeqCst);
    server.give("/part.js", None);
    server.tell("/part.js");
    thread::sleep(Duration::from_secs(1));
    let before = asked(&server);
    thread::sleep(Duration::from_secs(4));
    let after = asked(&server);
    assert!(before[1] >= 2, "the word is followed: {before:?}");
    // Once a second for the look at all screens, and once for the page, which hears of it.
    assert!(after[1] - before[1] <= 12, "{before:?} {after:?}");
    assert_eq!(viewer.card(), good, "a page that is open goes on");
}

#[test]
fn a_late_error_leaves_the_page_and_is_listed_until_the_repair() {
    let server = Server::default();
    let viewer = Viewer::open(&server, &script("", ""));
    let mut last = viewer.until("the page opens", is_current);
    for fault in [
        "Promise.reject(new Error('too late'))",
        "setTimeout(() => { throw new Error('too late') }, 20)",
    ] {
        server.save(Some(script("", fault)));
        let broken = next(&viewer, "the page with the error shows", &last);
        let picture = viewer.picture(&broken);
        assert!(picture.contains("three notes"), "{fault}");
        assert!(picture.contains("The first: Error: too late"), "{fault}");
        server.save(Some(script("", "")));
        last = next(&viewer, "the repair shows", &broken);
        let picture = viewer.picture(&last);
        assert!(picture.contains("three notes"), "{fault}");
        assert!(!picture.contains("too late"), "{fault}");
    }
}

/// A part that draws `drawing` in place of the page and asks how high the first element is then.
fn part(drawing: &str) -> String {
    format!(
        "const main = document.querySelector('main');
main.innerHTML = '{drawing}';
main.title = main.firstElementChild.getBoundingClientRect().height;"
    )
}

#[test]
fn a_page_that_draws_an_error_itself_stays_open_for_the_repair() {
    let server = Server::default();
    let viewer = Viewer::open(&server, &script("", ""));
    let good = part("<p style=\"height:40px\">three notes</p>");
    server.give("/part.js", Some(good.clone()));
    let first = viewer.until("the page opens", is_current);
    server.save(Some(script("", "import('/part.js')")));
    let drawn = next(&viewer, "the page with its part shows", &first);
    assert!(viewer.picture(&drawn).contains("three notes"));

    server.wait_for_the_open_page();
    assert_eq!(
        viewer.card(),
        drawn,
        "only the opening with the measured height is current"
    );
    let caught = "console.error(new Error('no notes'));";
    let sorry = part("<h1 style=\"height:90px\">sorry</h1>");
    server.update("/part.js?t=1", &format!("{sorry}\n{caught}"));
    let broken = next(&viewer, "the page with its own error shows", &drawn);
    let picture = viewer.picture(&broken);
    assert!(picture.contains("sorry"));
    assert!(picture.contains("The first: Error: no notes"));

    let openings = server.openings();
    server.update("/part.js?t=2", &good);
    let repaired = next(&viewer, "the repair shows", &broken);
    let picture = viewer.picture(&repaired);
    assert!(picture.contains("three notes"));
    assert!(!picture.contains("no notes"));
    thread::sleep(Duration::from_millis(1500));
    assert_eq!(server.openings(), openings, "it is the same page");
    assert_eq!(viewer.card(), repaired);
}

/// A part that draws `count` notes and logs an error at every opening.
fn notes(count: u32) -> String {
    let drawing = part(&format!("<p>{count} notes</p>"));
    format!("{drawing}\nconsole.error(new Error('no answer'));")
}

/// Marks that the open page takes in beside what it draws. A page that is opened afresh has none of
/// those before it, so they tell which page is open, however long an opening takes.
struct Marks<'a> {
    server: &'a Server,
    viewer: &'a Viewer,
    sent: usize,
}

impl Marks<'_> {
    /// Sends marks until the picture shows two that are not in `before`, and gives all that it
    /// shows then. The second one is sent after the first shows: whoever takes in both stays open.
    fn of_the_open_page(&mut self, before: &[usize], stays: bool) -> Vec<usize> {
        let started = Instant::now();
        loop {
            assert!(started.elapsed() < PATIENCE, "no such page: {before:?}");
            self.sent += 1;
            let mark = self.sent;
            let path = format!("/mark.js?{mark}");
            let text = format!("document.body.append('mark {mark};')");
            self.server.give(&path, Some(text));
            self.server.tell(&path);
            let told = Instant::now();
            // Nobody hears it while a page opens. The next mark is for the page after it.
            while told.elapsed() < Duration::from_secs(1) {
                let shown = self.shown();
                let is_known = |mark: &usize| before.contains(mark);
                let is_same = shown.iter().any(is_known);
                let new = shown.iter().filter(|mark| !is_known(mark)).count();
                if new >= 2 && (stays || !is_same) {
                    return shown;
                }
                if shown.contains(&mark) {
                    break;
                }
                thread::sleep(Duration::from_millis(20));
            }
        }
    }

    fn shown(&self) -> Vec<usize> {
        let picture = self.viewer.picture(&self.viewer.card());
        let is_shown = |mark: &usize| picture.contains(&format!("mark {mark};"));
        (1..=self.sent).filter(is_shown).collect()
    }
}

/// Whether the picture lacks a size that the page asked for, and the card says how long.
fn is_not_final(card: &Card) -> bool {
    card.condition == "failed"
        && card.reason.contains("did not agree with its layout")
        && card.reason.contains("\nIt stays until the next save.\n")
}

/// Waits for a card that is `wanted` and shows `count` notes.
fn until_notes(viewer: &Viewer, count: u32, wanted: fn(&Card) -> bool) {
    let text = format!("{count} notes");
    viewer.until(&text, |card| {
        wanted(card) && viewer.picture(card).contains(&text)
    });
}

#[test]
fn a_page_that_logs_the_same_error_at_every_opening_is_opened_again_for_it_once() {
    let server = Server::default();
    let viewer = Viewer::open(&server, &script("", ""));
    viewer.until("the page opens", is_current);
    let save = |count| {
        server.give("/part.js", Some(notes(count)));
        server.update(&format!("/part.js?t={count}"), &notes(count));
        until_notes(&viewer, count, is_current);
    };
    server.give("/part.js", Some(notes(1)));
    server.save(Some(script("", "import('/part.js')")));
    // The page logs an error, so it stays open for the repair although one of its sizes had no answer.
    // The next save ends that.
    until_notes(&viewer, 1, is_not_final);
    let mut marks = Marks {
        server: &server,
        viewer: &viewer,
        sent: 0,
    };
    let first = marks.of_the_open_page(&[], true);
    save(2);
    let mut kept = marks.of_the_open_page(&first, false);
    let openings = server.openings();
    for count in 3..=4 {
        save(count);
        let shown = marks.of_the_open_page(&kept, true);
        assert!(shown.starts_with(&kept), "{kept:?} {shown:?}");
        assert_eq!(server.openings(), openings, "it is the same page");
        kept = shown;
    }
}

#[test]
fn a_refused_update_recovers_on_the_next_version_of_the_module() {
    let server = Server::default();
    let viewer = Viewer::open(&server, &script("", ""));
    viewer.until("the page opens", is_current);
    // A picture can precede the live connection. Confirm the page actually
    // applied an update before sending the single refusal.
    server.update(
        "/part.js",
        "document.querySelector('main').textContent = 'first notes';",
    );
    let good = viewer.until("the page takes updates", |card| {
        is_current(card) && viewer.picture(card).contains("first notes")
    });
    server.give("/part.js?t=1", None);
    server.tell("/part.js?t=1");
    let failed = viewer.until("the refusal shows", |card| card.condition == "failed");
    assert!(failed.reason.contains("/part.js"), "{failed:?}");
    assert_eq!(failed.picture, good.picture);
    server.update(
        "/part.js?t=2",
        "document.querySelector('main').textContent = 'latest notes';",
    );
    let repaired = next(&viewer, "the repaired version shows", &good);
    assert!(viewer.picture(&repaired).contains("latest notes"));
}
