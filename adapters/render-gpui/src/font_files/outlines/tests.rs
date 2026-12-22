use super::*;
use crate::font_files::tests::fixture;

fn rewritten(file: &str, axes: &[([u8; 4], f32)], shape: Shape) -> Vec<u8> {
    let file = fixture(file);
    let mut tables = Tables::read(&file, 0).expect("tables");
    apply(&file, &mut tables, axes, shape).expect("outlines");
    tables.write()
}

fn instance(weight: f32) -> Vec<u8> {
    rewritten("DuiTestVar.ttf", &[(*b"wght", weight)], Shape::default())
}

/// The first contour of `M`, which is the stem.
fn stem_contour(file: &[u8]) -> Contour {
    let face = Face::parse(file, 0).expect("face");
    let glyph = face.glyph_index('M').expect("M");
    let mut outline = Outline::default();
    face.outline_glyph(glyph, &mut outline);
    outline.contours.swap_remove(0)
}

fn stem(file: &[u8]) -> f32 {
    let contour = stem_contour(file);
    contour[1].0 - contour[0].0
}

#[test]
fn the_instance_has_the_outlines_of_its_axis_values() {
    let thin = instance(100.0);
    let black = instance(900.0);
    let face = Face::parse(&black, 0).expect("face");
    assert!(!face.is_variable());
    assert_eq!(face.weight().to_number(), 900);
    // The masters' stems are 70 and 345 units wide.
    assert_eq!(stem(&thin), 70.0);
    assert_eq!(stem(&black), 345.0);
    assert_eq!(stem(&instance(500.0)), 207.5_f32.round());
}

#[test]
fn a_static_font_without_a_shape_stays_as_it_is() {
    let file = fixture("DuiTestSans-Regular.ttf");
    let mut tables = Tables::read(&file, 0).expect("tables");
    let before = tables.clone();
    apply(&file, &mut tables, &[(*b"wght", 700.0)], Shape::default()).expect("static");
    assert_eq!(tables, before);
}

#[test]
fn synthetic_styles_keep_every_advance() {
    let plain = Face::parse(&fixture("DuiTestSans-Regular.ttf"), 0)
        .map(|face| {
            face.glyph_index('M')
                .and_then(|id| face.glyph_hor_advance(id))
        })
        .expect("face");
    let shape = Shape {
        slant: 0.25,
        outset: 20.0,
    };
    let bold = rewritten("DuiTestSans-Regular.ttf", &[], shape);
    let face = Face::parse(&bold, 0).expect("face");
    let advance = face
        .glyph_index('M')
        .and_then(|id| face.glyph_hor_advance(id));
    assert_eq!(advance, plain);
}

#[test]
fn a_cff_face_becomes_truetype_outlines() {
    let shape = Shape {
        slant: 0.0,
        outset: 10.0,
    };
    let bold = rewritten("DuiTestCff.otf", &[], shape);
    let face = Face::parse(&bold, 0).expect("face");
    assert!(face.tables().glyf.is_some() && face.tables().cff.is_none());
    let plain = rewritten("DuiTestCff.otf", &[], Shape::default());
    assert!(
        Face::parse(&plain, 0)
            .expect("plain")
            .tables()
            .cff
            .is_some()
    );
}
