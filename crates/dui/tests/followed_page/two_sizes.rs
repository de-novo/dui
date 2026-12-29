//! Two windows of different sizes over one server, as a phone and a desktop side by side.

use super::{
    developer_server::{Card, Server, Viewer, is_current},
    routes::{OTHERS, open_with, part, wait_until},
};
use std::collections::BTreeMap;

const PART: &str = "/part.js";
const WIDTHS: [u32; 2] = [390, 1440];
/// The server can ask for the whole page again.
const MAIN: &str = "new EventSource('/events').onmessage = ({ data }) => {
  if (data === 'reload') location.reload(); else import(data).catch(() => {});
};
await import('/part.js');";

/// What each window shows. They ask in turn, as two open windows do.
fn both(windows: &[Viewer; 2]) -> [BTreeMap<String, Card>; 2] {
    [0, 1].map(|at| windows[at].cards_at(WIDTHS[at]))
}

fn until_both(windows: &[Viewer; 2], what: &str, wanted: impl Fn(&Viewer, &Card) -> bool) {
    wait_until(what, || {
        let cards = both(windows);
        let mut each = windows.iter().zip(&cards);
        each.all(|(window, cards)| cards.values().all(|card| wanted(window, card)))
    });
}

#[test]
fn two_sizes_keep_their_pictures_over_a_save_a_mistake_and_a_reload() {
    let server = Server::default();
    server.give(PART, Some(part("three notes")));
    let first = open_with(&server, MAIN);
    let windows = [first.beside(), first];
    let shows = |text: &'static str| {
        move |window: &Viewer, card: &Card| is_current(card) && window.picture(card).contains(text)
    };
    until_both(&windows, "both maps fill", shows("three notes"));
    server.wait_for_the_open_page();

    // A question of one window leaves the pictures of the other.
    let before = both(&windows);
    assert_eq!(before[0].len(), 1 + OTHERS.len());
    let loads = server.worker_requests(PART);
    for _ in 0..10 {
        assert_eq!(both(&windows), before);
    }
    assert_eq!(server.worker_requests(PART), loads, "nothing loads again");
    for (cards, others) in [(&before[0], &before[1]), (&before[1], &before[0])] {
        for card in cards.values() {
            let same = others.values().any(|other| other.picture == card.picture);
            assert!(!same, "each size has pictures of its own");
        }
    }

    // The shown screen of each goes first: no other one loads before both have the save.
    server.hold(&OTHERS);
    server.give(PART, Some(part("four notes")));
    server.update("/part.js?t=1", &part("four notes"));
    wait_until("both shown screens have the save", || {
        let cards = both(&windows);
        let mut each = windows.iter().zip(&cards);
        each.all(|(window, cards)| shows("four notes")(window, &cards["route:/"]))
    });
    for other in OTHERS {
        server.release(other);
    }
    until_both(&windows, "both maps have the save", shows("four notes"));

    // A mistake leaves the last picture, and says so in both.
    let good = both(&windows);
    server.give(PART, None);
    server.give("/part.js?t=1", None);
    server.tell("reload");
    until_both(&windows, "both name the mistake", |_, card| {
        card.condition == "failed"
    });
    for (now, good) in both(&windows).iter().zip(&good) {
        for (name, card) in now {
            assert_eq!(card.picture, good[name].picture, "{name}");
        }
    }
    server.give(PART, Some(part("five notes")));
    server.give("/part.js?t=1", Some(part("five notes")));
    until_both(&windows, "both have the repair", shows("five notes"));
    server.wait_for_the_open_page();

    // Until its page is there again, the old picture of a shown screen is not called current. The
    // others are compared with the new answers as soon as the server gives them.
    server.hold(&["/"]);
    server.give(PART, Some(part("six notes")));
    server.tell("reload");
    wait_until("both shown screens say that they are old", || {
        both(&windows)
            .iter()
            .all(|cards| !is_current(&cards["route:/"]))
    });
    server.release("/");
    until_both(&windows, "both have the reloaded page", shows("six notes"));
}
