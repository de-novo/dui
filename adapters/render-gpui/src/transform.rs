//! Paint-time transforms (CSS Transforms 1 and 2) in the GPUI painter.
//!
//! `dui-layout` gives every transformed box its matrix ([`BoxTransform`]); GPUI 0.3 has no
//! transform for a subtree, so the painter applies it in one of two exact ways:
//!
//! - A translation, or a translation with one positive scale for both axes, moves and
//!   scales the subtree's coordinates before painting. Every primitive then stays a
//!   native, sharp GPUI primitive.
//! - Any other matrix (rotation, skew, unequal scales, mirroring, 3D and perspective) is
//!   kept as the current *warp* while the subtree paints in its own coordinates. Filled
//!   shapes become GPUI paths whose points are mapped through the warp, so their edges
//!   stay exact vectors. Images, glyph runs and blurred shadows are sprites GPUI cannot
//!   turn, so [`crate::warp_raster`] resamples them into a bounded device-resolution image
//!   of the transformed area. Overflow clips under a warp become convex clip polygons that
//!   cut filled shapes and rasters exactly.
//!
//! A plane that reaches behind the viewer is cut in front of them before the perspective
//! divide, so the part in front still shows.
//!
//! Stroked paths (dotted, dashed and wavy text decorations) keep GPUI's uniform stroke
//! width under a warp, which is exact for rotations and equal scales, and clip only to the
//! bounds of a rotated clip; the analysis reports the other cases.

use crate::warp_raster;
use dui_layout::BoxNode;
use dui_layout::transform::{self as t, BoxTransform, Homography, Matrix4};
use gpui::{App, Bounds, Corners, Hsla, Pixels, Point, Window, point, px};
use std::cell::RefCell;

mod clip_polygons;
mod cut_edges;
mod planes;
mod warp_maths;
mod warped_images;
mod warped_shadows;
mod warped_text;
use clip_polygons::{circular, fill_contours, holds, onto_plane, rectangle};
pub(crate) use clip_polygons::{clip, local_mask, points, polygons, rounded_polygon, with_mask};
use planes::pass_clip;
pub(crate) use planes::{
    depth_order, enter_plane, front_to_back, holds_planes, in_plane, with_plane,
};
use warp_maths::{
    accumulate, along_axes, changes_nothing, local_rect, only_moves, planar, similarity, tangent,
    turned_away,
};
pub(crate) use warp_maths::{flat_plane, similar};
use warped_images::{Key, paint_warped};
pub(crate) use warped_images::{image, raster_image, tile};
pub(crate) use warped_shadows::shadow;
pub(crate) use warped_text::line;

/// A convex clip polygon and the plane of the box that made it. A box inside a shared 3D
/// context lies on another plane, and its own step can be edge-on to its parent, so the
/// polygon is carried with its plane and not through the steps between them.
#[derive(Clone)]
struct Clip {
    plane: Homography,
    polygon: Vec<(f64, f64)>,
}

#[derive(Clone)]
struct Warp {
    depth: Matrix4,
    plane: Homography,
    /// The logical screen rectangle that can receive paint.
    screen: warp_raster::Rect,
    clips: Vec<Clip>,
    /// The clip polygons in the coordinates of the subtree being painted.
    local_clips: Vec<Vec<(f64, f64)>>,
    /// Whether this plane shows. Planes inside one that does not can still show.
    visible: bool,
    /// The box shows its back and hides it.
    turned_away: bool,
    /// The corner, before every transform, of the last box around that was put on whole pixels
    /// ([`onto_pixels`]).
    corner: (f64, f64),
}

thread_local! {
    static WARP: RefCell<Option<Warp>> = const { RefCell::new(None) };
}

fn current() -> Option<Warp> {
    WARP.with(|warp| warp.borrow().clone())
}

fn with_warp<R>(warp: Option<Warp>, paint: impl FnOnce() -> R) -> R {
    let previous = WARP.with(|state| state.replace(warp));
    let result = paint();
    WARP.with(|state| state.replace(previous));
    result
}

/// Whether an element forms a stacking context because of its transform, perspective,
/// `preserve-3d` or motion path (CSS Transforms 1 §2, CSS Transforms 2 §§5, 7, 8, CSS
/// Motion Path 1 §2.1). `none` values form none.
pub(crate) fn forms_stacking_context(
    values: &std::collections::BTreeMap<String, crate::RValue>,
) -> bool {
    let keyword = |name: &str| match values.get(name) {
        Some(crate::RValue::Keyword(value)) => Some(value.as_str()),
        _ => None,
    };
    let perspective = values.contains_key("perspectiveDistance")
        && keyword("perspectiveDistance") != Some("none");
    has_own(values) || perspective || keyword("transformDepthMode") == Some("shared")
}

/// The transform list of an element, as the model writes it.
pub(crate) fn operations(
    values: &std::collections::BTreeMap<String, crate::RValue>,
) -> &[serde_json::Value] {
    match values.get("transform") {
        Some(crate::RValue::Transforms(value)) => value
            .get("operations")
            .and_then(serde_json::Value::as_array)
            .map_or(&[], Vec::as_slice),
        _ => &[],
    }
}

/// Whether an element has a transform of its own: a transform list or a motion path.
pub(crate) fn has_own(values: &std::collections::BTreeMap<String, crate::RValue>) -> bool {
    !operations(values).is_empty()
        || match values.get("offsetPath") {
            Some(crate::RValue::Keyword(value)) => value != "none",
            Some(_) => true,
            None => false,
        }
}

