//! Following a server with a view that draws each picture in many parts, as the map viewer does.

use crate::snapshot;
use dui_render_gpui::viewer::{
    ProjectManifest,
    live::{self, Drawing, LiveNews, LivePicture, LiveQuery, LiveSource, LiveView},
};
use gpui_kit::{
    AppContext, Context, HeadlessAppContext, IntoElement, Render, Window, WindowOptions, div,
};
use serde_json::{Value, json};
use std::{
    cell::{Cell, RefCell},
    collections::VecDeque,
    future,
    rc::Rc,
    task::{Poll, Waker},
    time::Duration,
};

const PARTS: usize = 5;

/// The answers of a server. What it says after the first one comes in the middle of a picture.
#[derive(Clone, Default)]
struct Server {
    answers: Rc<RefCell<VecDeque<Value>>>,
    waits: Rc<RefCell<Option<Waker>>>,
    log: Rc<RefCell<Vec<String>>>,
    /// How many downloads of a picture fail before one goes through.
    lost: Rc<Cell<usize>>,
    /// Whether no download ever ends.
    silent: Rc<Cell<bool>>,
    /// Whether other work has to wait for a picture.
    awaited: Rc<Cell<bool>>,
}

impl Server {
    fn say(&self, answer: Value) {
        self.answers.borrow_mut().push_back(answer);
        if let Some(waker) = self.waits.borrow_mut().take() {
            waker.wake();
        }
    }

    fn note(&self, what: String) {
        self.log.borrow_mut().push(what);
    }
}

impl LiveSource for Server {
    type Picture = ();

    async fn text(&self, path: &str) -> Result<String, String> {
        if path.starts_with("/api/live/model") {
            if self.silent.get() {
                return future::pending().await;
            }
            if let Some(left) = self.lost.get().checked_sub(1) {
                self.lost.set(left);
                self.note("lost".to_owned());
                return Err("connection reset".to_owned());
            }
            return Ok(String::new());
        }
        let next = future::poll_fn(|cx| match self.answers.borrow_mut().pop_front() {
            Some(answer) => Poll::Ready(answer),
            None => {
                *self.waits.borrow_mut() = Some(cx.waker().clone());
                Poll::Pending
            }
        });
        Ok(next.await.to_string())
    }

    async fn picture(&self, _: &LiveQuery, _: &str) -> Result<(), String> {
        Ok(())
    }

    fn now_ms() -> f64 {
        0.0
    }
}

struct Slow {
    query: LiveQuery,
    server: Server,
    parts: usize,
    /// What the server says once the picture 1 is half done.
    later: Option<Value>,
}

impl Render for Slow {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

impl LiveView for Slow {
    type Picture = ();

    fn live_query(&self) -> Option<LiveQuery> {
        Some(self.query.clone())
    }

    fn live_in_view(&self) -> Vec<String> {
        vec![self.query.screen.clone()]
    }

    fn hear_live(&mut self, news: Vec<LiveNews>, _: &mut Context<Self>) {
        for LiveNews { condition, .. } in news {
            self.server.note(format!("{condition:?}"));
        }
    }

