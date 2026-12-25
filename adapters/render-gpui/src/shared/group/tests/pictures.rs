//! Picture files inside a group.

use super::*;

/// A picture of two pixels, red and blue.
const TWO: &str = "data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='2' height='1'%3E\
    %3Cpath fill='%23f00' d='M0 0h1v1h-1z'/%3E%3Cpath fill='%2300f' d='M1 0h1v1h-1z'/%3E%3C/svg%3E";

#[test]
fn an_svg_file_is_drawn_at_the_size_of_its_box() {
    let specs = [
        (
            "g",
            None,
            [0.0, 0.0, 20.0, 10.0, 0.0],
            json!({"opacity": opacity(0.5)}),
        ),
        (
            "i",
            Some("g"),
            [0.0, 0.0, 20.0, 10.0, 0.0],
            json!({"#tag": "img", "#props": {"src": {"kind": "literal", "value": TWO}}}),
        ),
    ];
    let out = draw(&specs, area(20.0, 10.0), 2.0);
    // Its own two pixels, enlarged as a bitmap, would mix over the whole middle.
    for (x, expected) in [
        (1, [0.5, 0.0, 0.0, 0.5]),
        (18, [0.5, 0.0, 0.0, 0.5]),
        (21, [0.0, 0.0, 0.5, 0.5]),
        (38, [0.0, 0.0, 0.5, 0.5]),
    ] {
        assert!(
            near(at(&out, x, 10), expected),
            "{x}: {:?}",
            at(&out, x, 10)
        );
    }
}

/// Chrome puts a picture on whole pixels in a layer too, so its edges stay sharp.
#[test]
fn a_picture_between_two_pixels_goes_to_whole_ones() {
    let specs = [
        (
            "g",
            None,
            [0.0, 0.0, 30.0, 12.0, 0.0],
            json!({"opacity": opacity(0.5)}),
        ),
        (
            "i",
            Some("g"),
            [3.4, 1.3, 20.0, 10.0, 0.0],
            json!({"#tag": "img", "#props": {"src": {"kind": "literal", "value": TWO}}}),
        ),
    ];
    let out = draw(&specs, area(30.0, 12.0), 1.0);
    let (red, blue) = ([0.5, 0.0, 0.0, 0.5], [0.0, 0.0, 0.5, 0.5]);
    for (x, expected) in [
        (2, [0.0; 4]),
        (3, red),
        (12, red),
        (13, blue),
        (22, blue),
        (23, [0.0; 4]),
    ] {
        assert!(near(at(&out, x, 5), expected), "{x}: {:?}", at(&out, x, 5));
    }
}