/// A warp that only moves what is painted by `(x, y)` and scales it: it keeps its axes on the
/// screen. A height becomes `k` times as large and a width `k * stretch` times.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Upright {
    pub(crate) k: f64,
    pub(crate) stretch: f64,
    pub(crate) x: f64,
    pub(crate) y: f64,
    /// The local rectangle that cuts the painted area, when one does.
    pub(crate) clip: Option<Bounds<Pixels>>,
}

/// The current warp when it is [`Upright`] and `area` is cut by nothing but rectangles.
pub(crate) fn upright(area: Bounds<Pixels>) -> Option<Upright> {
    let warp = current().filter(|warp| warp.visible)?;
    let (across, k, x, y) = along_axes(&warp.plane)?;
    let corners = warp_raster::corners(local_rect(area));
    let mut clip: Option<Bounds<Pixels>> = None;
    for polygon in &warp.local_clips {
        if !corners.iter().all(|&corner| holds(polygon, corner)) {
            let cut = rectangle(polygon)?;
            clip = Some(clip.map_or(cut, |clip| clip.intersect(&cut)));
        }
    }
    // Rounding noise is no stretch.
    let stretch = Some(across / k)
        .filter(|stretch| (stretch - 1.0).abs() > 1e-9)
        .unwrap_or(1.0);
    Some(Upright {
        k,
        stretch,
        x,
        y,
        clip,
    })
}

/// Runs `paint`, whose coordinates are those of the screen, outside the warp.
pub(crate) fn on_screen<R>(paint: impl FnOnce() -> R) -> R {
    with_warp(None, paint)
}

/// Whether paint is currently mapped through a warp.
pub(crate) fn active() -> bool {
    WARP.with(|warp| warp.borrow().is_some())
}

/// The factor a warp stretches local lengths by near `rect`, at least one. Rasters made
/// before painting (SVG drawings) use it to keep their resolution. It stops where such a
/// raster would pass the largest size one may have.
pub(crate) fn raster_stretch(rect: Bounds<Pixels>) -> f32 {
    current().map_or(1.0, |warp| {
        let local = local_rect(rect);
        // An SVG drawing has two pixels per unit.
        let most = f64::from(warp_raster::MAX_DIMENSION) / 2.0 / local.2.max(local.3).max(1.0);
        warp_raster::stretch(&warp.plane, local, warp.screen)
            .min(most)
            .max(1.0) as f32
    })
}

/// A transform that only moves and scales: the factor and the place of the origin.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Moved {
    pub(crate) scale: f64,
    pub(crate) x: f64,
    pub(crate) y: f64,
}

impl Moved {
    /// A box and its subtree where this moves them, without the transform.
    pub(crate) fn boxes(&self, node: &BoxNode) -> BoxNode {
        let mut moved = node.clone();
        moved.transform = None;
        let origin = point(px(self.x as f32), px(self.y as f32));
        crate::shared::project(&mut moved, origin, self.scale);
        moved
    }
}

/// Whose transform it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Owner {
    /// Only the perspective or the 3D context of the parent acts on the box.
    Around,
    /// The box has a transform of its own.
    Box,
    /// The box has a transform of its own and stands in a web page.
    WebBox,
}

/// How far a browser moves a box of a web page before it applies its transform: to the nearest
/// whole pixel, counted from the last box around it that was moved so. The origin of the
/// transform goes with it, and so does all that is inside. A transform that only moves the box
/// leaves it at its part of a pixel. Measured in Chrome 161 with scales and rotations of boxes
/// and drawings at five parts of a pixel, and with one such box inside another.
fn onto_pixels(
    corner: (f64, f64),
    node: &BoxNode,
    transform: &BoxTransform,
    owner: Owner,
    device: f64,
) -> Option<(f64, f64)> {
    let applies = owner == Owner::WebBox
        && device > 0.0
        && !transform.shares_depth
        && !only_moves(&transform.local);
    applies.then(|| {
        let step = |at: f64| (at * device + 0.5).floor() / device - at;
        (step(node.x - corner.0), step(node.y - corner.1))
    })
}

/// How a transformed box is painted.
enum Way {
    /// The transform changes nothing, so the box is painted where it is.
    InPlace,
    /// The coordinates move and scale.
    Moved(Moved),
    Warped(Box<Warp>),
    /// Neither the box nor anything inside it shows.
    Hidden,
}

/// `scale` is that of the painter and `device` the pixels to a point of the window.
fn way(
    outer: Option<&Warp>,
    node: &BoxNode,
    transform: &BoxTransform,
    owner: Owner,
    (scale, device): (f64, f64),
    screen: warp_raster::Rect,
) -> Way {
    let base = outer.map_or(t::IDENTITY, |warp| warp.depth);
    let own = owner != Owner::Around;
    let around = outer.map_or((0.0, 0.0), |warp| warp.corner);
    let moved = onto_pixels(around, node, transform, owner, device);
    let corner = if moved.is_some() {
        (node.x, node.y)
    } else {
        around
    };
    let total = accumulate(&base, node, transform, scale, moved.unwrap_or_default());
    let plane = t::plane(&total);
    let holds_planes = holds_planes(node);
    let turned_away = turned_away(transform, own, outer.is_some_and(|warp| warp.turned_away));
    let mut clips = outer.map_or_else(Vec::new, |warp| warp.clips.clone());
    clips.extend(pass_clip(node, scale));
    // Moved coordinates keep GPUI's sharp primitives, which cover whole pixels; Chrome
    // antialiases what a transform scales or moves by part of a pixel, as the warp does.
    let whole = |value: f64| (value - value.round()).abs() <= 1e-6;
    if let Some((k, x, y)) = similarity(&plane)
        && (planar(&total) || !holds_planes)
        && clips.is_empty()
        && !turned_away
        && whole(x)
        && whole(y)
        && (k - 1.0).abs() <= 1e-9
    {
        if outer.is_none() && !holds_planes && changes_nothing(&transform.local) {
            return Way::InPlace;
        }
        return Way::Moved(Moved { scale: k, x, y });
    }
    // A plane seen edge-on has no inverse and paints nothing.
    let local_clips = warp_raster::invert(&plane)
        .filter(|_| !turned_away)
        .and_then(|inverse| {
            clips
                .iter()
                .map(|clip| onto_plane(clip, &inverse, screen))
                .collect::<Option<Vec<_>>>()
        });
    let visible = local_clips.is_some();
    if !visible && !holds_planes {
        return Way::Hidden;
    }
    Way::Warped(Box::new(Warp {
        depth: total,
        plane,
        screen,
        clips,
        local_clips: local_clips.unwrap_or_default(),
        visible,
        turned_away,
        corner,
    }))
}

