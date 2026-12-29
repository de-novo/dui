//! Which screens a save lets wait while the map fills.

use super::{
    developer_server::{Server, is_current, next},
    routes::{OTHERS, open, open_with, part, wait_until},
};
use std::{thread, time::Duration};

#[test]
fn overlapping_save_rechecks_a_lazy_script_before_the_first_picture_is_current() {
    const LAZY: &str = "/lazy.js";
    const FINISH: &str = "/finish.js";
    let server = Server::default();
    server.give("/part.js", Some(part("three notes")));
    server.give(
        LAZY,
        Some(format!("import '/finish.js'; {}", part("old notes"))),
    );
    server.give(FINISH, Some("export {};".to_owned()));
    // Only /a uses the lazy script. Wait in its dependency, after reading
    // that script but before the viewer has any record of its address.
    server.hold(&[FINISH, "/b", "/c", "/d"]);
    let viewer = open_with(
        &server,
        "new EventSource('/events').onmessage = ({data}) => import(data);
         import(location.pathname === '/a' ? '/lazy.js' : '/part.js');",
    );
    let first = viewer.until("the selected screen opens", is_current);
    wait_until("the first page read its lazy module", || {
        server.worker_requests(FINISH) > 0
    });
    server.give(LAZY, Some(part("saved notes")));
    server.hold(&[LAZY]);
    server.update("/notice.js", &part("home updated"));
    next(&viewer, "the selected page heard the save", &first);
    server.release(FINISH);
    wait_until("the page finishes or asks for confirmation", || {
        viewer.cards()["route:/a"].picture.is_some() || server.questions(LAZY) > 1
    });
    let first = viewer.cards()["route:/a"].clone();
    server.release(LAZY);
    assert!(
        !is_current(&first),
        "an unchecked picture was current: {first:?}"
    );
    wait_until(
        "the saved script wins before the other routes finish",
        || {
            let current = &viewer.cards()["route:/a"];
            is_current(current) && viewer.picture(current).contains("saved notes")
        },
    );
    for page in ["/b", "/c", "/d"] {
        server.release(page);
    }
    viewer.until_all("all pages open", is_current);
}

#[test]
fn query_variants_remain_live_after_their_contents_match_and_the_page_is_deselected() {
    const X: &str = "/part.js?part=x";
    const Y: &str = "/part.js?part=y";
    let server = Server::default();
    server.give("/part.js", Some(part("other page")));
    server.give(X, Some(part("original x")));
    server.give(Y, Some(part("shared contents")));
    let viewer = open_with(
        &server,
        "new EventSource('/events').onmessage = ({data}) => import(data);
         if (location.pathname === '/') {
           await import('/part.js?part=y');
           await import('/part.js?part=x');
         } else await import('/part.js');",
    );
    viewer.until_all("the map fills", is_current);
    server.wait_for_the_open_page();
    let before = viewer.card();
    assert!(viewer.picture(&before).contains("original x"));
    let checks = server.questions(X);
    server.give(X, Some(part("shared contents")));
    server.update("/notice.js", &part("home updated"));
    next(&viewer, "the selected page heard the first save", &before);
    wait_until("the server confirmed the equal bytes", || {
        server.questions(X) >= checks + 2
    });
    server.wait_for_the_open_page();
    let checked = [X, Y].map(|path| server.questions(path));
    let openings = server.openings();
    viewer.select("route:/a");
    wait_until("the new selection listens", || server.openings() > openings);
    server.wait_for_the_open_page();
    assert!(server.questions(Y) > checked[1]);
    assert!(
        server.questions(X) > checked[0],
        "the viewer forgot the x variant"
    );
    server.give(X, Some(part("new x")));
    server.update("/later.js", &part("other page updated"));
    wait_until("the old selection follows changes to x", || {
        let home = &viewer.cards()["route:/"];
        is_current(home) && viewer.picture(home).contains("new x")
    });
}

#[test]
fn switching_size_moves_both_loaders_and_keeps_the_first_picture() {
    let server = Server::default();
    server.give("/part.js", Some(part("three notes")));
    server.hold(&OTHERS);
    let viewer = open(&server);
    let first = viewer.until("the first size opens", is_current);
    // The host asks for the document before the worker starts. Held
    // documents have no recorded inputs that a freshness check can read.
    let starts = || OTHERS.map(|path| server.questions(path));
    wait_until("both loaders start at the first size", || {
        starts().into_iter().filter(|count| *count > 0).count() >= 2
    });
    let before = starts();

    // One window moves. The retained size has no other window. Both
    // loaders should be available even before the old pictures expire.
    viewer.live_at(900);
    wait_until("both loaders start at the new size", || {
        starts()
            .into_iter()
            .zip(before)
            .filter(|(now, old)| *old != 0 && *now > *old)
            .count()
            >= 2
    });
    for other in OTHERS {
        server.release(other);
    }
    assert_eq!(viewer.card().picture, first.picture);
    viewer.until_all("the map resumes after switching back", is_current);
}

