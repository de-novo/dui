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
    wait_until("the shown page takes the save in", || {
        server.questions("/part.js?t=1") > 0
    });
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
        viewer.until_all("all screens have it", is_current);
    }
    let before = [asked(1), asked(2)];
    save(6);
    next(&viewer, "the last save shows", &card);
    viewer.until_all("all screens have it", is_current);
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
    other.select("route:/a");
    server.wait_for_the_open_page();
    let asked = || ["/", "/a"].map(|page| server.questions(page));
    let before = asked();
    // Each of them asks in turn, as two open windows do.
    for _ in 0..20 {
        viewer.cards();
        other.cards();
        thread::sleep(Duration::from_millis(100));
    }
    assert_eq!(asked(), before, "no page was opened anew");
}