/// Paint a transformed box. `paint` paints the box and its subtree, untransformed: where it is
/// told to move them, or else in their own coordinates.
pub(crate) fn paint(
    node: &BoxNode,
    transform: &BoxTransform,
    owner: Owner,
    scale: f32,
    window: &mut Window,
    cx: &mut App,
    paint: impl FnOnce(Option<Moved>, &mut Window, &mut App),
) {
    let screen = mask_rect(window);
    match way(
        current().as_ref(),
        node,
        transform,
        owner,
        (f64::from(scale), f64::from(window.scale_factor())),
        screen,
    ) {
        Way::Hidden => {}
        // Pages write such transforms on box after box. A copy of all that each one holds would
        // take the time that a frame has for painting.
        Way::InPlace => with_warp(None, || paint(None, window, cx)),
        // Descendant transforms conjugate by the new painter scale when they paint.
        Way::Moved(to) => with_warp(None, || paint(Some(to), window, cx)),
        Way::Warped(warp) => with_warp(Some(*warp), || paint(None, window, cx)),
    }
}

/// A screen point on its way down a box tree, for hit tests.
#[derive(Clone, Copy)]
pub(crate) struct Pointer {
    at: (f64, f64),
    depth: Matrix4,
    turned_away: bool,
}

impl Pointer {
    pub fn new(at: Point<Pixels>) -> Self {
        Self {
            at: (f64::from(f32::from(at.x)), f64::from(f32::from(at.y))),
            depth: t::IDENTITY,
            turned_away: false,
        }
    }

    /// The pointer inside a box; `own` is whether it has a transform of its own. `None` when neither the box nor a
    /// plane inside it can be hit.
    pub fn enter(mut self, node: &BoxNode, own: bool) -> Option<Self> {
        let Some(transform) = &node.transform else {
            return Some(self);
        };
        self.depth = accumulate(&self.depth, node, transform, 1.0, (0.0, 0.0));
        self.turned_away = turned_away(transform, own, self.turned_away);
        (holds_planes(node) || self.local().is_some()).then_some(self)
    }

    /// The pointer over content that is scrolled `offset` to the left.
    pub fn scrolled(mut self, offset: f64) -> Self {
        self.depth = t::multiply(&self.depth, &t::translation(-offset, 0.0, 0.0));
        self
    }

    /// The point under the pointer in the coordinates of the current box, `None` when its
    /// plane does not show there.
    pub fn local(&self) -> Option<Point<Pixels>> {
        self.local_at(self.at)
            .map(|(x, y)| point(px(x as f32), px(y as f32)))
    }

    /// The local horizontal part of a horizontal move of the pointer.
    pub fn local_delta(&self, delta: f64) -> Option<f64> {
        let from = self.local_at(self.at)?;
        let to = self.local_at((self.at.0 + delta, self.at.1))?;
        Some(to.0 - from.0)
    }

    fn local_at(&self, (x, y): (f64, f64)) -> Option<(f64, f64)> {
        if self.turned_away {
            return None;
        }
        let inverse = warp_raster::invert(&t::plane(&self.depth))?;
        t::map_point(&inverse, x, y)
    }
}

fn mask_rect(window: &Window) -> warp_raster::Rect {
    local_rect(crate::pen::window_mask(window))
}

// ---------------------------------------------------------------- primitives

/// A solid rectangle with circular corner radii.
pub(crate) fn fill_rect(
    window: &mut Window,
    rect: Bounds<Pixels>,
    radii: Corners<Pixels>,
    color: Hsla,
) {
    match current() {
        None => {
            let mut quad = gpui::fill(rect, color);
            quad.corner_radii = radii;
            crate::pen::quad(window, quad);
        }
        Some(warp) => fill_contours(
            window,
            &warp,
            &[rounded_polygon(local_rect(rect), circular(radii))],
            color,
        ),
    }
}

/// A quad with a solid fill and a solid border of one color. Under a warp the border is
/// drawn solid even when the quad asks for dashes.
pub(crate) fn paint_quad(window: &mut Window, quad: gpui::PaintQuad, fill: Option<Hsla>) {
    let Some(warp) = current() else {
        crate::pen::quad(window, quad);
        return;
    };
    let rect = local_rect(quad.bounds);
    let outer = rounded_polygon(rect, circular(quad.corner_radii));
    if let Some(color) = fill {
        fill_contours(window, &warp, std::slice::from_ref(&outer), color);
    }
    let w = quad.border_widths;
    let (l, tp, r, b) = (
        f64::from(f32::from(w.left)),
        f64::from(f32::from(w.top)),
        f64::from(f32::from(w.right)),
        f64::from(f32::from(w.bottom)),
    );
    if quad.border_color.a > 0.0 && (l > 0.0 || tp > 0.0 || r > 0.0 || b > 0.0) {
        let radii = circular(quad.corner_radii);
        let inner = rounded_polygon(
            (
                rect.0 + l,
                rect.1 + tp,
                (rect.2 - l - r).max(0.0),
                (rect.3 - tp - b).max(0.0),
            ),
            [
                ((radii[0].0 - l).max(0.0), (radii[0].1 - tp).max(0.0)),
                ((radii[1].0 - r).max(0.0), (radii[1].1 - tp).max(0.0)),
                ((radii[2].0 - r).max(0.0), (radii[2].1 - b).max(0.0)),
                ((radii[3].0 - l).max(0.0), (radii[3].1 - b).max(0.0)),
            ],
        );
        fill_contours(window, &warp, &[outer, inner], quad.border_color);
    }
}

