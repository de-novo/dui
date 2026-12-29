//! An element blends its completed layer once. All values below are premultiplied.
use super::{area, at, blue, color, draw, keyword, near, opacity, red};
use serde_json::json;

#[test]
fn layer_operators_cover_translucent_source_and_destination() {
    // Magenta at one half over cyan at one quarter. Opacity here is applied
    // after painting each solid, so the factors are exactly representable.
    for (mode, expected) in [
        ("source", [0.5, 0., 0.5, 0.5]),
        ("destination", [0., 0.25, 0.25, 0.25]),
        ("clear", [0.; 4]),
        ("destination-over", [0.375, 0.25, 0.625, 0.625]),
        ("source-in", [0.125, 0., 0.125, 0.125]),
        ("destination-in", [0., 0.125, 0.125, 0.125]),
        ("source-out", [0.375, 0., 0.375, 0.375]),
        ("destination-out", [0., 0.125, 0.125, 0.125]),
        ("source-atop", [0.125, 0.125, 0.25, 0.25]),
        ("destination-atop", [0.375, 0.125, 0.5, 0.5]),
        ("xor", [0.375, 0.125, 0.5, 0.5]),
        ("plus", [0.5, 0.25, 0.75, 0.75]),
        ("modulate", [0., 0., 0.125, 0.125]),
    ] {
        let frame = [0., 0., 8., 8., 0.];
        let specs = [
            (
                "group",
                None,
                frame,
                json!({"isolation":keyword("isolate")}),
            ),
            (
                "d",
                Some("group"),
                frame,
                json!({"backgroundColor":color("#00ffff"),"opacity":opacity(0.25)}),
            ),
            (
                "s",
                Some("group"),
                frame,
                json!({"backgroundColor":color("#ff00ff"),"opacity":opacity(0.5),"blendMode":keyword(mode)}),
            ),
        ];
        let out = draw(&specs, area(8., 8.), 1.);
        assert!(
            near(at(&out, 4, 4), expected),
            "{mode}: {:?}",
            at(&out, 4, 4)
        );
    }
}

#[test]
fn a_clipped_source_replaces_transparent_holes_without_erasing_other_siblings() {
    for scale in [1, 2] {
        // The Flutter scene uses Positioned siblings. A static sibling is
        // painted below the stacking context that the blend creates.
        let mut front = red();
        front["position"] = keyword("absolute");
        let specs = [
            ("page", None, [0., 0., 32., 12., 0.], blue()),
            (
                "parent",
                Some("page"),
                [2., 0., 26., 12., 0.],
                json!({"isolation":keyword("isolate")}),
            ),
            ("d", Some("parent"), [2., 0., 26., 12., 0.], red()),
            (
                "s",
                Some("parent"),
                [8., 0., 12., 12., 0.],
                json!({"blendMode":keyword("source"),
                "overflowX":keyword("clip"),"overflowY":keyword("clip")}),
            ),
            (
                "ink",
                Some("s"),
                [12., 0., 14., 12., 0.],
                json!({"backgroundColor":color("#00ff00")}),
            ),
            ("static", Some("parent"), [12., 0., 2., 12., 0.], red()),
            ("front", Some("parent"), [16., 0., 2., 12., 0.], front),
        ];
        let out = draw(&specs, area(32., 12.), scale as f32);
        let sample = |x| at(&out, x * scale, 6 * scale);
        assert_eq!(sample(6), [1., 0., 0., 1.]);
        assert_eq!(sample(10), [0., 0., 1., 1.]);
        assert_eq!(sample(13), [0., 1., 0., 1.]);
        assert_eq!(sample(14), [0., 1., 0., 1.]);
        assert_eq!(sample(17), [1., 0., 0., 1.]);
        assert_eq!(sample(22), [1., 0., 0., 1.]);
    }
}
