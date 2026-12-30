//! Saves that arrive while the open page is still applying the preceding save.

use super::{
    developer_server::{Server, Viewer, is_current},
    routes::wait_until,
};
use dui_ports::FOLLOW_PATIENCE;
use std::{
    thread,
    time::{Duration, Instant},
};

/// How often somebody saves. The page takes in none of the saves before the next one is there.
const SAVE_PAUSE: Duration = Duration::from_millis(250);
/// Somebody saves at least so many times, and goes on until a picture is shown, but not for ever.
const SAVES: usize = 20;
const MOST_SAVES: usize = 240;

struct Held<'a>(&'a Server, &'static str);

impl<'a> Held<'a> {
    fn new(server: &'a Server, path: &'static str) -> Self {
        server.hold(&[path]);
        Self(server, path)
    }
}

impl Drop for Held<'_> {
    fn drop(&mut self) {
        self.0.release(self.1);
    }
}

/// A picture that was finished before a queued save is held back for that one. When nothing could be
/// shown for a while, the newest finished one is shown all the same, as an old one.
#[test]
fn queued_saves_show_a_picture_once_in_a_while_and_then_the_latest() {
    let server = Server::default();
    let viewer = Viewer::open(
        &server,
        r#"
const main = document.querySelector('main');
const start = Date.now();
const seen = [];
main.textContent = 'ready';
globalThis.applySave = n => {
  seen.push(n);
  if (n === 2) main.style.color = '#123456';
  main.textContent = 'saves ' + seen.join(',') + ' clock ' + (Date.now() - start);
};
new EventSource('/events').onmessage = ({data}) => import(data);
"#,
    );
    let initial = viewer.until("the page opens", is_current);
    let mut previous = "/save.js?1".to_owned();
    server.hold(&[&previous]);
    let started = Instant::now();
    server.update(&previous, "applySave(1);");

    // A request acknowledges delivery. Queue the next event before allowing
    // this module to finish, including a final event with no DOM change.
    let mut pictures = Vec::new();
    let mut last = initial.picture;
    let mut n = 1;
    let mut is_last = false;
    while !is_last {
        n += 1;
        is_last = n > SAVES && (!pictures.is_empty() || n > MOST_SAVES);
        let path = format!("/save.js?{n}");
        let script = if is_last {
            String::new()
        } else {
            format!("applySave({n});")
        };
        server.give(&path, Some(script));
        server.hold(&[&path]);
        server.tell(&path);
        thread::sleep(SAVE_PAUSE);
        let card = viewer.card();
        if card.picture != last {
            last = card.picture;
            assert!(!is_current(&card), "save {n} waits: {card:?}");
            pictures.push(viewer.picture(&card));
        }
        server.release(&previous);
        wait_until(&path, || server.questions(&path) > 0);
        previous = path;
    }
    server.release(&previous);
    let all: Vec<_> = (1..n).map(|save| save.to_string()).collect();
    let all = format!("saves {} clock 0", all.join(","));
    let latest = viewer.until("all saves in order", |card| {
        is_current(card) && viewer.picture(card).contains(&all)
    });
    let model = viewer.picture(&latest);
    assert!(model.contains(r#""color":"rgb(18, 52, 86)""#), "{model}");
    assert!(!pictures.is_empty(), "nothing was shown for {n} saves");
    // One was in flight when the first save came.
    let most = 1 + started.elapsed().as_secs() / FOLLOW_PATIENCE.as_secs();
    assert!(pictures.len() as u64 <= most, "{pictures:?} in {most}");
    let shown: Vec<_> = pictures.iter().map(|picture| applied(picture)).collect();
    assert!(shown.is_sorted_by(|one, next| one < next), "{shown:?}");
}

/// How many saves a picture shows. They are the first ones, in order.
fn applied(picture: &str) -> usize {
    let (_, rest) = picture.split_once("saves ").expect("saves");
    let (saves, _) = rest.split_once(" clock 0").expect("the same clock");
    let saves: Vec<usize> = saves
        .split(',')
        .map(|save| save.parse().expect("number"))
        .collect();
    assert!(saves.iter().copied().eq(1..=saves.len()), "{saves:?}");
    saves.len()
}

/// Each save comes before the page has taken in the one before, so no picture is ever the latest.
#[test]
fn saves_without_a_pause_still_show_and_the_last_one_ends_current() {
    let server = Server::default();
    let viewer = Viewer::open(
        &server,
        r#"
const main = document.querySelector('main');
main.textContent = 'save 0 end';
globalThis.applySave = n => { main.textContent = 'save ' + n + ' end'; };
new EventSource('/events').onmessage = ({data}) => import(data);
"#,
    );
    let mut card = viewer.until_it_listens(
        &server,
        [
            "document.querySelector('main').textContent = 'listens';",
            "applySave(0);",
        ],
    );
    let shown = |card: &_| -> u32 {
        let model = viewer.picture(card);
        let (_, rest) = model.split_once("save ").expect("a save");
        rest.split_once(" end")
            .expect("number")
            .0
            .parse()
            .expect("number")
    };
    let path = |save: u32| format!("/save.js?{save}");
    let give = |save: u32| {
        server.give(&path(save), Some(format!("applySave({save});")));
        server.hold(&[&path(save)]);
        server.tell(&path(save));
    };
    give(1);
    let mut save = 1;
    let mut pictures = Vec::new();
    let start = std::time::Instant::now();
    while pictures.len() < 3 {
        assert!(
            start.elapsed().as_secs() < 60,
            "only {pictures:?} of {save} saves"
        );
        give(save + 1);
        server.release(&path(save));
        save += 1;
        wait_until("the page takes in the next save", || {
            server.questions(&path(save)) > 0
        });
        let now = viewer.card();
        if now.picture != card.picture {
            assert!(!is_current(&now), "there is a newer save: {now:?}");
            pictures.push(shown(&now));
        }
        card = now;
    }
    assert!(pictures.is_sorted(), "{pictures:?}");
    server.release(&path(save));
    viewer.until("the last save", |card| {
        is_current(card) && shown(card) == save
    });
}

#[test]
fn a_worker_hears_the_save_already_queued_when_it_needs_a_fresh_page() {
    let server = Server::default();
    let viewer = Viewer::open(
        &server,
        r#"
document.querySelector('main').textContent = 'ready';
new EventSource('/events').onmessage = ({data}) => import(data);
"#,
    );
    // The opening asks for /main.js as well, which is held below.
    let initial = viewer.until_it_listens(
        &server,
        [
            "document.querySelector('main').textContent = 'listens';",
            "document.querySelector('main').textContent = 'listens still';",
        ],
    );
    let first = "/large-update.js";
    let last = "/last-update.js";
    server.hold(&[first]);
    // Reserve backing storage without touching the pages. This fills over
    // three quarters of the worker's remaining room below its 384 MiB cap.
    server.update(
        first,
        "globalThis.held = new ArrayBuffer(292 * 1024 * 1024);
         document.querySelector('main').textContent = 'first save';",
    );
    server.give(
        last,
        Some("document.querySelector('main').textContent = 'last save';".to_owned()),
    );
    // The new page starts at 'ready'. Hold it until the viewer has had a
    // chance to read the last result from the page that is about to close.
    let renewal = Held::new(&server, "/main.js");
    server.tell(last);
    server.release(first);
    let shown = viewer.until("the last save is published before renewal", |card| {
        is_current(card)
            && card.picture != initial.picture
            && viewer.picture(card).contains("last save")
    });
    assert!(!viewer.picture(&shown).contains("first save"));
    // A late initial subscription can arrive while the first save is being
    // delivered. The replacement cannot subscribe until main.js is released.
    let opened = server.openings();
    drop(renewal);
    wait_until("the worker renews under memory pressure", || {
        server.openings() > opened
    });
    assert_eq!(
        server.worker_requests(last),
        1,
        "an event cannot be replayed by reopening"
    );
}

#[test]
fn a_delivered_save_loses_a_module_then_recovers_with_new_content() {
    use super::developer_server::next;

    const PART: &str = "/interrupted.js";

    let script = |text: &str| {
        format!(
            "new EventSource('/events').onmessage = () => location.reload();
             document.querySelector('main').textContent = '{text}';"
        )
    };
    let server = Server::default();
    let viewer = Viewer::open(&server, &script("original notes"));
    let good = viewer.until("original page opens", is_current);
    assert!(viewer.picture(&good).contains("original notes"));
    server.wait_for_the_open_page();

    server.give(PART, Some(String::new()));
    let held = Held::new(&server, PART);
    let before = server.questions(PART);
    server.save(Some(format!(
        "import '{PART}';\n{}",
        script("unfinished notes")
    )));
    wait_until("saved page requests its dependency", || {
        server.questions(PART) > before
    });
    server.give(PART, None);
    drop(held);

    let failed = viewer.until("dependency fails", |card| card.condition == "failed");
    assert!(failed.reason.contains(PART), "{failed:?}");
    assert_eq!(failed.picture, good.picture);
    assert!(viewer.picture(&failed).contains("original notes"));

    server.give(PART, Some(String::new()));
    server.save(Some(format!(
        "import '{PART}';\n{}",
        script("recovered notes")
    )));
    let recovered = next(&viewer, "repair becomes current", &failed);
    let picture = viewer.picture(&recovered);
    assert!(picture.contains("recovered notes"));
    assert!(!picture.contains("unfinished notes"));
}

#[test]
fn an_unchanged_save_keeps_the_previous_control_or_stylesheet_change() {
    use super::developer_server::next;

    let server = Server::default();
    let viewer = Viewer::open(
        &server,
        r#"
const style = document.createElement('style');
style.textContent = 'main { display: block; }';
document.head.appendChild(style);
const field = document.createElement('input');
document.querySelector('main').appendChild(field);
new EventSource('/events').onmessage = ({data}) => import(data);
"#,
    );
    let mut shown = viewer.until("the field is ready", is_current);
    server.wait_for_the_open_page();
    for (save, change, tail, expected) in [
        (
            "/field.js",
            "document.querySelector('input').value = 'after typing';",
            "/unchanged-field.js",
            r#""value":"after typing""#,
        ),
        (
            "/sheet.js",
            "document.styleSheets[0].insertRule('main { color: #123456; }');",
            "/unchanged-sheet.js",
            r##""value":"#123456""##,
        ),
    ] {
        assert!(!viewer.picture(&shown).contains(expected));
        let applying = Held::new(&server, save);
        server.update(save, change);
        server.give(tail, Some(String::new()));
        server.tell(tail);
        drop(applying);
        wait_until("the page reads the unchanged tail", || {
            server.questions(tail) != 0
        });
        let newer = next(&viewer, "the changed picture", &shown);
        let picture = viewer.picture(&newer);
        assert!(picture.contains(expected), "lost {save}: {picture}");
        assert!(
            picture.contains(r#""value":"after typing""#),
            "lost the field value"
        );
        shown = newer;
    }
}
