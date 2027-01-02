//! A save that comes after the page loaded the file and before the page listens.

use super::super::{
    super::{Common, Frame, Inner, LiveState, page::PageStep, screens::ScreenSource},
    Follower, Outcome, Refused,
};
use crate::{
    served_changes::SharedTexts,
    served_inputs::{ServedInput, ServedInputs, digest},
    viewer::hot_reload::{ArchivedMap, HotSession},
};
use dui_core::source_model::{SCHEMA_VERSION, SourceModel};
use dui_ports::{FollowQueue, Words};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    io::{Read as _, Write as _},
    net::TcpListener,
    sync::{
        Arc, Condvar, Mutex,
        atomic::{AtomicBool, AtomicU64, AtomicUsize},
    },
    thread,
    time::Instant,
};
use url::Url;

const SCREEN: &str = "route:/";
const PART: &str = "part.js";

/// The developer's server. It has no file without a text.
#[derive(Clone)]
struct Server {
    origin: Url,
    files: Arc<Mutex<BTreeMap<String, String>>>,
}

impl Server {
    fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("server");
        let origin = format!("http://{}/", listener.local_addr().expect("address"));
        let server = Self {
            origin: Url::parse(&origin).expect("origin"),
            files: Arc::default(),
        };
        let files = Arc::clone(&server.files);
        thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.expect("connection");
                let mut head = [0; 2048];
                let length = stream.read(&mut head).expect("request");
                let head = String::from_utf8_lossy(&head[..length]).into_owned();
                let path = head
                    .split(' ')
                    .nth(1)
                    .expect("path")
                    .trim_start_matches('/');
                let text = files.lock().expect("files").get(path).cloned();
                let status = if text.is_some() { "200 OK" } else { "404 Gone" };
                let text = text.unwrap_or_default();
                let length = text.len();
                let answer = format!(
                    "HTTP/1.1 {status}\r\ncontent-length: {length}\r\nconnection: close\r\n\r\n{text}"
                );
                stream.write_all(answer.as_bytes()).expect("answer");
            }
        });
        server
    }

    fn save(&self, path: &str, text: &str) {
        let mut files = self.files.lock().expect("files");
        files.insert(path.to_owned(), text.to_owned());
    }

    fn delete(&self, path: &str) {
        self.files.lock().expect("files").remove(path);
    }

    fn loaded(&self, loaded: &[(&str, &str)]) -> ServedInputs {
        let loaded = loaded.iter().map(|(path, text)| {
            let input = ServedInput {
                url: self.origin.join(path).expect("address").to_string(),
                destination: "script".to_owned(),
            };
            (input, Some(digest(text.as_bytes())))
        });
        loaded.collect()
    }

    /// The page came to a picture and has `loaded` these texts by now.
    fn settled(&self, queue: &FollowQueue, loaded: &[(&str, &str)]) -> PageStep {
        let outcome = Outcome {
            picture: Ok((Arc::from(&b"{}"[..]), json!({}))),
            inputs: self.loaded(loaded),
            refused: Vec::new(),
            failed: Vec::new(),
            document: None,
            began: Instant::now(),
            kept: None,
        };
        PageStep::Settled(outcome, Vec::new(), Some(queue.batch()))
    }

    /// The viewer over this server, with one screen.
    fn viewed(&self) -> Inner {
        let model: SourceModel = serde_json::from_value(json!({
            "schemaVersion": SCHEMA_VERSION,
            "extractor": { "name": "test", "version": "0" },
            "files": [],
            "screens": [],
            "components": [],
        }))
        .expect("a model");
        let folder = tempfile::tempdir().expect("project");
        let session = HotSession::start(
            folder.path().to_owned(),
            Vec::new(),
            model,
            ArchivedMap {
                nodes: Vec::new(),
                edges: Vec::new(),
                discovery: Value::Null,
            },
            None,
            false,
        );
        let mut state = LiveState::new(vec![SCREEN.to_owned()], 1);
        state.shown = SCREEN.to_owned();
        Inner {
            common: Arc::new(Common {
                origin: self.origin.clone(),
                revision: AtomicU64::new(0),
                sizes: AtomicUsize::new(0),
                stylesheets: Arc::default(),
                asking: Default::default(),
                news: Default::default(),
                unsure: Default::default(),
                repeated: Default::default(),
            }),
            frame: Frame {
                run: String::new(),
                width: 400.0,
                height: 300.0,
            },
            source: ScreenSource {
                session,
                archive_root: folder.path().to_owned(),
                asset_root: folder.path().to_owned(),
            },
            state: Mutex::new(state),
            changed: Condvar::new(),
            texts: SharedTexts::default(),
            quiet: Default::default(),
        }
    }
}

