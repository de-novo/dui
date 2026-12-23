use super::*;
use crate::{LengthValue, RValue};

const SCENE: Scene = Scene {
    unit: 1.0,
    opacity: 1.0,
    window: (640.0, 320.0),
};

fn raised(height: f32, light: &str) -> Values {
    Values::from([
        (
            "elevation".to_owned(),
            RValue::Length(LengthValue::Px(height)),
        ),
        ("elevationLight".to_owned(), RValue::Keyword(light.into())),
    ])
}

fn button(radius: f32) -> Outline {
    let corner = EllipticalRadius {
        horizontal: radius,
        vertical: radius,
        ..Default::default()
    };
    Outline::Rounded(
        Bounds::new(point(px(40.0), px(40.0)), size(px(100.0), px(80.0))),
        EllipticalRadii {
            top_left: corner,
            top_right: corner,
            bottom_right: corner,
            bottom_left: corner,
        },
    )
}

/// The spot shadow of a box at (40, 40), and the box's own rect.
fn spot(height: f32, light: &str) -> Cast {
    casts(&raised(height, light), &button(20.0), SCENE)
        .pop()
        .expect("a raised box casts a spot shadow")
}

fn near(a: f32, b: f32, within: f32) {
    assert!((a - b).abs() < within, "{a} is not {b}");
}

#[test]
fn without_a_light_or_a_height_there_is_no_shadow() {
    assert!(casts(&raised(6.0, "levels"), &button(0.0), SCENE).is_empty());
    assert!(casts(&raised(0.0, "window"), &button(0.0), SCENE).is_empty());
    assert_eq!(
        casts(&raised(4.0, "overhead"), &button(0.0), SCENE).len(),
        2
    );
}

/// Desktop Compose, a 100 by 80 dp box at (40, 40) in a 640 by 320 dp window, 12 dp high:
/// the shadow is 1.8126 × 12 dp soft and moved by (−0.5214, 0.1852) × 12 dp at its middle.
#[test]
fn the_window_light_throws_the_shadow_compose_draws() {
    let cast = spot(12.0, "window");
    near(cast.outside, 1.8126 * 12.0, 0.4);
    assert_eq!(cast.inside, cast.outside);
    let middle = cast.outline.bounds().center();
    near(f32::from(middle.x) - 90.0, -0.5214 * 12.0, 0.15);
    near(f32::from(middle.y) - 80.0, 0.1852 * 12.0, 0.15);
}

/// The same box in a 1000 by 600 dp window: the light stands higher and further away.
#[test]
fn a_larger_window_has_a_higher_light() {
    let scene = Scene {
        window: (1000.0, 600.0),
        ..SCENE
    };
    let cast = casts(&raised(12.0, "window"), &button(20.0), scene)
        .pop()
        .expect("a spot shadow");
    near(cast.outside, 1.4508 * 12.0, 0.5);
    let middle = cast.outline.bounds().center();
    near(f32::from(middle.x) - 90.0, -0.7488 * 12.0, 0.2);
}

#[test]
fn the_overhead_light_moves_every_shadow_down_by_its_height() {
    let cast = spot(6.0, "overhead");
    assert_eq!(cast.outside, 8.0);
    let bounds = cast.outline.bounds();
    assert_eq!(bounds.origin, point(px(40.0), px(46.0)));
    assert_eq!(bounds.size, size(px(100.0), px(80.0)));
}

/// Skia's published `ShadowUtils` drew these strengths left of a sharp-edged box: the band
/// of a 16 dp high one starts 8 dp outside its edge and ends 1 dp inside it.
#[test]
fn an_ambient_shadow_fades_as_measured() {
    let casts = casts(&raised(16.0, "window"), &button(0.0), SCENE);
    let ambient = casts.first().expect("an ambient shadow");
    assert_eq!((ambient.outside, ambient.inside), (8.0, 1.0));
    for (distance, measured) in [
        (7.5, 0.01),
        (5.5, 0.108),
        (3.5, 0.352),
        (1.5, 0.699),
        (-0.5, 0.975),
    ] {
        near(ambient.strength(40.0 - distance, 80.0), measured, 0.02);
    }
}

