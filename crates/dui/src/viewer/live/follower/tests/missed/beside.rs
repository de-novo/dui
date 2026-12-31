//! A save while a fresh page opens beside the one that took the last save in.

use super::{PART, SCREEN, Server, condition, condition_in, missed, takes};
use crate::{
    served_inputs::ServedInputs,
    silent_save::Saved,
    viewer::live::{
        Cancel, OpenPage,
        follower::{Follower, Refused},
        page::PageStep,
    },
};
use dui_ports::{FollowQueue, Words};
use std::{
    sync::{Arc, Mutex, atomic::AtomicBool},
    time::Instant,
};

const WORD: &str = "built";
/// A picture that lacks the content of an element.
const UNDRAWN: &str = r#"{"diagnostics":[{"code":"shadow-root-unresolved"}]}"#;

/// A fresh page that loaded the part and is open. `check` gives it the next steps. The card waits
/// for it until then.
fn opened_beside(check: impl FnOnce(&Server, &Arc<FollowQueue>, &mut Follower<'_>)) {
    opened_beside_a("{}", "current", check);
}

/// The same with a `picture` that is called `settled` when it is what the server has.
fn opened_beside_a(
    picture: &'static str,
    settled: &str,
    check: impl FnOnce(&Server, &Arc<FollowQueue>, &mut Follower<'_>),
) {
    let mut server = Server::start();
    server.picture = picture;
    let inner = server.viewed();
    let refused = Refused::default();
    let queue = Arc::new(FollowQueue::default());
    let [generation, cancel, at_rest] = [const { AtomicBool::new(false) }; 3];
    server.save(PART, "1");
    let mut before = Follower::new(&inner, SCREEN, &generation, &cancel, &at_rest, &refused);
    assert!(takes(&mut before, server.settled(&queue, &[(PART, "1")])));
    assert!(takes(&mut before, PageStep::Opened(None, queue.batch())));
    assert_eq!(condition(&before), settled);

    let open = OpenPage::new();
    let mine = Cancel::new();
    let flag = Arc::clone(&mine.0);
    {
        let mut state = inner.lock().expect("the viewer");
        inner.commit(&mut state, |state| {
            state.foreground = Arc::downgrade(&open);
            state.took_in_place(Instant::now());
            state.taken.insert(SCREEN.to_owned(), mine);
        });
    }
    let queue = Arc::new(FollowQueue::default());
    // The server said this before.
    queue.said(WORD);
    let at_rest = AtomicBool::new(false);
    let mut page = Follower::new(&inner, SCREEN, &flag, &flag, &at_rest, &refused);
    page.open_beside();
    assert!(takes(&mut page, server.settled(&queue, &[(PART, "1")])));
    assert!(takes(&mut page, PageStep::Opened(None, queue.batch())));
    check(&server, &queue, &mut page);
}

fn unchanged(queue: &FollowQueue, loaded: bool) -> PageStep {
    PageStep::Unchanged {
        revision: queue.batch(),
        loaded,
    }
}

/// `step` has the server asked. Gives what the card says before the answer is there.
fn condition_while_asked(server: &Server, page: &mut Follower<'_>, step: PageStep) -> String {
    let said = Arc::new(Mutex::new(None));
    std::thread::scope(|scope| {
        let (asked, is_asked) = std::sync::mpsc::channel();
        let (answer, may_answer) = std::sync::mpsc::channel::<()>();
        *server.meanwhile.lock().expect("what happens") = Some(Box::new(move || {
            asked.send(()).expect("the test");
            may_answer.recv().expect("the test");
        }));
        let (inner, kept) = (page.inner, Arc::clone(&said));
        scope.spawn(move || {
            is_asked.recv().expect("a question");
            *kept.lock().expect("condition") = Some(condition_in(inner));
            answer.send(()).expect("the server");
        });
        let goes_on = takes(page, step);
        // Without a question nobody waits for one any more.
        drop(server.meanwhile.lock().expect("what happens").take());
        assert!(goes_on);
    });
    let said = said.lock().expect("condition").take();
    said.expect("a condition")
}

#[test]
fn the_card_is_not_current_before_the_server_answered_what_was_missed() {
    opened_beside(|server, queue, page| {
        let listens = PageStep::Listens(queue.batch());
        assert_eq!(condition_while_asked(server, page, listens), "checking");
        assert_eq!(condition(page), "current");
        assert!(page.found.is_whole && page.found.missed.is_none());
    });
}

#[test]
fn a_page_that_nothing_connects_to_the_server_is_current_after_the_answers() {
    for step in [PageStep::Quiet, PageStep::Closed] {
        opened_beside(|server, _, page| {
            assert_eq!(condition_while_asked(server, page, step), "checking");
            assert_eq!(condition(page), "current");
        });
    }
}

#[test]
fn a_save_before_the_page_listens_is_found_by_the_question() {
    for words in [Words::New, Words::Repeated] {
        opened_beside(|server, queue, page| {
            server.save(PART, "2");
            assert!(takes(page, PageStep::Heard(words)));
            assert_eq!(condition(page), "checking", "{words:?}");
            assert!(!takes(page, PageStep::Listens(queue.batch())));
            assert_eq!(condition(page), "checking", "{words:?}");
            assert_eq!(
                missed(page),
                server
                    .loaded(&[(PART, "2")])
                    .into_values()
                    .collect::<Vec<_>>()
            );
            assert!(!page.is_open_page() && !page.found.was_open);
        });
    }
}

/// The server has answered about the part already, so only the page can know of the save.
#[test]
fn a_save_after_the_page_listens_is_taken_in_before_the_card_is_current() {
    for (word, words) in [("built again", Words::New), (WORD, Words::Repeated)] {
        for loaded in [true, false] {
            opened_beside(|server, queue, page| {
                let listens = PageStep::Listens(queue.batch());
                let (files, says) = (server.clone(), Arc::clone(queue));
                *server.meanwhile.lock().expect("what happens") = Some(Box::new(move || {
                    files.save(PART, "2");
                    says.said(word);
                }));
                assert!(takes(page, listens));
                assert_ne!(condition(page), "current", "{words:?}");
                assert!(takes(page, PageStep::Heard(words)));
                assert_ne!(condition(page), "current", "{words:?}");
                assert!(takes(page, unchanged(queue, loaded)));
                let expected = if loaded { "checking" } else { "current" };
                assert_eq!(condition(page), expected, "{words:?}");
            });
        }
    }
}

/// A page can take a save in while it is still beside the open one.
#[test]
fn a_page_that_took_something_in_before_it_listens_is_checked_again() {
    opened_beside(|_, queue, page| {
        assert!(takes(page, unchanged(queue, true)));
        assert!(takes(page, PageStep::Listens(queue.batch())));
        assert_eq!(condition(page), "checking");
        assert!(page.is_open_page());
    });
}

#[test]
fn a_file_that_was_missed_before_does_not_open_the_page_again() {
    opened_beside(|server, queue, page| {
        server.save(PART, "2");
        let known: ServedInputs = server.loaded(&[(PART, "2")]);
        assert!(page.take(PageStep::Listens(queue.batch()), &known));
        assert_eq!(condition(page), "current");
    });
}

/// Without some content a card says `incomplete` in place of `current`. Both mean that the picture
/// is what the server has now.
#[test]
fn a_picture_that_lacks_content_waits_for_the_answers_as_well() {
    opened_beside_a(UNDRAWN, "incomplete", |server, queue, page| {
        let listens = PageStep::Listens(queue.batch());
        assert_eq!(condition_while_asked(server, page, listens), "checking");
        assert_eq!(condition(page), "incomplete");
    });
    opened_beside_a(UNDRAWN, "incomplete", |server, queue, page| {
        let says = Arc::clone(queue);
        *server.meanwhile.lock().expect("what happens") = Some(Box::new(move || says.said(WORD)));
        assert!(takes(page, PageStep::Listens(queue.batch())));
        assert_eq!(condition(page), "checking");
        assert!(takes(page, unchanged(queue, false)));
        assert_eq!(condition(page), "incomplete");
    });
}

/// The connection opens with a word, and the page listens before it has taken that in.
#[test]
fn a_page_that_takes_the_place_still_takes_in_what_it_heard_since_it_is_open() {
    for is_taken_in in [true, false] {
        opened_beside(|_, queue, page| {
            assert!(takes(page, PageStep::Heard(Words::New)));
            if is_taken_in {
                assert!(takes(page, unchanged(queue, false)));
            }
            assert!(takes(page, PageStep::Listens(queue.batch())));
            assert_eq!(page.hears, !is_taken_in);
            assert!(takes(page, unchanged(queue, false)));
            assert!(!page.hears);
            assert_eq!(condition(page), "current");
        });
    }
}

/// The word is taken for an answer to dui, and the open page makes nothing of it. The saved file is
/// seen a moment later, when the fresh page has taken the place already.
#[test]
fn a_word_during_the_fresh_load_keeps_the_card_from_current_until_the_saves_are_looked_at() {
    opened_beside(|_, queue, page| {
        let before = Instant::now();
        let mut state = page.inner.lock().expect("the viewer");
        page.inner.commit(&mut state, |state| {
            state.turns.see_saves();
            state.server_heard(Words::New, true);
        });
        drop(state);
        assert!(takes(page, PageStep::Listens(queue.batch())));
        assert_eq!(condition(page), "checking");
        let mut state = page.inner.lock().expect("the viewer");
        page.inner.commit(&mut state, |state| {
            state.file_saved(Saved {
                after: before,
                before: Instant::now(),
            });
        });
        assert!(state.check.is_some(), "it loads once more");
        drop(state);
        assert_eq!(condition(page), "checking");
    });
}