#[test]
fn a_late_close_of_a_repair_cannot_end_the_new_selection() {
    use super::super::super::Openness;
    for (replaced, stopped) in [(true, false), (false, true), (false, false)] {
        let inner = Server::start().viewed();
        let generation = AtomicBool::new(replaced);
        let attempt = AtomicBool::new(stopped);
        let at_rest = AtomicBool::new(false);
        let refused = Refused::default();
        let mut page = Follower::new(&inner, SCREEN, &generation, &attempt, &at_rest, &refused);
        let start = Instant::now();
        {
            let mut state = inner.lock().expect("viewer");
            state.turns.see_saves();
            state.turns.select(start, true);
            state.page = Openness::Opening;
            state.server_heard(Words::New, false);
        }
        let current = !replaced && !stopped;
        assert_eq!(takes(&mut page, PageStep::Closed), current);
        let state = inner.lock().expect("viewer");
        assert_eq!(state.turns.waits_for_selection(start), !current);
        assert_eq!(state.page, Openness::Opening);
        assert_eq!(state.turns.takes_in(Instant::now()), !current);
    }
}

#[test]
fn a_cancelled_stop_cannot_claim_the_next_pages_check() {
    use super::super::super::rest::{Checked, before_stop};

    let inner = Server::start().viewed();
    let pending = {
        let mut state = inner.lock().expect("viewer");
        state.turns.ask();
        Arc::new(Checked {
            words: state.turns.asked().expect("pending check"),
            saves: state.save_count,
            inputs: Default::default(),
        })
    };
    let cancelled = AtomicBool::new(true);
    assert!(!before_stop(&inner, &cancelled, Some(&pending)));
    assert_eq!(Arc::weak_count(&pending), 0);

    // No background reader has been started for this viewer.
    let active = AtomicBool::new(false);
    assert!(before_stop(&inner, &active, Some(&pending)));
    let state = inner.lock().expect("viewer");
    assert_eq!(
        state.turns.asked(),
        Some(pending.words),
        "other screens still need the check"
    );
}

