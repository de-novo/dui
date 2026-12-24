use super::{
    super::{
        Step,
        tests::{Blocks, Spec, scene},
    },
    *,
};
use crate::shared::{paint_tree::collect_raised, text_runs::GlyphCoverage};
use serde_json::{Value, json};

fn rect(x: f32, y: f32, width: f32, height: f32) -> Rect {
    Bounds {
        origin: point(px(x), px(y)),
        size: gpui::size(px(width), px(height)),
    }
}

/// A card of 100 x 60 with round corners of 10 that clips the child `[x, y, width, height]`.
fn card(child: [f64; 4], style: Value) -> Vec<Spec<'static>> {
    let radius = json!({"kind":"length","value":10.0,"unit":"px"});
    let [x, y, width, height] = child;
    vec![
        (
            "card",
            None,
            [0.0, 0.0, 100.0, 60.0, 0.0],
            json!({"overflow":{"kind":"keyword","value":"hidden"},
                "borderTopLeftRadius":radius,"borderTopRightRadius":radius,
                "borderBottomLeftRadius":radius,"borderBottomRightRadius":radius}),
        ),
        ("child", Some("card"), [x, y, width, height, 0.0], style),
    ]
}

fn red() -> Value {
    json!({"backgroundColor":{"kind":"color","value":"#ff0000"}})
}

/// The step that draws the child, which can stand inside the group of the card.
fn child<'s, 'a>(steps: &'s [Step<'a>]) -> Option<&'s Step<'a>> {
    steps.iter().find_map(|step| match step {
        Step::Decoration(of, _) | Step::Group(of, ..) if of.node.id == "child" => Some(step),
        Step::Group(_, _, inner) => child(inner),
        Step::Decoration(..)
        | Step::TableLines(..)
        | Step::Content(..)
        | Step::Raised(..)
        | Step::Outline(..)
        | Step::Foreground(..) => None,
    })
}

