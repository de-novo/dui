//! Colour glyphs, such as emoji, in the text of a group.

use super::*;
use crate::{
    paint_order::{Painted, Step},
    shared::group::Drawer,
    text_shadow::GlyphPicture,
};

/// A line of one plain block with a colour glyph of two texels right of it.
struct Flag;

impl Glyphs for Flag {
    fn line(
        &mut self,
        _: &dui_layout::TextLineFragment,
        _: &str,
        _: (f32, f32),
    ) -> Option<(LineInk, f32)> {
        // Straight-alpha BGRA: red, then half transparent blue.
        let texels = vec![0, 0, 255, 255, 255, 0, 0, 128];
        let ink = LineInk {
            mask: image::GrayImage::from_pixel(1, 1, image::Luma([255])),
            left: 0,
            top: 0,
            pictures: vec![GlyphPicture::new((1, 0), 2, texels)],
        };
        Some((ink, 0.0))
    }

    fn field(&self, _: &SharedPainter<'_>, _: &BoxNode) -> Option<SetText> {
        None
    }

    fn canvas(&self, _: &SharedPainter<'_>, _: &BoxNode, _: Rect) -> Option<(Image, Rect)> {
        None
    }
}

fn drawn(text_color: &str) -> Raster {
    let area = [0.0, 0.0, 4.0, 1.0, 0.0];
    let specs: [Spec<'_>; 3] = [
        (
            "g",
            None,
            area,
            json!({"opacity": opacity(0.5), "#lines": [["t", 0, 0, 4, 1]]}),
        ),
        (
            "s",
            Some("g"),
            area,
            json!({"#tag": "span", "display": kw("inline"), "color": color(text_color),
                "#inline": [[0, 0, 4, 1]]}),
        ),
        ("t", Some("s"), area, json!({"#text": true, "#nobox": true})),
    ];
    let (context, node) = scene(&specs);
    let env = crate::RenderEnv::default();
    let coverage = crate::shared::text_runs::GlyphCoverage::default();
    let painter = SharedPainter::new(&context, &env, &coverage, 1.0);
    let steps = crate::paint_order::order(&painter, &node);
    let [Step::Group(of @ Painted { .. }, _, inner)] = &steps[..] else {
        panic!("one group");
    };
    let drawer = Drawer {
        painter: &painter,
        shift: point(px(0.0), px(0.0)),
        page: None,
        cull: None,
        resampled: false,
    };
    let mut out = raster(4.0, 1.0);
    let group = drawer.group(&mut out, of, inner, None, &mut Flag);
    group.expect("drawn");
    out
}

#[test]
fn a_colour_glyph_keeps_its_colours_and_takes_the_opacity_of_group_and_text() {
    let row = |out: &Raster, expected: [Pixel; 4]| {
        for (x, expected) in (0..).zip(expected) {
            assert!(near(at(out, x, 0), expected), "{x}: {:?}", at(out, x, 0));
        }
    };
    row(
        &drawn("#00ff00"),
        [
            [0.0, 0.5, 0.0, 0.5],
            [0.5, 0.0, 0.0, 0.5],
            [0.0, 0.0, 0.25, 0.25],
            [0.0; 4],
        ],
    );
    row(
        &drawn("#00ff0080"),
        [
            [0.0, 0.251, 0.0, 0.251],
            [0.251, 0.0, 0.0, 0.251],
            [0.0, 0.0, 0.126, 0.126],
            [0.0; 4],
        ],
    );
}