#[test]
fn the_middle_of_a_corner_is_lighter_than_the_middle_of_an_edge() {
    // On the outline of a sharp corner the share is measured from the inner corner point.
    let edge = corner_share((0.0, 40.0), 0.0, (10.0, 10.0));
    let corner = corner_share((0.0, 0.0), 0.0, (10.0, 10.0));
    near(edge, 0.5, 1e-6);
    near(corner, 1.0 - 2.0f32.sqrt() / (1.0 + 2.0f32.sqrt()), 1e-5);
    // A corner rounder than the band keeps the distance to its circle.
    let round = corner_share((0.0, 0.0), 20.0, (10.0, 10.0));
    near(round, (10.0 - 20.0 * (2.0f32.sqrt() - 1.0)) / 20.0, 1e-5);
}

#[test]
fn a_polygon_casts_the_shadow_of_the_same_rounded_box_along_its_edges() {
    let square = Outline::Polygon(vec![
        (40.0, 40.0),
        (140.0, 40.0),
        (140.0, 120.0),
        (40.0, 120.0),
    ]);
    let values = raised(12.0, "overhead");
    let boxed = casts(&values, &button(0.0), SCENE);
    let polygon = casts(&values, &square, SCENE);
    for (boxed, polygon) in boxed.iter().zip(&polygon) {
        for x in [28.0, 35.0, 39.5, 44.0] {
            near(boxed.strength(x, 85.0), polygon.strength(x, 85.0), 1e-4);
        }
    }
}

#[test]
fn the_colors_and_the_opacity_of_the_box_scale_the_shadow() {
    let mut values = raised(6.0, "window");
    values.insert("elevationSpotColor".into(), RValue::Color(0xff000080));
    let scene = Scene {
        opacity: 0.5,
        ..SCENE
    };
    let casts = casts(&values, &button(0.0), scene);
    let [ambient, spot] = casts.as_slice() else {
        panic!("two shadows");
    };
    near(ambient.color[3], 0.039 * 0.5, 1e-5);
    assert_eq!(spot.color[0], 1.0);
    near(spot.color[3], 0.19 * 0.5 * 128.0 / 255.0, 1e-5);
}

#[test]
fn a_sheet_leaves_the_part_under_a_moved_box_empty() {
    let outline = button(0.0);
    let casts = casts(&raised(8.0, "overhead"), &outline, SCENE);
    let sheet = sheet(&casts, &outline, (1.0, true)).expect("a sheet");
    let at =
        |x: i32, y: i32| sheet.pixels[((y - sheet.top) * sheet.width + x - sheet.left) as usize][3];
    assert_eq!(at(90, 80), 0.0);
    assert!(at(90, 122) > 0.15);
}

/// Android, a clear box of 100 by 80 dp with an opaque or a see-through outline: the band goes
/// on under the box to its inner edge, and beyond that nothing or the full strength is drawn.
#[test]
fn the_shadow_goes_on_under_a_see_through_box() {
    let under = |part: &str| {
        let mut values = raised(6.0, "window");
        values.insert(
            "elevationUnderBox".to_owned(),
            RValue::Keyword(part.to_owned()),
        );
        let mut all = casts(&values, &button(20.0), SCENE);
        all.pop().expect("a raised box casts a spot shadow")
    };
    let (band, whole) = (under("band"), under("whole"));
    let rect = band.outline.bounds();
    let (left, middle) = (f32::from(rect.left()), f32::from(rect.center().y));
    let at = |cast: &Cast, inside: f32| cast.strength(left + inside, middle);
    let near_edge = band.inside * 0.5;
    assert!(at(&band, near_edge) > 0.0);
    near(at(&band, near_edge), at(&whole, near_edge), 1e-6);
    let beyond = band.inside + 1.0;
    assert_eq!(at(&band, beyond), 0.0);
    near(at(&whole, beyond), falloff(1.0), 1e-6);
}