/// Runs `look` with the painter of a scene and the step of its child.
fn with_child<R>(
    specs: &[Spec<'_>],
    look: impl for<'a> FnOnce(&SharedPainter<'a>, &Step<'a>) -> R,
) -> R {
    let (context, node) = scene(specs);
    let env = crate::RenderEnv::default();
    let coverage = GlyphCoverage::default();
    let painter = SharedPainter::new(&context, &env, &coverage, 1.0);
    let steps = crate::paint_order::order(&painter, &node);
    collect_raised(&steps, &mut painter.raised.borrow_mut());
    look(&painter, child(&steps).expect("the step of the child"))
}

/// The corner squares of the child's decoration, and what is drawn over the whole card.
fn corners(specs: &[Spec<'_>]) -> (Vec<Rect>, Raster) {
    with_child(specs, |painter, step| {
        let all = rect(0.0, 0.0, 100.0, 60.0);
        let clips = painter
            .round_clips(head(step).1, all)
            .expect("a round clip");
        let area = clipped(painter, head(step).1, step_area(painter, step));
        let mut out = Raster::new(all, 1.0).expect("raster");
        painter
            .draw_corner(&mut out, step, Point::default(), &mut Blocks)
            .expect("drawn");
        (clips.touched(area, 1.0), out)
    })
}

#[test]
fn only_the_corners_whose_curve_cuts_the_child_are_drawn_apart() {
    let (all, _) = corners(&card([0.0, 0.0, 100.0, 60.0], red()));
    assert_eq!(all.len(), 4);
    // A picture at the top of a card reaches the two upper corners.
    let (top, _) = corners(&card([0.0, 0.0, 100.0, 30.0], red()));
    assert_eq!(
        top,
        [rect(0.0, 0.0, 10.0, 10.0), rect(90.0, 0.0, 10.0, 10.0)]
    );
    // 5 px inside both edges is inside a curve of 10 px, 1 px is not.
    let (inside, _) = corners(&card([5.0, 5.0, 90.0, 50.0], red()));
    assert!(inside.is_empty());
    let (near, _) = corners(&card([1.0, 1.0, 30.0, 20.0], red()));
    assert_eq!(near, [rect(0.0, 0.0, 10.0, 10.0)]);
}

#[test]
fn a_corner_holds_the_share_of_each_pixel_inside_the_curve() {
    let (_, out) = corners(&card([0.0, 0.0, 100.0, 60.0], red()));
    let alpha = |x: i32, y: i32| out.pixels[(y * out.width + x) as usize][3];
    assert_eq!(alpha(0, 0), 0.0);
    assert_eq!(alpha(9, 9), 1.0);
    // The curve crosses this pixel: the middle of the arc is 2.93 px from both edges.
    assert!((0.2..0.95).contains(&alpha(2, 3)), "{}", alpha(2, 3));
    let covered: f32 = (0..100).map(|index| alpha(index % 10, index / 10)).sum();
    // A quarter of a disc of 10 px.
    assert!((covered - 78.54).abs() < 0.5, "{covered}");
}

#[test]
fn a_child_that_mixes_with_what_is_behind_it_is_not_drawn_apart() {
    let whole = [0.0, 0.0, 100.0, 60.0];
    let alone = |style| {
        with_child(&card(whole, style), |painter, step| {
            painter.draws_alone(step)
        })
    };
    let mut mixed = red();
    mixed["blendMode"] = json!({"kind":"keyword","value":"multiply"});
    assert!(alone(red()));
    assert!(!alone(mixed));
}

#[test]
fn the_rest_covers_the_area_once_without_the_corners() {
    let area = rect(0.0, 0.0, 100.0, 60.0);
    let corners = [
        rect(0.0, 0.0, 10.0, 10.0),
        rect(90.0, 0.0, 10.0, 10.0),
        rect(80.0, 40.0, 20.0, 20.0),
    ];
    let parts = around(area, &corners);
    let extent = |rect: &Rect| f32::from(rect.size.width) * f32::from(rect.size.height);
    let sum: f32 = parts.iter().chain(&corners).map(extent).sum();
    assert_eq!(sum, 6000.0);
    for (index, part) in parts.iter().enumerate() {
        let mut others = parts[index + 1..].iter().chain(&corners);
        assert!(others.all(|other| part.intersect(other).is_empty()));
    }
    // Corners that overlap are one.
    let mut joined = Vec::new();
    add_apart(&mut joined, rect(0.0, 0.0, 10.0, 10.0));
    add_apart(&mut joined, rect(5.0, 5.0, 10.0, 10.0));
    assert_eq!(joined, [rect(0.0, 0.0, 15.0, 15.0)]);
}

#[test]
fn a_box_off_the_pixel_grid_covers_the_pixels_at_its_edges_in_part() {
    // As the thumb of a Flutter switch: 28 wide, from 13.5 to 41.5.
    let specs = card([50.0, 13.5, 28.0, 28.0], red());
    let share = |snapping| {
        let (context, mut node) = scene(&specs);
        node.children[0].pixel_snapping = snapping;
        let env = crate::RenderEnv::default();
        let coverage = GlyphCoverage::default();
        let painter = SharedPainter::new(&context, &env, &coverage, 1.0);
        let steps = crate::paint_order::order(&painter, &node);
        let step = child(&steps).expect("the step of the child");
        let mut out = Raster::new(rect(0.0, 0.0, 100.0, 60.0), 1.0).expect("raster");
        painter
            .draw_corner(&mut out, step, Point::default(), &mut Blocks)
            .expect("drawn");
        [13.5, 41.5].map(|y| out.pixels[out.pixel_at(60.0, y).expect("inside")][3])
    };
    let part = share(dui_layout::PixelSnapping::None);
    assert!(
        part.iter().all(|share| (share - 0.5).abs() < 1e-3),
        "{part:?}"
    );
    let whole = share(dui_layout::PixelSnapping::Auto);
    assert!(
        whole.iter().all(|share| share.fract().abs() < 1e-3),
        "{whole:?}"
    );
}
