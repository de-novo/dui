//! Which screens a save lets wait while the map fills.

use super::{
    developer_server::{Server, is_current, next},
    routes::{OTHERS, open, part, wait_until},
};
use std::{thread, time::Duration};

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
    // The shown page can finish before the map even knows that the other pictures
    // are old. Wait for the saved version on each of them before saving again.
    let all_show = |number: usize| {
        let text = format!("{number} notes");
        let cards = viewer.until_all("all screens have it", |card| {
            is_current(card) && viewer.picture(card).contains(&text)
        });
        assert_eq!(cards.len(), 1 + OTHERS.len());
    };
    for number in 1..=5 {
        save(number);
        card = next(&viewer, "the save shows", &card);
        assert!(viewer.picture(&card).contains(&format!("{number} notes")));
        all_show(number);
    }
    let before = [asked(1), asked(2)];
    save(6);
    next(&viewer, "the last save shows", &card);
    all_show(6);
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
    let openings = server.openings();
    other.select("route:/a");
    wait_until("the selection opens a page", || {
        server.openings() > openings
    });
    // The picture on the map was current before the selection. Only the page that
    // stays open can take in this message. Wait for the map to check its script too.
    let marker = "/listening.js";
    server.update(
        marker,
        "document.querySelector('main').append('listening at ' + location.pathname);",
    );
    other.until("the selected page listens", |card| {
        is_current(card) && other.picture(card).contains("listening at /a")
    });
    wait_until("the map checks the update", || server.questions(marker) > 1);
    server.wait_for_the_open_page();
    let asked = || ["/", "/a"].map(|page| server.questions(page));
    let before = asked();
    // Each of them asks in turn, as two open windows do.
    for _ in 0..20 {
        assert_eq!(viewer.shown(), "route:/a");
        assert_eq!(other.shown(), "route:/a");
        thread::sleep(Duration::from_millis(100));
    }
    assert_eq!(asked(), before, "no page was opened anew");
    assert_eq!(
        server.openings(),
        openings + 1,
        "only the selection opened a page"
    );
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