// ---------------------------------------------------------------- paths

/// Build a GPUI path under the current warp. An affine warp transforms the path's points
/// before GPUI strokes it, and scales a stroke's width by the warp's area factor, which is
/// exact for rotations and equal scales. GPUI cannot map a path through a perspective
/// projection, so a projected path uses the projection's affine map at the center of
/// `area`; the analysis reports those strokes.
pub(crate) fn path(
    mut builder: crate::pen::PathBuilder,
    area: Bounds<Pixels>,
) -> Option<crate::pen::Path> {
    let Some(warp) = current() else {
        return builder.build();
    };
    if !warp.visible {
        return None;
    }
    let [a, b, c, d, e, f] = match t::affine(&warp.plane) {
        Some(affine) => affine,
        None => {
            // The centre of the part that shows; the rest can be behind the viewer.
            let corners = warp_raster::corners(local_rect(area));
            let shown = warp_raster::seen(&warp.plane, &corners, warp.screen);
            let (left, top, right, bottom) = warp_raster::bounds_of(&shown)?;
            tangent(&warp.plane, ((left + right) / 2.0, (top + bottom) / 2.0))?
        }
    };
    if let gpui::PathStyle::Stroke(options) = &mut builder.style {
        options.line_width *= (a * d - b * c).abs().sqrt() as f32;
    }
    builder.transform(gpui::Transform::new(
        a as f32, b as f32, c as f32, d as f32, e as f32, f as f32,
    ));
    builder.build()
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_moved_and_scaled_warp_is_upright_unless_a_slanted_clip_cuts_it() {
        use super::{Clip, Upright, Warp, upright, with_warp};
        use dui_layout::transform::IDENTITY;
        let area = |x: f32, width: f32| gpui::Bounds {
            origin: gpui::point(gpui::px(x), gpui::px(0.0)),
            size: gpui::size(gpui::px(width), gpui::px(4.0)),
        };
        let warp = |plane, clip: Vec<(f64, f64)>| Warp {
            depth: IDENTITY,
            plane,
            screen: (0.0, 0.0, 100.0, 100.0),
            clips: Vec::<Clip>::new(),
            local_clips: vec![clip],
            visible: true,
            turned_away: false,
            corner: (0.0, 0.0),
        };
        let moved = [[3.0, 0.0, 10.3], [0.0, 1.5, 5.0], [0.0, 0.0, 1.0]];
        let square = vec![(0.0, 0.0), (8.0, 0.0), (8.0, 4.0), (0.0, 4.0)];
        let expected = Upright {
            k: 1.5,
            stretch: 2.0,
            x: 10.3,
            y: 5.0,
            clip: None,
        };
        with_warp(Some(warp(moved, square)), || {
            assert_eq!(upright(area(1.0, 4.0)), Some(expected));
            let clip = Some(area(0.0, 8.0));
            assert_eq!(upright(area(5.0, 9.0)), Some(Upright { clip, ..expected }));
        });
        let slanted = vec![(4.0, 0.0), (8.0, 4.0), (4.0, 8.0), (0.0, 4.0)];
        with_warp(Some(warp(moved, slanted)), || {
            assert_eq!(upright(area(0.0, 4.0)), None);
        });
        let turned = [[0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]];
        with_warp(
            Some(warp(turned, vec![(0.0, 0.0), (9.0, 0.0), (0.0, 9.0)])),
            || {
                assert_eq!(upright(area(0.0, 1.0)), None);
            },
        );
    }

    #[test]
    fn a_plane_pass_goes_through_the_path_and_skips_other_planes() {
        let tree: BoxNode = serde_json::from_value(serde_json::json!({
            "id": "root", "kind": "element", "x": 0, "y": 0, "width": 100, "height": 100,
            "transform": {"local": t::IDENTITY, "page": t::plane(&t::IDENTITY),
                "pageDepth": t::IDENTITY, "depthOrder": ["deep", "root", "near"]},
            "children": [
                {"id": "near", "kind": "element", "x": 0, "y": 0, "width": 10, "height": 10,
                 "children": [{"id": "deep", "kind": "element", "x": 0, "y": 0,
                     "width": 5, "height": 5}]},
                {"id": "flat", "kind": "element", "x": 0, "y": 0, "width": 10, "height": 10}
            ]
        }))
        .expect("tree");
        let order = depth_order(&tree).expect("order").to_vec();
        fn painted(node: &BoxNode, out: &mut Vec<(String, bool)>) {
            enter_plane(node, |through| {
                if in_plane() {
                    out.push((node.id.clone(), through));
                }
                for child in &node.children {
                    painted(child, out);
                }
            });
        }
        let pass = |target: &str| {
            let mut out = Vec::new();
            let index = order.iter().position(|id| id == target).expect("plane");
            with_plane(&tree, &order, index, || {
                // The root is not painted again while its own passes run.
                assert!(depth_order(&tree).is_none());
                painted(&tree, &mut out);
            });
            out
        };
        assert_eq!(pass("deep"), [("deep".to_owned(), false)]);
        assert_eq!(pass("near"), [("near".to_owned(), false)]);
        // Content of the root that is no plane of its own is painted with the root.
        assert_eq!(
            pass("root"),
            [("root".to_owned(), false), ("flat".to_owned(), false)]
        );
        assert!(depth_order(&tree).is_some());
    }

    #[test]
    fn a_cut_plane_paints_each_pass_inside_its_part_of_the_page() {
        // Chrome draws two crossing planes on either side of the line where they meet;
        // layout gives the passes of the cut plane their page parts.
        let tree: BoxNode = serde_json::from_value(serde_json::json!({
            "id": "root", "kind": "element", "x": 0, "y": 0, "width": 100, "height": 100,
            "transform": {"local": t::IDENTITY, "page": t::plane(&t::IDENTITY),
                "pageDepth": t::IDENTITY, "depthOrder": ["near", "root", "near"],
                "depthClips": [[[50, 0], [100, 0], [100, 100], [50, 100]], [],
                    [[0, 0], [50, 0], [50, 100], [0, 100]]]},
            "children": [{"id": "near", "kind": "element", "x": 0, "y": 0, "width": 100,
                "height": 100}]
        }))
        .expect("tree");
        let order = depth_order(&tree).expect("order").to_vec();
        let clip = |index| {
            let mut out = None;
            with_plane(&tree, &order, index, || {
                out = pass_clip(&tree, 2.0).map(|clip| clip.polygon);
            });
            out
        };
        assert_eq!(
            clip(0),
            Some(vec![
                (100.0, 0.0),
                (200.0, 0.0),
                (200.0, 200.0),
                (100.0, 200.0)
            ])
        );
        assert_eq!(clip(1), None);
        assert_eq!(clip(2).map(|polygon| polygon[1]), Some((100.0, 0.0)));
        assert!(pass_clip(&tree, 1.0).is_none());
    }

    #[test]
    fn transforms_perspective_preserve_3d_and_motion_paths_form_stacking_contexts() {
        use crate::RValue;
        let values = |entries: &[(&str, RValue)]| {
            entries
                .iter()
                .map(|(name, value)| ((*name).to_owned(), value.clone()))
                .collect::<std::collections::BTreeMap<_, _>>()
        };
        let keyword = |value: &str| RValue::Keyword(value.into());
        let ops = |list: serde_json::Value| {
            RValue::Transforms(serde_json::json!({"kind": "transforms", "operations": list}))
        };
        assert!(!forms_stacking_context(&values(&[])));
        assert!(!forms_stacking_context(&values(&[(
            "transform",
            ops(serde_json::json!([]))
        )])));
        assert!(forms_stacking_context(&values(&[(
            "transform",
            ops(serde_json::json!([{"rotate":{"degrees":1}}]))
        )])));
        assert!(!forms_stacking_context(&values(&[(
            "perspectiveDistance",
            keyword("none")
        )])));
        assert!(forms_stacking_context(&values(&[(
            "perspectiveDistance",
            RValue::Length(crate::LengthValue::Px(100.0))
        )])));
        assert!(forms_stacking_context(&values(&[(
            "transformDepthMode",
            keyword("shared")
        )])));
        assert!(!forms_stacking_context(&values(&[(
            "transformDepthMode",
            keyword("flat")
        )])));
        assert!(forms_stacking_context(&values(&[(
            "offsetPath",
            RValue::Transforms(serde_json::json!({"kind":"clipShape","clips":[]}))
        )])));
        assert!(!forms_stacking_context(&values(&[(
            "offsetPath",
            keyword("none")
        )])));
    }

    use super::clip_polygons::{area, clip_polygon, clipped, convex_hull, mapped, visible_bounds};
    use super::warp_maths::scaled;
    use super::warped_images::Key;
    use super::*;
    use crate::warp_raster::Region;
    use serde_json::json;

    const WINDOW: warp_raster::Rect = (0.0, 0.0, 400.0, 400.0);

    fn turn_y(degrees: f64) -> Matrix4 {
        let (sin, cos) = degrees.to_radians().sin_cos();
        let mut m = t::IDENTITY;
        (m[0][0], m[0][2], m[2][0], m[2][2]) = (cos, sin, -sin, cos);
        m
    }

    fn turn(degrees: f64) -> Matrix4 {
        let (sin, cos) = degrees.to_radians().sin_cos();
        let mut m = t::IDENTITY;
        (m[0][0], m[0][1], m[1][0], m[1][1]) = (cos, -sin, sin, cos);
        m
    }

    /// A box with `matrix` around its centre. `inside` are the boxes in it.
    fn boxed(
        id: &str,
        (x, y, width, height): warp_raster::Rect,
        matrix: &Matrix4,
        extra: serde_json::Value,
        inside: Vec<BoxNode>,
    ) -> BoxNode {
        let mut transform = json!({
            "local": t::around(matrix, width / 2.0, height / 2.0, 0.0),
            "page": t::plane(&t::IDENTITY), "pageDepth": t::IDENTITY,
        });
        for (name, value) in extra.as_object().into_iter().flatten() {
            transform[name] = value.clone();
        }
        serde_json::from_value(json!({
            "id": id, "kind": "element", "x": x, "y": y, "width": width, "height": height,
            "transform": transform, "children": inside,
        }))
        .expect("box")
    }

    fn warp_of(outer: Option<&Warp>, node: &BoxNode, screen: warp_raster::Rect) -> Warp {
        let transform = node.transform.as_ref().expect("transform");
        match way(outer, node, transform, Owner::Box, (1.0, 1.0), screen) {
            Way::Warped(warp) => *warp,
            Way::InPlace | Way::Moved(..) => panic!("moved"),
            Way::Hidden => panic!("hidden"),
        }
    }

    fn outline(node: &BoxNode) -> Vec<(f64, f64)> {
        warp_raster::corners((node.x, node.y, node.width, node.height))
    }

    /// The area and the horizontal range of the box on the screen.
    fn painted(warp: &Warp, node: &BoxNode, screen: warp_raster::Rect) -> (f64, f64, f64) {
        let window = warp_raster::corners(screen);
        let shown = mapped(warp, &[outline(node)])
            .iter()
            .map(|contour| clip_polygon(contour, &window))
            .collect::<Vec<_>>();
        let total = shown.iter().map(|contour| area(contour).abs()).sum();
        let bounds = warp_raster::bounds_of(&shown.concat()).unwrap_or_default();
        (total, bounds.0, bounds.2)
    }

    fn near(actual: (f64, f64, f64), chrome: (f64, f64, f64)) {
        assert!(
            (actual.0 / chrome.0 - 1.0).abs() < 0.002
                && (actual.1 - chrome.1).abs() < 1.0
                && (actual.2 - chrome.2).abs() < 1.0,
            "{actual:?} {chrome:?}"
        );
    }

    #[test]
    fn a_plane_that_reaches_behind_the_viewer_keeps_the_part_in_front() {
        // Chrome, 1200 by 500 window, `perspective(200px) rotateY(60deg)`: 764479 green
        // device px at two per px, from the left edge of the window to x 665.
        let screen = (0.0, 0.0, 1200.0, 500.0);
        let matrix = t::multiply(&t::perspective(200.0), &turn_y(60.0));
        let node = boxed(
            "a",
            (300.0, 100.0, 600.0, 100.0),
            &matrix,
            json!({}),
            vec![],
        );
        let warp = warp_of(None, &node, screen);
        near(painted(&warp, &node, screen), (764_479.0 / 4.0, 0.0, 665.2));
        // An image or a text run covers the same device pixels.
        let rect = (300.0, 100.0, 600.0, 100.0);
        let extent = warp_raster::extent(rect, &warp.plane, screen, 2.0).expect("extent");
        assert_eq!((extent[0], extent[2]), (0, 1331));
        // A clip box there keeps its content.
        let (inside, bounds) = clipped(warp, outline(&node)).expect("clip");
        assert!(f32::from(bounds.right()) > 665.0 && f32::from(bounds.right()) < 666.0);
        near(
            painted(&inside, &node, screen),
            (764_479.0 / 4.0, 0.0, 665.2),
        );
    }

    #[test]
    fn the_local_mask_of_a_projection_is_finite_and_covers_the_window() {
        // `perspective(600px) rotateY(20deg)` on a 300px box at 40px in a 400 by 200 window.
        let screen = (0.0, 0.0, 400.0, 200.0);
        let matrix = t::multiply(&t::perspective(600.0), &turn_y(20.0));
        let node = boxed("a", (40.0, 40.0, 300.0, 30.0), &matrix, json!({}), vec![]);
        let warp = warp_of(None, &node, screen);
        let mask = local_rect(visible_bounds(&warp, screen));
        let inverse = warp_raster::invert(&warp.plane).expect("inverse");
        for (x, y) in warp_raster::corners(screen) {
            let (x, y) = t::map_point(&inverse, x, y).expect("in front");
            assert!(x >= mask.0 - 0.01 && x <= mask.0 + mask.2 + 0.01);
            assert!(y >= mask.1 - 0.01 && y <= mask.1 + mask.3 + 0.01);
        }
        assert!(mask.2 < 1000.0 && mask.3 < 1000.0, "{mask:?}");
        // So a clip that is open on one axis reaches the window edges and not further.
        let open = (60.0, mask.1, 100.0, mask.3);
        assert!(clipped(warp, warp_raster::corners(open)).is_some());
    }

    #[test]
    fn outer_clips_reach_every_plane_of_a_scene() {
        // Chrome, 400px window: a 200px `overflow: hidden; rotate(5deg)` scene at 100px, a
        // `preserve-3d; rotateY(-60deg)` box in it and one face.
        let place = (100.0, 100.0, 200.0, 200.0);
        let shares = json!({"sharesDepth": true});
        let scene = |size: f64, matrix: &Matrix4| {
            let mut face = boxed("face", place, matrix, shares.clone(), vec![]);
            face.width = size;
            let solid = boxed("box", place, &turn_y(-60.0), json!({}), vec![face]);
            let outer = boxed("scene", place, &turn(5.0), json!({}), vec![]);
            let outer = warp_of(None, &outer, WINDOW);
            let (outer, _) = clipped(outer, warp_raster::corners(place)).expect("clip");
            let around = warp_of(Some(&outer), &solid, WINDOW);
            let face = &solid.children[0];
            let warp = warp_of(Some(&around), face, WINDOW);
            painted(&warp, face, WINDOW)
        };
        // `rotateY(90deg) translateZ(50px)`: edge-on to the box, but not to the viewer.
        let side = t::multiply(&turn_y(90.0), &t::translation(0.0, 0.0, 50.0));
        near(scene(200.0, &side), (129_211.0 / 4.0, 130.0, 308.5));
        // `translateZ(80px)`, 400px wide: the clip cuts it at 200px of the scene.
        let front = t::translation(0.0, 0.0, 80.0);
        near(scene(400.0, &front), (144_488.0 / 4.0, 91.5, 289.0));
    }

    #[test]
    fn an_edge_on_box_still_shows_the_planes_inside_it() {
        // Chrome: `rotateY(90deg)` around a child with `rotateY(60deg)` shows 100px times
        // sin 60deg of the child.
        let place = (100.0, 100.0, 100.0, 100.0);
        let shares = json!({"sharesDepth": true});
        let child = boxed("in", place, &turn_y(60.0), shares, vec![]);
        let around = boxed("out", place, &turn_y(90.0), json!({}), vec![child]);
        let warp = warp_of(None, &around, WINDOW);
        assert!(!warp.visible && mapped(&warp, &[outline(&around)]).is_empty());
        let child = &around.children[0];
        let warp = warp_of(Some(&warp), child, WINDOW);
        near(painted(&warp, child, WINDOW), (8660.25, 106.7, 193.3));
    }

    #[test]
    fn a_hidden_back_hides_the_box_but_not_the_planes_inside_it() {
        // Chrome, a flip card: the card is `rotateY(180deg)` with its back hidden. A child
        // with a transform of its own still shows, one without does not.
        let place = (20.0, 20.0, 100.0, 100.0);
        let shares = json!({"sharesDepth": true});
        let back = boxed("back", place, &turn_y(180.0), shares.clone(), vec![]);
        let plain = boxed("plain", place, &t::IDENTITY, shares, vec![]);
        let hidden = json!({"backFaceHidden": true});
        let card = boxed("card", place, &turn_y(180.0), hidden, vec![back, plain]);
        let warp = warp_of(None, &card, WINDOW);
        assert!(mapped(&warp, &[outline(&card)]).is_empty());
        let back = &card.children[0];
        // The two half turns cancel, so the child paints upright at its own place.
        let transform = back.transform.as_ref().expect("transform");
        let Way::Moved(Moved { scale: k, x, y }) =
            way(Some(&warp), back, transform, Owner::Box, (1.0, 1.0), WINDOW)
        else {
            panic!("not upright");
        };
        assert!((k - 1.0).abs() < 1e-9 && x.abs() < 1e-9 && y.abs() < 1e-9);
        let plain = &card.children[1];
        let transform = plain.transform.as_ref().expect("transform");
        assert!(matches!(
            way(
                Some(&warp),
                plain,
                transform,
                Owner::Around,
                (1.0, 1.0),
                WINDOW
            ),
            Way::Hidden
        ));
    }

    #[test]
    fn a_move_by_part_of_a_pixel_is_antialiased() {
        // Chrome antialiases the edges of a box a transform moves by 30.5px, so only whole
        // pixels move GPUI's sharp primitives.
        let place = (20.0, 20.0, 40.0, 20.0);
        let way_of = |x: f64| {
            let node = boxed("a", place, &t::translation(x, 0.0, 0.0), json!({}), vec![]);
            let transform = node.transform.clone().expect("transform");
            way(None, &node, &transform, Owner::Box, (1.0, 1.0), WINDOW)
        };
        assert!(matches!(way_of(0.0), Way::InPlace));
        assert!(matches!(way_of(30.0), Way::Moved(..)));
        assert!(matches!(way_of(30.5), Way::Warped(_)));
    }

    #[test]
    fn a_turned_or_scaled_box_of_a_page_goes_to_whole_pixels_first() {
        let at = |x: f64, matrix: &Matrix4, inside| {
            boxed("a", (x, x, 40.0, 20.0), matrix, json!({}), inside)
        };
        let of = |outer: Option<&Warp>, node: &BoxNode, owner, device| {
            let transform = node.transform.clone().expect("transform");
            let Way::Warped(warp) = way(outer, node, &transform, owner, (1.0, device), WINDOW)
            else {
                panic!("not warped");
            };
            *warp
        };
        let corner = |warp: &Warp, node: &BoxNode| {
            t::map_point(&warp.plane, node.x, node.y).expect("a point")
        };
        let near = |a: (f64, f64), b: (f64, f64)| {
            assert!(
                (a.0 - b.0).abs() < 1e-9 && (a.1 - b.1).abs() < 1e-9,
                "{a:?} {b:?}"
            );
        };
        for matrix in [t::scaling(1.5), turn(30.0)] {
            // The box, its transform and what is inside stand as those of a box at 10.
            let (between, whole) = (at(10.4, &matrix, vec![]), at(10.0, &matrix, vec![]));
            let moved = of(None, &between, Owner::WebBox, 1.0);
            let expected = of(None, &whole, Owner::WebBox, 1.0);
            near(corner(&moved, &between), corner(&expected, &whole));
            // Two pixels to a point: 10.4 is nearest to 10.5.
            let half = at(10.5, &matrix, vec![]);
            let fine = of(None, &between, Owner::WebBox, 2.0);
            let expected = of(None, &half, Owner::Box, 2.0);
            near(corner(&fine, &between), corner(&expected, &half));
            // An inner box counts from the outer one: 15.8 is 5.4 inside of 10.4.
            let inner = at(15.8, &matrix, vec![]);
            let placed = at(15.0, &matrix, vec![]);
            let base = of(None, &whole, Owner::WebBox, 1.0);
            let found = of(Some(&moved), &inner, Owner::WebBox, 1.0);
            let expected = of(Some(&base), &placed, Owner::WebBox, 1.0);
            near(corner(&found, &inner), corner(&expected, &placed));
            // An app of another platform keeps its place.
            let native = of(None, &between, Owner::Box, 1.0);
            assert!((corner(&native, &between).0 - corner(&moved, &between).0).abs() > 0.1);
        }
        let slid = at(10.4, &t::translation(3.5, 0.0, 0.0), vec![]);
        let slide = of(None, &slid, Owner::WebBox, 1.0);
        near(corner(&slide, &slid), (13.9, 10.4));
    }

    #[test]
    fn a_collapsed_clip_hides_its_content() {
        // Chrome paints nothing of a `height: 0; overflow: hidden` box under `rotate(45deg)`.
        let node = boxed(
            "a",
            (100.0, 100.0, 300.0, 300.0),
            &turn(45.0),
            json!({}),
            vec![],
        );
        let warp = warp_of(None, &node, WINDOW);
        for empty in [(100.0, 100.0, 300.0, 0.0), (100.0, 100.0, 0.0, 300.0)] {
            assert!(clipped(warp.clone(), warp_raster::corners(empty)).is_none());
        }
        assert!(clip_polygon(&outline(&node), &[(0.0, 0.0), (9.0, 0.0)]).is_empty());
    }

    #[test]
    fn dashes_are_cut_at_the_edges_of_a_rotated_clip() {
        // Chrome: a 20px dashed line across a 200px box under `rotate(45deg)` and
        // `overflow: hidden` shows from x 129 to 284.5, not in the bounding box from 59.
        let place = (100.0, 100.0, 200.0, 200.0);
        let node = boxed("a", place, &turn(45.0), json!({}), vec![]);
        let warp = warp_of(None, &node, WINDOW);
        let (warp, _) = clipped(warp, warp_raster::corners(place)).expect("clip");
        let dashes = (0..10)
            .map(|index| warp_raster::corners((f64::from(index) * 40.0, 180.0, 40.0, 20.0)))
            .collect::<Vec<_>>();
        let shown = mapped(&warp, &dashes).concat();
        let (left, _, right, _) = warp_raster::bounds_of(&shown).expect("bounds");
        assert!(
            (left - 129.3).abs() < 0.5 && (right - 284.9).abs() < 0.5,
            "{left} {right}"
        );
    }

    #[test]
    fn a_pan_by_device_pixels_finds_the_raster_again() {
        let key = |dx: f64, turned: f64| {
            let place = (100.3 + dx, 100.7, 80.0, 40.0);
            let matrix = t::multiply(&t::perspective(500.0), &turn_y(turned));
            let node = boxed("a", place, &matrix, json!({}), vec![]);
            let warp = warp_of(None, &node, WINDOW);
            let extent = warp_raster::extent(place, &warp.plane, WINDOW, 2.0).expect("extent");
            let region = Region {
                polygons: vec![warp_raster::corners(place)],
                ..Region::default()
            };
            let mut key = Key(vec![7]);
            key.place(&warp.plane, place, &region, extent, 2.0);
            key
        };
        assert!(key(0.0, 30.0) == key(12.5, 30.0));
        assert!(key(0.0, 30.0) != key(12.25, 30.0));
        assert!(key(0.0, 30.0) != key(0.0, 31.0));
    }

    #[test]
    fn similarity_detects_translation_and_equal_positive_scales() {
        let h = [[2.0, 0.0, 5.0], [0.0, 2.0, -3.0], [0.0, 0.0, 1.0]];
        assert_eq!(similarity(&h), Some((2.0, 5.0, -3.0)));
        let mirror = [[-1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        assert_eq!(similarity(&mirror), None);
        let stretch = [[2.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        assert_eq!(similarity(&stretch), None);
    }

    #[test]
    fn scaled_local_matrices_conjugate_by_the_painter_scale() {
        let m = t::multiply(&t::perspective(100.0), &t::translation(10.0, 0.0, 0.0));
        let s = scaled(&m, 2.0);
        assert!((s[0][3] - 20.0).abs() < 1e-12);
        assert!((s[3][2] + 1.0 / 200.0).abs() < 1e-12);
    }

    #[test]
    fn clipping_a_square_by_a_square_keeps_the_overlap() {
        let a = vec![(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)];
        let b = vec![(5.0, 5.0), (15.0, 5.0), (15.0, 15.0), (5.0, 15.0)];
        let clipped = clip_polygon(&a, &b);
        let area: f64 = clipped
            .iter()
            .zip(clipped.iter().cycle().skip(1))
            .map(|(p, q)| p.0 * q.1 - q.0 * p.1)
            .sum::<f64>()
            .abs()
            / 2.0;
        assert!((area - 25.0).abs() < 1e-9, "{area}");
    }

    #[test]
    fn the_tangent_of_a_projection_agrees_at_the_point() {
        let h = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.002, 0.0, 1.0]];
        let a = tangent(&h, (50.0, 20.0)).expect("in front");
        let at = |x: f64, y: f64| (a[0] * x + a[2] * y + a[4], a[1] * x + a[3] * y + a[5]);
        let exact = t::map_point(&h, 50.0, 20.0).expect("point");
        let (u, v) = at(50.0, 20.0);
        assert!((u - exact.0).abs() < 1e-12 && (v - exact.1).abs() < 1e-12);
        // First order: a small step agrees to within its square.
        let exact = t::map_point(&h, 50.5, 20.0).expect("point");
        let (u, _) = at(50.5, 20.0);
        assert!((u - exact.0).abs() < 1e-3);
        assert!(
            tangent(
                &[[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [-1.0, 0.0, 1.0]],
                (2.0, 0.0)
            )
            .is_none()
        );
    }

    #[test]
    fn a_concave_outline_clips_by_its_hull() {
        let notch = vec![
            (0.0, 0.0),
            (10.0, 0.0),
            (5.0, 5.0),
            (10.0, 10.0),
            (0.0, 10.0),
        ];
        let hull = convex_hull(notch);
        assert_eq!(hull.len(), 4);
        assert!(hull.contains(&(10.0, 10.0)) && !hull.contains(&(5.0, 5.0)));
    }
}
