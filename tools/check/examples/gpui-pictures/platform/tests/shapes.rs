//! Where a text stands, told by its shapes.
use super::{
    super::shifts::{Moved, is_another_text, is_lost, report_moved, shift_of},
    *,
};

const GREY: Color = [90; 3];
const RED: Color = [255, 59, 48];
/// The stems of a word, by place and height. They differ, so that it fits only itself.
const STEMS: &[(usize, usize)] = &[(0, 9), (3, 6), (4, 6), (8, 9), (13, 5), (15, 9)];
const OTHER: &[(usize, usize)] = &[(1, 9), (5, 5), (6, 9), (10, 6), (11, 9), (14, 4)];

/// A word of these stems whose first one starts at a place.
fn drawn([x, y]: [usize; 2], stems: &[(usize, usize)], ink: Color, ground: Color) -> Image {
    let stem = |(left, high): &(usize, usize)| ([x + left, y + 9 - high], [1, *high], ink);
    picture(
        [60, 40],
        ground,
        &stems.iter().map(stem).collect::<Vec<_>>(),
    )
}
fn at(x: usize, y: usize) -> Image {
    drawn([x, y], STEMS, BLACK, WHITE)
}
fn text() -> Frame {
    frame(18, 10, 24, 16)
}

#[test]
fn the_shift_is_how_far_ours_stands_to_the_right_of_the_hosts_and_below_it() {
    let (host, text) = (at(20, 14), text());
    let grey = |x, ground| drawn([x, 14], STEMS, GREY, ground);
    for (own, shift) in [
        (at(20, 14), None),
        (grey(20, BLUE), None),
        (at(23, 12), Some((3, -2))),
        (grey(21, WHITE), Some((1, 0))),
        (drawn([20, 14], STEMS, WHITE, WHITE), None),
        // Another text, and one further off than it is looked for.
        (
            drawn(
                [20, 14],
                &[1, 2, 5, 6, 7, 10, 11].map(|left| (left, 2)),
                BLACK,
                WHITE,
            ),
            None,
        ),
        (at(28, 14), None),
    ] {
        assert_eq!(shift_of(&own, &host, &text, 1), shift);
    }
    assert_eq!(shift_of(&host, &host, &frame(100, 100, 5, 5), 1), None);
    // Twice as far where a point has two pixels.
    assert_eq!(
        shift_of(&at(20, 25), &host, &frame(18, 10, 24, 24), 2),
        Some((0, 11))
    );
}

#[test]
fn another_word_in_the_place_of_a_text_is_told_by_its_glyphs() {
    let (host, text) = (at(20, 14), text());
    let other = drawn([20, 14], OTHER, BLACK, WHITE);
    let is_other = |own: &Image, is_given| is_another_text(own, &host, &text, 1, is_given);
    assert!(is_other(&other, false) && is_other(&other, true));
    let same = [at(20, 14), drawn([20, 14], STEMS, GREY, BLUE), at(21, 15)];
    assert!(same.iter().all(|own| !is_other(own, false)));
    // The same word in a small size: three stems have another height, and one stands a pixel
    // off. That does not speak against the text that the app gave.
    let small = &[(0, 6), (3, 9), (4, 6), (9, 9), (13, 9), (15, 9)];
    let small = drawn([20, 14], small, BLACK, WHITE);
    assert!(is_other(&small, false) && !is_other(&small, true));
    // A text that only one side draws is no other word.
    assert!(!is_other(&drawn([20, 14], STEMS, WHITE, WHITE), false));
}

#[test]
fn a_mark_that_fills_about_half_of_its_frame_is_itself_whichever_color_is_its_ground() {
    let block = || ([20, 14], [8, 9], BLACK);
    let host = picture([60, 40], WHITE, &[block()]);
    let more = picture([60, 40], WHITE, &[block(), ([20, 13], [1, 1], BLACK)]);
    for (own, y) in [(&host, 5), (&host, 6), (&more, 5)] {
        assert!(!is_another_text(own, &host, &frame(20, y, 8, 18), 1, false));
    }
}

#[test]
fn a_frame_that_holds_little_but_ink_is_read_with_the_ground_around_it() {
    let letter = |x| drawn([x, 14], &[0, 1, 2, 3].map(|left| (left, 9)), BLACK, WHITE);
    let tight = Frame {
        tight: true,
        ..frame(20, 14, 4, 9)
    };
    assert_eq!(shift_of(&letter(20), &letter(20), &tight, 1), None);
    assert_eq!(shift_of(&letter(22), &letter(20), &tight, 1), Some((2, 0)));
}

#[test]
fn a_moved_text_is_named_and_a_shift_by_one_pixel_is_counted_apart() {
    let moved = |text: &str, dx, dy| {
        [Moved {
            text: text.into(),
            dx,
            dy,
        }]
    };
    let (save, tag) = (moved("Save", 3, -2), moved("Tag", 0, 1));
    let rows: [(&str, &str, &[Moved]); 4] = [
        ("button", "light", &save),
        ("button", "dark", &save),
        ("chip", "light", &tag),
        ("error", "light", &[]),
    ];
    assert_eq!(
        report_moved(&rows, "gtk"),
        [
            "gtk button \"Save\": +3,-2 px (light, dark)",
            "2 texts moved, 1 more by one pixel"
        ]
    );
}

#[test]
fn a_text_further_off_than_it_is_looked_for_is_lost() {
    let (host, text) = (at(20, 14), text());
    // The title of a bar that stands eight pixels off the middle.
    assert!(is_lost(&at(28, 14), &host, &text, 1));
    for near in [at(20, 14), at(23, 12), drawn([21, 14], STEMS, GREY, WHITE)] {
        assert!(!is_lost(&near, &host, &text, 1));
    }
    // Nothing is told of a text beside which something stronger stands in one picture.
    let badge = |x, ink| drawn([x, 14], STEMS, ink, RED);
    assert!(!is_lost(&badge(28, WHITE), &badge(20, BLACK), &text, 1));
}