    fn draw_live(
        &mut self,
        picture: LivePicture<()>,
        _: fn() -> f64,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Drawing {
        self.server.note(format!("begin {}", picture.number));
        self.parts = 0;
        Drawing::Unfinished
    }

    fn go_on_live(
        &mut self,
        _: &str,
        _: fn() -> f64,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Drawing {
        self.parts += 1;
        if self.parts == PARTS / 2
            && let Some(answer) = self.later.take()
        {
            self.server.note("said".to_owned());
            self.server.say(answer);
        }
        if self.parts < PARTS {
            return Drawing::Unfinished;
        }
        self.server.note("end".to_owned());
        Drawing::Done
    }

    fn await_live(&mut self, awaited: bool, _: &mut Context<Self>) {
        self.server.awaited.set(awaited);
    }
}

fn answer(revision: u64, condition: &str, number: u64) -> Value {
    json!({"revision": revision, "screens": [{
        "screen": "home", "condition": condition, "reason": "missing bracket",
        "picture": {"number": number, "times": {}},
    }]})
}

/// What a view heard and drew when the server says `later` in the middle of the first picture.
fn followed(later: Value) -> Vec<String> {
    let server = Server::default();
    server.say(answer(1, "current", 1));
    let (cx, _opening) = shown(&server, Some(later));
    cx.run_until_parked();
    server.log.take()
}

/// Opens a view that follows `server`, for as long as the second value lives.
fn shown(server: &Server, later: Option<Value>) -> (HeadlessAppContext, impl Sized) {
    let runs = json!([{"key": "k", "version": "run-1", "followsServer": true}]);
    let mut runs = ProjectManifest::from_value(&runs).expect("runs").projects;
    let view = Slow {
        query: LiveQuery {
            entry: runs.remove(0),
            state: None,
            selection: 0,
            viewport: (390, 844),
            screen: "home".to_owned(),
        },
        server: server.clone(),
        parts: 0,
        later,
    };
    let mut cx = snapshot::undrawn_app();
    let source = server.clone();
    let opening = cx.update(|cx| {
        cx.open_window(WindowOptions::default(), |window, cx| {
            cx.new(|cx| {
                live::follow(source, window, cx);
                view
            })
        })
    });
    (cx, opening)
}

#[test]
fn a_picture_whose_download_failed_is_asked_for_again() {
    let server = Server::default();
    server.lost.set(2);
    server.say(answer(1, "current", 1));
    let (cx, _opening) = shown(&server, None);
    // Nothing new is said meanwhile, so nobody else would ask for it.
    for _ in 0..5 {
        cx.run_until_parked();
        cx.advance_clock(Duration::from_secs(5));
    }
    assert_eq!(
        server.log.take(),
        ["Current", "lost", "lost", "begin 1", "end"]
    );
}

#[test]
fn an_error_is_heard_while_a_picture_is_being_drawn() {
    let log = followed(answer(2, "failed", 1));
    let failed = r#"Failed("missing bracket")"#;
    assert_eq!(log, ["Current", "begin 1", "said", failed, "end"]);
}

#[test]
fn a_newer_picture_ends_the_drawing_of_the_one_before() {
    let log = followed(answer(2, "current", 2));
    let expected = ["Current", "begin 1", "said", "Current", "begin 2", "end"];
    assert_eq!(log, expected);
}

#[test]
fn other_work_does_not_wait_for_a_picture_that_never_comes() {
    for silent in [true, false] {
        let server = Server::default();
        server.silent.set(silent);
        server.lost.set(usize::MAX);
        server.say(answer(1, "current", 1));
        let (cx, _opening) = shown(&server, None);
        cx.run_until_parked();
        if silent {
            assert!(server.awaited.get(), "it can still come");
        }
        for second in 0..5 {
            cx.advance_clock(Duration::from_secs(1));
            cx.run_until_parked();
            assert!(!server.awaited.get(), "silent {silent}, second {second}");
        }
    }
}

#[test]
fn replacing_a_pending_download_does_not_restart_the_wait() {
    let server = Server::default();
    server.silent.set(true);
    server.say(answer(1, "current", 1));
    let (cx, _opening) = shown(&server, None);
    cx.run_until_parked();
    assert!(server.awaited.get());

    cx.advance_clock(Duration::from_millis(600));
    server.say(answer(2, "current", 2));
    cx.run_until_parked();
    assert!(server.awaited.get());
    cx.advance_clock(Duration::from_millis(500));
    cx.run_until_parked();
    assert!(!server.awaited.get(), "the first wait has elapsed");

    server.say(answer(3, "current", 3));
    cx.run_until_parked();
    assert!(!server.awaited.get(), "still no completed download");

    server.silent.set(false);
    server.say(answer(4, "current", 4));
    cx.run_until_parked();
    assert!(server.log.borrow().iter().any(|line| line == "end"));
    server.silent.set(true);
    server.say(answer(5, "current", 5));
    cx.run_until_parked();
    assert!(server.awaited.get(), "a fresh download gets its own wait");
}
