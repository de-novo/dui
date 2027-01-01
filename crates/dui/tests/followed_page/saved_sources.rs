//! What the sources say of the screens while the pictures of the server follow a save.

use super::{
    developer_server::{Server, Viewer, is_current},
    routes::{PAGE, open, part, wait_until},
};
use std::{
    thread,
    time::{Duration, Instant},
};

const PART: &str = "/part.js";
const ROUTES: &str = "src/main.tsx";
const PAGES: &str = "src/pages.tsx";

fn drawn(server: &Server) -> Viewer {
    server.give(PART, Some(part("notes")));
    let viewer = open(server);
    viewer.until_all("the map fills", is_current);
    server.wait_for_the_open_page();
    viewer
}

fn place(viewer: &Viewer) -> String {
    viewer.place("route:/a")
}

#[test]
fn a_new_route_is_in_the_sources_within_ten_seconds_while_saves_never_stop() {
    let server = Server::default();
    server.give("/new", Some(PAGE.to_owned()));
    let viewer = drawn(&server);
    assert!(!viewer.sources().contains("route:/new"));
    let routes = viewer.file(ROUTES);
    let element = "{ path: \"/a\", element: <A /> },";
    let route = "{ path: \"/new\", element: <A /> },";
    assert!(routes.contains(element));
    viewer.save_file(
        ROUTES,
        &routes.replace(element, &format!("{element}{route}")),
    );
    let saved = Instant::now();
    let mut number = 0;
    loop {
        let cards = viewer.cards();
        if let Some(new) = cards.get("route:/new")
            && new.picture.is_some()
            && viewer.sources().contains("route:/new")
            && viewer.picture(new).contains("notes")
        {
            break;
        }
        assert!(
            saved.elapsed() < Duration::from_secs(10),
            "{number} saves, card {:?}, source known {}, page requests {}",
            cards.get("route:/new"),
            viewer.sources().contains("route:/new"),
            server.worker_requests("/new"),
        );
        number += 1;
        viewer.save_file("src/other.ts", &format!("export const other = {number};"));
        server.update(PART, &part(&format!("{number} notes")));
        thread::sleep(Duration::from_millis(300));
    }
    assert!(number > 0);
    assert!(saved.elapsed() < Duration::from_secs(10), "{number} saves");
    server.update(PART, &part("final notes"));
    wait_until("the new route shows the last save after the burst", || {
        viewer
            .cards()
            .get("route:/new")
            .is_some_and(|card| is_current(card) && viewer.picture(card).contains("final notes"))
    });
}

#[test]
fn a_screen_has_no_line_while_its_file_is_newer_than_what_is_known_of_it() {
    let server = Server::default();
    let viewer = drawn(&server);
    let before = viewer.cards().remove("route:/a").expect("the screen");
    let file = format!("{PAGES}:");
    assert_eq!(place(&viewer), format!("{file}2:8"));
    // The server has nothing to say about it.
    viewer.save_file(PAGES, &format!("\n\n{}", viewer.file(PAGES)));
    wait_until("the save is seen", || place(&viewer) == PAGES);
    wait_until("the save is analysed", || {
        place(&viewer) == format!("{file}4:8")
    });
    let after = viewer.cards().remove("route:/a").expect("the screen");
    assert_eq!(after.picture, before.picture, "it is the same picture");
}

mod comparison {
    use super::super::{
        developer_server::{Server, is_current},
        routes::{open_beside, part, wait_until},
    };
    use std::{
        cell::Cell,
        time::{Duration, Instant},
    };

