//! Picture files inside a group.

use super::*;

#[test]
fn an_svg_file_is_drawn_at_the_size_of_its_box() {
    let svg = "data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='2' height='1'%3E\
        %3Cpath fill='%23f00' d='M0 0h1v1h-1z'/%3E%3Cpath fill='%2300f' d='M1 0h1v1h-1z'/%3E%3C/svg%3E";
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
            json!({"#tag": "img", "#props": {"src": {"kind": "literal", "value": svg}}}),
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