#[test]
fn a_save_on_the_shown_screen_goes_before_every_first_picture_that_has_not_started() {
    let server = Server::default();
    server.give("/part.js", Some(part("three notes")));
    // The first ones that load for the map hang until the save was seen.
    server.hold(&OTHERS);
    let viewer = open(&server);
    let first = viewer.until("the shown page opens", is_current);
    // The one that gave the first picture is closed; another one stays open.
    wait_until("the shown page listens", || server.openings() > 1);
    server.wait_for_the_open_page();
    let started = || OTHERS.map(|other| server.questions(other));
    wait_until("others load for the map", || {
        started().iter().sum::<usize>() >= 2
    });
    let before = started();
    assert!(before.contains(&0), "some did not start: {before:?}");

    // The shown page takes longer for the save than the ones before it need for their first
    // picture, so that there is room for others that did not start.
    server.hold(&["/part.js?t=1"]);
    server.update("/part.js?t=1", &part("four notes"));
    for other in OTHERS {
        server.release(other);
    }
    thread::sleep(Duration::from_secs(3));
    for (other, (before, now)) in OTHERS.iter().zip(before.iter().zip(started())) {
        assert!(*before > 0 || now == 0, "{other} went before the save");
    }

    server.release("/part.js?t=1");
    let saved = next(&viewer, "the save shows", &first);
    assert!(viewer.picture(&saved).contains("four notes"));
    let all = viewer.until_all("the map fills after it", is_current);
    assert_eq!(all.len(), 1 + OTHERS.len());
}

#[test]
fn an_address_that_a_later_save_replaced_is_not_asked_for_again() {
    let server = Server::default();
    server.give("/part.js", Some(part("no notes")));
    let viewer = open(&server);
    let mut card = viewer.until_all("the map fills", is_current)["route:/"].clone();
    server.wait_for_the_open_page();
    // Every address of the part gives its newest version, as a developer's server does.
    let save = |number: usize| {
        let text = part(&format!("{number} notes"));
        for older in 1..number {
            server.give(&format!("/part.js?t={older}"), Some(text.clone()));
        }
        server.give("/part.js", Some(text.clone()));
        server.update(&format!("/part.js?t={number}"), &text);
    };
    let asked = |number: usize| server.questions(&format!("/part.js?t={number}"));
    for number in 1..=5 {
        save(number);
        card = next(&viewer, "the save shows", &card);
        assert!(viewer.picture(&card).contains(&format!("{number} notes")));
        // The shown page can update before the server has even checked the
        // others. Require the new text on every card before the next save.
        let text = format!("{number} notes");
        viewer.until_all("all screens have it", |other| {
            is_current(other) && viewer.picture(other).contains(&text)
        });
    }
    let before = [asked(1), asked(2)];
    save(6);
    next(&viewer, "the last save shows", &card);
    viewer.until_all("all screens have it", |other| {
        is_current(other) && viewer.picture(other).contains("6 notes")
    });
    assert_eq!([asked(1), asked(2)], before);
}

#[test]
fn two_viewers_of_one_size_leave_the_open_page_to_the_last_selection() {
    let server = Server::default();
    server.give("/part.js", Some(part("three notes")));
    let viewer = open(&server);
    viewer.until_all("the map fills", is_current);
    server.wait_for_the_open_page();
    let other = viewer.beside();
    let initial = server.openings();
    other.select("route:/a");
    wait_until("the newly selected page listens", || {
        server.openings() > initial
    });
    server.wait_for_the_open_page();
    // Independent freshness checks fetch the HTML too. Count actual worker
    // page loads and stream connections, and verify the server's selection.
    let opened = || {
        (
            ["/", "/a"].map(|page| server.worker_requests(page)),
            server.openings(),
        )
    };
    let before = opened();
    // Each of them asks in turn, as two open windows do.
    for _ in 0..20 {
        assert_eq!(viewer.live()["shown"], "route:/a");
        assert_eq!(other.live()["shown"], "route:/a");
        thread::sleep(Duration::from_millis(100));
    }
    assert_eq!(opened(), before, "no page was opened anew");
}

#[test]
fn a_deleted_file_that_nothing_names_any_more_stops_no_screen() {
    let server = Server::default();
    let naming = |text: &str| format!("import '/gone.js';\n{}", part(text));
    server.give("/gone.js", Some("export {};".to_owned()));
    server.give("/part.js", Some(naming("three notes")));
    let viewer = open(&server);
    let before = viewer.until_all("the map fills", is_current);
    server.wait_for_the_open_page();

    // As long as it is named, the screens cannot be drawn without it.
    server.give("/gone.js", None);
    server.update("/part.js?t=1", &naming("three notes"));
    // The open page has it already.
    wait_until("the others miss the file", || {
        let cards = viewer.cards();
        OTHERS.iter().all(|other| {
            let (now, before) = (
                &cards[&format!("route:{other}")],
                &before[&format!("route:{other}")],
            );
            now.condition == "failed" && now.picture == before.picture
        })
    });

    server.give("/part.js", Some(part("four notes")));
    server.update("/part.js?t=2", &part("four notes"));
    let after = viewer.until_all("no screen needs it", is_current);
    for card in after.values() {
        assert!(viewer.picture(card).contains("four notes"));
    }
}