/// How a page goes on after a save of the part that it missed. `check` gives it the next steps.
fn after_a_missed_save(
    save: impl FnOnce(&Server),
    check: impl FnOnce(&Server, &FollowQueue, &mut Follower<'_>),
) {
    let server = Server::start();
    let inner = server.viewed();
    let [generation, cancel, at_rest] = [const { AtomicBool::new(false) }; 3];
    let refused = Refused::default();
    let mut page = Follower::new(&inner, SCREEN, &generation, &cancel, &at_rest, &refused);
    let queue = FollowQueue::default();
    server.save(PART, "1");
    assert!(takes(&mut page, server.settled(&queue, &[(PART, "1")])));
    assert!(takes(&mut page, PageStep::Opened(None, queue.batch())));
    assert_eq!(condition(&page), "current");
    save(&server);
    assert!(
        takes(&mut page, PageStep::Listens(queue.batch())),
        "the page is ended"
    );
    assert_eq!(condition(&page), "loading");
    check(&server, &queue, &mut page);
}

#[test]
fn a_page_that_opened_beside_saves_ends_for_the_repair_of_a_later_one() {
    let server = Server::start();
    let inner = server.viewed();
    let [generation, cancel, at_rest] = [const { AtomicBool::new(false) }; 3];
    let refused = Refused::default();
    let mut page = Follower::new(&inner, SCREEN, &generation, &cancel, &at_rest, &refused);
    let queue = FollowQueue::default();
    server.save(PART, "1");
    page.run_to_the_end(&ServedInputs::new());
    server.save(PART, "2");
    let computes = || PageStep::Computing {
        inputs: server.loaded(&[(PART, "1")]),
        over: Arc::default(),
    };
    assert!(takes(&mut page, computes()), "the page before it ended");
    assert!(takes(&mut page, server.settled(&queue, &[(PART, "2")])));
    assert!(takes(&mut page, PageStep::Opened(None, queue.batch())));
    server.save(PART, "3");
    assert!(!takes(&mut page, computes()), "the repair is not seen");
    assert!(page.found.overtaken.is_some());
}

/// Whether the page stays open after `step`.
fn takes(page: &mut Follower<'_>, step: PageStep) -> bool {
    page.take(step, &ServedInputs::new())
}

fn condition(page: &Follower<'_>) -> String {
    let screens = page.inner.wait(None).expect("the viewer")["screens"].take();
    screens[0]["condition"]
        .as_str()
        .expect("condition")
        .to_owned()
}

/// The answers for the files that a page which ended had missed.
fn missed(page: &Follower<'_>) -> Vec<Option<String>> {
    let missed = page.found.missed.as_ref().expect("a missed save");
    missed.values().cloned().collect()
}

#[test]
fn the_page_is_current_with_the_next_save_of_that_file() {
    after_a_missed_save(
        |server| server.save(PART, "2"),
        |server, queue, page| {
            // Another file says nothing about the part.
            assert!(takes(page, PageStep::Heard(Words::New)));
            let other = [(PART, "1"), ("other.js", "1")];
            assert!(takes(page, server.settled(queue, &other)));
            assert_eq!(condition(page), "loading");
            assert!(takes(page, PageStep::Heard(Words::New)));
            assert!(takes(page, PageStep::Quiet), "it still takes that in");
            server.save(PART, "3");
            let next = [(PART, "1"), ("part.js?t=3", "3")];
            assert!(takes(page, server.settled(queue, &next)));
            assert_eq!(condition(page), "current");
            assert!(takes(page, PageStep::Quiet));
            assert!(page.found.missed.is_none() && page.found.is_whole);
        },
    );
}

#[test]
fn the_page_ends_when_nothing_more_comes_of_a_file_that_is_gone() {
    after_a_missed_save(
        |server| server.delete(PART),
        |_, _, page| {
            assert!(!takes(page, PageStep::Quiet));
            assert_eq!(missed(page), [None]);
        },
    );
}

/// The first word can be that the connection is there. The page has taken it in when it is open.
#[test]
fn the_page_ends_also_when_it_heard_the_server_while_it_opened() {
    let server = Server::start();
    let inner = server.viewed();
    let [generation, cancel, at_rest] = [const { AtomicBool::new(false) }; 3];
    let refused = Refused::default();
    let mut page = Follower::new(&inner, SCREEN, &generation, &cancel, &at_rest, &refused);
    let queue = FollowQueue::default();
    server.save(PART, "1");
    assert!(takes(&mut page, server.settled(&queue, &[(PART, "1")])));
    assert!(takes(&mut page, PageStep::Heard(Words::New)));
    assert!(takes(&mut page, PageStep::Opened(None, queue.batch())));
    server.save(PART, "2");
    assert!(takes(&mut page, PageStep::Listens(queue.batch())));
    assert_eq!(condition(&page), "loading");
    assert!(!takes(&mut page, PageStep::Quiet), "it waits without end");
    assert_eq!(missed(&page), [Some(digest(b"2"))]);
}

/// The page says that it is open before it takes in what came meanwhile.
#[test]
fn a_change_announced_while_the_page_opens_is_waited_for() {
    let server = Server::start();
    let inner = server.viewed();
    let [generation, cancel, at_rest] = [const { AtomicBool::new(false) }; 3];
    let refused = Refused::default();
    let mut page = Follower::new(&inner, SCREEN, &generation, &cancel, &at_rest, &refused);
    let queue = FollowQueue::default();
    server.save(PART, "1");
    assert!(takes(&mut page, PageStep::Heard(Words::New)));
    let opening = queue.batch();
    let drawn = server.settled(&queue, &[(PART, "1")]);
    server.save(PART, "2");
    queue.said("part.js?t=2");
    assert!(takes(&mut page, drawn));
    assert!(takes(&mut page, PageStep::Opened(None, opening.clone())));
    assert_eq!(condition(&page), "loading", "the picture is old");
    assert!(takes(&mut page, PageStep::Listens(opening)));
    let heard = PageStep::Heard(queue.arrived(false));
    assert!(takes(&mut page, heard));
    assert!(takes(&mut page, PageStep::Quiet), "it takes that in");
    assert_eq!(condition(&page), "loading", "the picture is old");
    let new = [(PART, "1"), ("part.js?t=2", "2")];
    assert!(takes(&mut page, server.settled(&queue, &new)));
    assert_eq!(condition(&page), "current");
    assert!(takes(&mut page, PageStep::Quiet));
    assert!(page.found.missed.is_none() && page.found.is_whole);
}

#[test]
fn the_page_ends_when_the_file_is_as_before_again() {
    after_a_missed_save(
        |server| server.save(PART, "2"),
        |server, queue, page| {
            server.save(PART, "1");
            let same = [(PART, "1"), ("part.js?t=3", "1")];
            assert!(takes(page, server.settled(queue, &same)));
            assert_eq!(condition(page), "loading");
            assert!(!takes(page, PageStep::Quiet));
            assert_eq!(missed(page), [Some(digest(b"2"))]);
        },
    );
}

/// A page that came to the picture of an older save beside newer ones, and is open but does not
/// listen yet. `check` gives it the next steps.
fn opened_behind(check: impl FnOnce(&Server, &FollowQueue, &mut Follower<'_>)) {
    let server = Server::start();
    let inner = server.viewed();
    let [generation, cancel, at_rest] = [const { AtomicBool::new(false) }; 3];
    let refused = Refused::default();
    let mut page = Follower::new(&inner, SCREEN, &generation, &cancel, &at_rest, &refused);
    let queue = FollowQueue::default();
    server.save(PART, "1");
    server.save("other.js", "1");
    page.run_to_the_end(&server.loaded(&[(PART, "1"), ("other.js", "1")]));
    server.save(PART, "2");
    let old = [(PART, "1"), ("other.js", "1")];
    assert!(takes(&mut page, server.settled(&queue, &old)));
    assert!(takes(&mut page, PageStep::Opened(None, queue.batch())));
    assert_eq!(condition(&page), "loading");
    check(&server, &queue, &mut page);
}

#[test]
fn a_page_that_took_in_the_last_save_before_it_listens_stays_open() {
    opened_behind(|server, queue, page| {
        server.save("part.js?t=2", "2");
        let new = [(PART, "1"), ("part.js?t=2", "2"), ("other.js", "1")];
        assert!(takes(page, PageStep::Heard(Words::New)));
        assert!(takes(page, server.settled(queue, &new)));
        assert_eq!(condition(page), "current");
        assert!(
            takes(page, PageStep::Listens(queue.batch())),
            "it is opened once more"
        );
        assert_eq!(condition(page), "current");
        assert!(page.found.missed.is_none() && page.found.is_whole);
    });
}

#[test]
fn a_page_that_took_in_only_one_of_two_saves_before_it_listens_is_not_current() {
    opened_behind(|server, queue, page| {
        // The page does not hear of this one.
        server.save("other.js", "2");
        server.save("part.js?t=2", "2");
        let new = [(PART, "1"), ("part.js?t=2", "2"), ("other.js", "1")];
        assert!(takes(page, PageStep::Heard(Words::New)));
        assert!(takes(page, server.settled(queue, &new)));
        assert_eq!(condition(page), "loading", "it mixes two saves");
        assert!(takes(page, PageStep::Listens(queue.batch())));
        assert_eq!(condition(page), "loading");
        assert!(
            !takes(page, PageStep::Quiet),
            "nothing brings the other file"
        );
        assert_eq!(missed(page), [Some(digest(b"2"))]);
    });
}

#[test]
fn a_page_that_took_nothing_in_before_it_listens_is_opened_again() {
    opened_behind(|_, queue, page| {
        assert!(!takes(page, PageStep::Listens(queue.batch())));
        assert!(page.found.missed.is_some());
    });
}

#[test]
fn clearing_a_build_error_without_loading_the_repaired_script_is_not_a_repair() {
    for applied in [false, true] {
        let server = Server::start();
        let inner = server.viewed();
        let [generation, cancel, at_rest] = [const { AtomicBool::new(false) }; 3];
        let refused = Refused::default();
        let mut page = Follower::new(&inner, SCREEN, &generation, &cancel, &at_rest, &refused);
        let queue = FollowQueue::default();
        server.save(PART, "6");
        assert!(takes(&mut page, server.settled(&queue, &[(PART, "6")])));
        assert!(takes(&mut page, PageStep::Opened(None, queue.batch())));
        assert!(takes(&mut page, PageStep::Listens(queue.batch())));
        server.delete(PART);
        let mut broken = server.settled(&queue, &[]);
        if let PageStep::Settled(outcome, ..) = &mut broken {
            outcome.picture = Err("Unexpected token in /src/part.js:7".to_owned());
        }
        assert!(takes(&mut page, broken));
        assert_eq!(condition(&page), "failed");
        server.save(PART, "7");
        let version = if applied { "7" } else { "6" };
        let update = server.settled(&queue, &[(PART, version)]);
        assert_eq!(takes(&mut page, update), applied);
        assert_eq!(page.found.missed.is_some(), !applied);
        assert_eq!(condition(&page) == "current", applied);
    }
}