    const QUIET: Duration = Duration::from_secs(3);
    const MODULE: &str = "/src/observed.js";
    const HOME: &str = "new EventSource('/events').onmessage = ({ data }) => {
        if (data === 'which page') {
            document.querySelector('main').textContent = 'listening to ' + location.pathname + ' now';
            return;
        }
        document.querySelector('#root').setAttribute('data-message', data);
    };
    import(location.pathname === '/a' ? '/src/observed.js' : '/part.js');";

    #[derive(Clone, Copy, PartialEq, Debug)]
    enum When {
        During,
        After,
        Twice,
        OldMessage,
        Switched,
    }

    /// Only the background screen reads this module. While its old reply is held, an
    /// edit must not be lost even if the shown page has already heard an unrelated word.
    fn edit(when: When) {
        let server = Server::default();
        let first = part("amber margin");
        let last = part("green margin");
        assert_eq!(first.len(), last.len());
        server.give(MODULE, Some(first.clone()));
        server.give("/part.js", Some(part("neutral margin")));
        let viewer = open_beside(
            &server,
            HOME,
            &[("src/observed.js", &first), ("src/other.js", "// earlier")],
        );
        let initial = viewer.until_all("initial pictures", is_current);
        let old = &initial["route:/a"];
        assert!(viewer.picture(old).contains("amber margin"));
        server.wait_for_the_open_page();
        let original = server.pages();
        assert_eq!(original.len(), 1);
        let worker = server.worker_requests(MODULE);
        let unchanged = ["/b", "/c", "/d"].map(|url| server.worker_requests(url));
        let unchanged_pages =
            ["/b", "/c", "/d"].map(|url| initial[&format!("route:{url}")].picture);
        let openings = server.openings();
        let questions = server.questions(MODULE);
        let counts = || server.asked.lock().expect("requests").clone();
        let switched = usize::from(when == When::Switched);
        let mut expected = counts();
        // Three comparisons cover the held answer, the edit and the
        // confirmation. Only /a loads again. Switching also opens /b.
        for (path, more) in [
            ("/", 3),
            ("/a", 5),
            ("/b", 3 + 2 * switched),
            ("/c", 3),
            ("/d", 3),
            ("/events", 1 + switched),
            ("/part.js", 3 + 2 * switched),
            ("/src/main.tsx", 4 + 2 * switched),
            (MODULE, 5),
        ] {
            *expected.get_mut(path).expect("an initial request") += more;
        }
        let held = server.hold_comparison(MODULE);
        if when == When::OldMessage {
            server.tell("older");
        } else {
            viewer.save_file("src/other.js", "// unrelated revision");
        }
        held.await_request();
        assert!(server.questions(MODULE) > questions);
        assert_eq!(
            server.worker_requests(MODULE),
            worker,
            "a comparison, not a reload"
        );
        let start = Instant::now();
        println!(
            "held {when:?} at {} questions, {worker} worker loads",
            server.questions(MODULE)
        );
        let write = |answer: &str| {
            server.give(MODULE, Some(answer.to_owned()));
            viewer.save_file("src/observed.js", answer);
        };
        match when {
            When::During | When::OldMessage | When::Switched => write(&last),
            When::Twice => write(&part("black margin")),
            When::After => {}
        }
        if when == When::Switched {
            viewer.select("route:/b");
        }
        held.release();
        if matches!(when, When::After | When::Twice) {
            write(&last);
        }
        // The new picture can already be current while the server is still
        // counting the other documents in the final comparison. Require both
        // within the same deadline. An extra request can never be undone.
        let requests_within = |limits: &std::collections::BTreeMap<String, usize>| {
            let now = counts();
            for (path, count) in &now {
                assert!(
                    limits.get(path).is_some_and(|limit| count <= limit),
                    "unexpected requests for {path} during {when:?}: {now:?}, limit {limits:?}"
                );
            }
            now
        };
        wait_until(
            "the background edit and all requests of the final comparison",
            || {
                let cards = viewer.cards();
                let updated = &cards["route:/a"];
                requests_within(&expected) == expected
                    && is_current(updated)
                    && updated.picture != old.picture
                    && viewer.picture(updated).contains("green margin")
            },
        );
        // The selected page does not import the edited module. With no message it
        // can legitimately report a silent save. No other page should do so.
        let selected = if when == When::Switched {
            "route:/b"
        } else {
            "route:/"
        };
        let updated = viewer.until_all("confirmed edit and a settled selection", |card| {
            is_current(card)
                || (card.condition == "silent" && card.reason.contains("src/observed.js"))
        });
        assert_eq!(updated.len(), initial.len());
        for (screen, card) in &updated {
            if screen != selected {
                assert!(is_current(card), "{screen} {card:?}");
            }
        }
        assert_eq!(viewer.card().picture, updated[selected].picture);
        assert_eq!(
            server.worker_requests(MODULE),
            worker + 1,
            "extra module load"
        );
        assert_eq!(
            server.openings(),
            openings + 1 + switched,
            "unexpected reconnect"
        );
        let active = server.pages();
        assert_eq!(active.len(), 1, "only the selected page listens");
        if when == When::Switched {
            assert_ne!(active, original, "the old listener stayed open");
        } else {
            assert_eq!(active, original, "the listener was replaced");
        }
        assert_eq!(counts(), expected, "requests before settling {when:?}");
        for (index, url) in ["/b", "/c", "/d"].iter().enumerate() {
            if when == When::Switched && *url == "/b" {
                continue;
            }
            assert_eq!(
                server.worker_requests(url),
                unchanged[index],
                "{url} reloaded"
            );
            assert_eq!(
                updated[&format!("route:{url}")].picture,
                unchanged_pages[index],
                "{url} redrawn"
            );
        }
        for _ in 0..2 {
            std::thread::sleep(QUIET);
            let now = viewer.cards();
            assert_eq!(server.worker_requests(MODULE), worker + 1);
            assert_eq!(server.openings(), openings + 1 + switched);
            assert_eq!(server.pages(), active);
            assert_eq!(counts(), expected, "extra requests after {when:?}");
            for (screen, card) in &updated {
                assert_eq!(now[screen].picture, card.picture, "{screen} redrawn");
            }
        }
        let final_text = viewer.picture(&updated["route:/a"]);
        assert!(final_text.contains("green margin"));
        assert!(!final_text.contains("amber margin"));
        assert!(!final_text.contains("black margin"));
        assert!(viewer.picture(&viewer.card()).contains("neutral margin"));
        println!(
            "{when:?} confirmed after {:?}, requests {} to {}, workers {} to {}",
            start.elapsed(),
            questions,
            server.questions(MODULE),
            worker,
            server.worker_requests(MODULE)
        );

        // All the unedited screens show the same words. Ask the surviving
        // listener for its own address after the two quiet intervals.
        let answer = if when == When::Switched {
            "listening to /b now"
        } else {
            "listening to / now"
        };
        let loads = || {
            expected
                .keys()
                .map(|path| server.worker_requests(path))
                .collect::<Vec<_>>()
        };
        let before_probe = loads();
        server.tell("which page");
        wait_until("the selected page answers", || {
            let card = viewer.card();
            card.picture != updated[selected].picture && viewer.picture(&card).contains(answer)
        });
        // Hearing the question and showing the answer both request a
        // comparison. They may share one. Keep the listener under observation
        // while those requests finish, independently of the edit budget above.
        let mut once = expected.clone();
        let mut twice = expected.clone();
        for (path, count) in &mut once {
            if path != "/events" {
                *count += 1;
                twice.insert(path.clone(), *count + 1);
            }
        }
        // The reader can wait up to a second after the preceding reply.
        // Start the quiet interval only after the server has finished a full
        // set, and restart it if the second one arrives between observations.
        let quiet = Cell::new(None::<(bool, Instant)>);
        wait_until("the listener's comparisons finish", || {
            let now = requests_within(&twice);
            let second = now == twice;
            if server.replying() || !(second || now == once) {
                quiet.set(None);
                return false;
            }
            if let Some((seen, since)) = quiet.get()
                && seen == second
            {
                return since.elapsed() >= QUIET;
            }
            quiet.set(Some((second, Instant::now())));
            false
        });
        assert!(viewer.picture(&viewer.card()).contains(answer));
        assert_eq!(loads(), before_probe);
        assert_eq!(server.pages(), active);
        assert_eq!(server.openings(), openings + 1 + switched);
    }

    #[test]
    fn an_edit_during_a_comparison_reaches_the_background_screen() {
        edit(When::During);
    }

    #[test]
    fn an_edit_right_after_the_reply_reaches_the_background_screen() {
        edit(When::After);
    }

    #[test]
    fn two_rapid_edits_reach_the_last_version() {
        edit(When::Twice);
    }

    #[test]
    fn an_older_message_does_not_cover_the_next_save() {
        edit(When::OldMessage);
    }

    #[test]
    fn selecting_another_page_during_the_check_keeps_the_edit() {
        edit(When::Switched);
    }

    #[test]
    fn selecting_a_page_while_its_old_reply_is_in_flight() {
        let server = Server::default();
        let first = part("amber margin");
        let last = part("green margin");
        assert_eq!(first.len(), last.len());
        server.give(MODULE, Some(first.clone()));
        server.give("/part.js", Some(part("neutral margin")));
        let viewer = open_beside(
            &server,
            HOME,
            &[("src/observed.js", &first), ("src/other.js", "// earlier")],
        );
        let initial = viewer.until_all("initial pictures", is_current);
        let old = &initial["route:/a"];
        assert!(viewer.picture(old).contains("amber margin"));
        server.wait_for_the_open_page();
        let original = server.pages();
        assert_eq!(original.len(), 1);
        let worker = server.worker_requests(MODULE);
        let held = server.hold_comparison(MODULE);
        viewer.save_file("src/other.js", "// unrelated revision");
        held.await_request();
        assert_eq!(server.worker_requests(MODULE), worker);
        // Change the very screen selected below. Its old comparison still has the original bytes.
        server.give(MODULE, Some(last.clone()));
        viewer.save_file("src/observed.js", &last);
        viewer.select("route:/a");
        wait_until("the selected page has drawn and subscribed", || {
            let card = &viewer.cards()["route:/a"];
            let active = server.pages();
            is_current(card)
                && card.picture != old.picture
                && viewer.picture(card).contains("green margin")
                && active.len() == 1
                && active != original
                && viewer.card().picture == card.picture
        });
        let new = viewer.card();
        let listener = server.pages();
        let seen = server.questions(MODULE);
        let workers = server.worker_requests(MODULE);
        assert_eq!(workers, worker + 1);
        assert_eq!(listener.len(), 1);
        assert_ne!(listener, original);
        held.release();
        wait_until("a fresh comparison", || server.questions(MODULE) > seen);
        for _ in 0..2 {
            std::thread::sleep(QUIET);
            let state = viewer.cards();
            let current = &state["route:/a"];
            assert_eq!(listener, server.pages());
            assert_eq!(server.questions(MODULE), seen + 1, "one fresh comparison");
            assert_eq!(server.worker_requests(MODULE), workers);
            assert_eq!(current.picture, new.picture);
            assert!(is_current(current), "{state:?}");
            assert!(viewer.picture(current).contains("green margin"));
        }
        server.tell("which page");
        wait_until("the new page still answers", || {
            let card = viewer.card();
            is_current(&card)
                && card.picture != new.picture
                && viewer.picture(&card).contains("listening to /a now")
        });
        assert_eq!(server.pages(), listener);
        assert_eq!(server.worker_requests(MODULE), workers);
    }
}
