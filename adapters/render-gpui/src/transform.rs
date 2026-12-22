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

use crate::warp_raster::{self, Extent, Layer, Outline, Region, Sampling};
use dui_layout::BoxNode;
use dui_layout::transform::{self as t, BoxTransform, Homography, Matrix4};
use gpui::{
    App, Bounds, ContentMask, Corners, Hsla, Pixels, Point, RenderGlyphParams, RenderImage,
    ShapedLine, TextAlign, Window, point, px,
};
use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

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
}

thread_local! {
    static WARP: RefCell<Option<Warp>> = const { RefCell::new(None) };
    static CACHE: RefCell<Cache> = RefCell::new(Cache::default());
    static ROUTES: RefCell<Vec<Route>> = const { RefCell::new(Vec::new()) };
}

/// One pass over a 3D rendering context that paints a single plane: the boxes from the
/// context root down to it paint nothing of their own, and planes inside it are left for
/// their own pass (CSS Transforms 2 §6).
struct Route {
    root: String,
    /// The part of the page this pass paints in, in layout page coordinates, when its plane
    /// crosses another and is painted in parts.
    clip: Option<Vec<(f64, f64)>>,
    planes: std::collections::BTreeSet<String>,
    path: std::collections::BTreeSet<String>,
    target: String,
    at_target: bool,
}

/// The back-to-front plane order layout gave a 3D rendering context root, unless a pass
/// over this root is already painting.
pub(crate) fn depth_order(node: &BoxNode) -> Option<&[String]> {
    let order = node.transform.as_ref()?.depth_order.as_slice();
    let routing = ROUTES.with(|routes| {
        routes
            .borrow()
            .last()
            .is_some_and(|route| route.root == node.id)
    });
    (!order.is_empty() && !routing).then_some(order)
}

fn path_to(node: &BoxNode, target: &str, path: &mut Vec<String>) -> bool {
    path.push(node.id.clone());
    if node.id == target
        || node
            .children
            .iter()
            .any(|child| path_to(child, target, path))
    {
        return true;
    }
    path.pop();
    false
}

/// Paint the pass `index` of the context rooted at `root` alone: its plane, inside the part
/// of the page layout gave the pass.
pub(crate) fn with_plane(root: &BoxNode, order: &[String], index: usize, paint: impl FnOnce()) {
    let Some(target) = order.get(index) else {
        return;
    };
    let clip = root
        .transform
        .as_ref()
        .and_then(|transform| transform.depth_clips.get(index))
        .filter(|clip| !clip.is_empty())
        .map(|clip| clip.iter().map(|&[x, y]| (x, y)).collect());
    let mut path = Vec::new();
    if !path_to(root, target, &mut path) {
        return;
    }
    ROUTES.with(|routes| {
        routes.borrow_mut().push(Route {
            root: root.id.clone(),
            clip,
            planes: order.iter().cloned().collect(),
            path: path.into_iter().collect(),
            target: target.to_owned(),
            at_target: false,
        });
    });
    paint();
    ROUTES.with(|routes| {
        routes.borrow_mut().pop();
    });
}

/// The page part of the current pass over the context rooted at `node`, scaled to the
/// painted pixels, as a clip of the screen.
fn pass_clip(node: &BoxNode, scale: f64) -> Option<Clip> {
    let polygon = ROUTES.with(|routes| {
        let routes = routes.borrow();
        let route = routes.last().filter(|route| route.root == node.id)?;
        route.clip.clone()
    })?;
    Some(Clip {
        plane: t::plane(&t::IDENTITY),
        polygon: polygon
            .into_iter()
            .map(|(x, y)| (x * scale, y * scale))
            .collect(),
    })
}

/// Whether what is painted now lies on the plane being painted. Always true outside a pass.
pub(crate) fn in_plane() -> bool {
    ROUTES.with(|routes| routes.borrow().last().is_none_or(|route| route.at_target))
}

/// Paint the group of `node` if the current pass reaches it. `paint` learns whether the
/// pass only goes through the box to a plane inside it.
pub(crate) fn enter_plane(node: &BoxNode, paint: impl FnOnce(bool)) {
    enum Way {
        Skip,
        Through,
        Target,
        Inside,
    }
    let way = ROUTES.with(|routes| {
        let routes = routes.borrow();
        match routes.last() {
            None => Way::Inside,
            // Planes inside the target have their own pass.
            Some(route) if route.at_target => {
                if route.planes.contains(&node.id) {
                    Way::Skip
                } else {
                    Way::Inside
                }
            }
            Some(route) if node.id == route.target => Way::Target,
            Some(route) if route.path.contains(&node.id) => Way::Through,
            Some(_) => Way::Skip,
        }
    });
    let at_target = |on: bool| {
        ROUTES.with(|routes| {
            if let Some(route) = routes.borrow_mut().last_mut() {
                route.at_target = on;
            }
        });
    };
    match way {
        Way::Skip => {}
        Way::Through => paint(true),
        Way::Inside => paint(false),
        Way::Target => {
            at_target(true);
            paint(false);
            at_target(false);
        }
    }
}

/// Looks for something in a box and its subtree from front to back: the planes of a 3D
/// scene one by one, nearest first, and anything else at once. `find` learns whether it only
/// goes through the box to a plane inside it.
pub(crate) fn front_to_back<T>(
    node: &BoxNode,
    mut find: impl FnMut(bool) -> Option<T>,
) -> Option<T> {
    let mut enter = || {
        let mut found = None;
        enter_plane(node, |through| found = find(through || !in_plane()));
        found
    };
    let Some(order) = depth_order(node) else {
        return enter();
    };
    (0..order.len()).rev().find_map(|index| {
        let mut found = None;
        with_plane(node, order, index, || found = enter());
        found
    })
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

fn local_rect(rect: Bounds<Pixels>) -> warp_raster::Rect {
    (
        f64::from(f32::from(rect.origin.x)),
        f64::from(f32::from(rect.origin.y)),
        f64::from(f32::from(rect.size.width)),
        f64::from(f32::from(rect.size.height)),
    )
}

fn scaled(matrix: &Matrix4, scale: f64) -> Matrix4 {
    if scale == 1.0 {
        return *matrix;
    }
    let mut out = *matrix;
    // S · M · S⁻¹ with S = diag(s, s, s, 1): translations scale, perspective divides.
    for (row, cells) in out.iter_mut().enumerate() {
        for (column, cell) in cells.iter_mut().enumerate() {
            let left = if row < 3 { scale } else { 1.0 };
            let right = if column < 3 { 1.0 / scale } else { 1.0 };
            *cell *= left * right;
        }
    }
    out
}

fn planar(m: &Matrix4) -> bool {
    m[2] == [0.0, 0.0, 1.0, 0.0] && (0..4).all(|row| row == 2 || m[row][2] == 0.0)
}

/// `(scale, x, y)` when the homography is a translation with one positive scale.
fn similarity(h: &Homography) -> Option<(f64, f64, f64)> {
    let [a, b, c, d, e, f] = t::affine(h)?;
    let tolerance = 1e-9;
    (b.abs() <= tolerance && c.abs() <= tolerance && (a - d).abs() <= tolerance && a > 0.0)
        .then_some((a, e, f))
}

/// `(scale, x, y)` when the box's transform, painted at painter `scale` with no transform
/// around it, moves it in its own plane by a translation with one positive scale: its
/// boxes are then at `(x, y) + scale · p`, as [`crate::shared::project`] puts them. `None`
/// for any other transform, or when a child shares the box's 3D space.
pub(crate) fn similar(
    node: &BoxNode,
    transform: &BoxTransform,
    scale: f32,
) -> Option<(f64, f64, f64)> {
    let local = scaled(&transform.local, f64::from(scale));
    let step = t::around(&local, node.x, node.y, 0.0);
    let total = if transform.shares_depth {
        step
    } else {
        t::multiply(&FLATTEN, &step)
    };
    let children_share = node.children.iter().any(|child| {
        child
            .transform
            .as_ref()
            .is_some_and(|transform| transform.shares_depth)
    });
    if children_share || depth_order(node).is_some() {
        return None;
    }
    similarity(&t::plane(&total))
}

const FLATTEN: Matrix4 = [
    [1.0, 0.0, 0.0, 0.0],
    [0.0, 1.0, 0.0, 0.0],
    [0.0, 0.0, 0.0, 0.0],
    [0.0, 0.0, 0.0, 1.0],
];

/// Whether a plane shares its 3D rendering context with planes inside it.
pub(crate) fn holds_planes(node: &BoxNode) -> bool {
    node.children.iter().any(|child| {
        child
            .transform
            .as_ref()
            .is_some_and(|transform| transform.shares_depth)
    })
}

/// The matrix from the untransformed coordinates of `node` to the screen, before the depth
/// is dropped. `base` is that of the box around it.
fn accumulate(base: &Matrix4, node: &BoxNode, transform: &BoxTransform, scale: f64) -> Matrix4 {
    let step = t::around(&scaled(&transform.local, scale), node.x, node.y, 0.0);
    if transform.shares_depth {
        t::multiply(base, &step)
    } else {
        t::multiply(&t::multiply(base, &FLATTEN), &step)
    }
}

/// Whether the back of a box hides it. A box without a transform of its own in the 3D
/// context of a hidden box is a part of that box and goes with it.
fn turned_away(transform: &BoxTransform, own: bool, parent: bool) -> bool {
    transform.back_face_hidden || (transform.shares_depth && !own && parent)
}

/// How a transformed box is painted.
enum Way {
    /// The coordinates move and scale: the factor and the place of the origin.
    Moved(f64, f64, f64),
    Warped(Box<Warp>),
    /// Neither the box nor anything inside it shows.
    Hidden,
}

/// `own` says whether the box has a transform of its own, not only the perspective or the
/// 3D context of its parent.
fn way(
    outer: Option<&Warp>,
    node: &BoxNode,
    transform: &BoxTransform,
    own: bool,
    scale: f64,
    screen: warp_raster::Rect,
) -> Way {
    let base = outer.map_or(t::IDENTITY, |warp| warp.depth);
    let total = accumulate(&base, node, transform, scale);
    let plane = t::plane(&total);
    let holds_planes = holds_planes(node);
    let turned_away = turned_away(transform, own, outer.is_some_and(|warp| warp.turned_away));
    let mut clips = outer.map_or_else(Vec::new, |warp| warp.clips.clone());
    clips.extend(pass_clip(node, scale));
    // Moved coordinates keep GPUI's sharp primitives, which cover whole pixels; Chrome
    // antialiases what a transform moves by part of a pixel, as the warp does.
    let whole = |value: f64| (value - value.round()).abs() <= 1e-6;
    if let Some((k, x, y)) = similarity(&plane)
        && (planar(&total) || !holds_planes)
        && clips.is_empty()
        && !turned_away
        && whole(x)
        && whole(y)
    {
        return Way::Moved(k, x, y);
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
    }))
}

/// Paint a transformed box. `paint` paints the box and its subtree, untransformed, with the
/// given painter length scale. `own` says whether the box has a transform of its own.
pub(crate) fn paint(
    node: &BoxNode,
    transform: &BoxTransform,
    own: bool,
    scale: f32,
    window: &mut Window,
    cx: &mut App,
    paint: impl FnOnce(&BoxNode, f32, &mut Window, &mut App),
) {
    let screen = mask_rect(window);
    match way(
        current().as_ref(),
        node,
        transform,
        own,
        f64::from(scale),
        screen,
    ) {
        Way::Hidden => {}
        Way::Moved(k, x, y) => {
            let mut moved = node.clone();
            moved.transform = None;
            crate::shared::project(&mut moved, point(px(x as f32), px(y as f32)), k);
            // Descendant transforms conjugate by the new painter scale when they paint.
            with_warp(None, || paint(&moved, scale * k as f32, window, cx));
        }
        Way::Warped(warp) => with_warp(Some(*warp), || paint(node, scale, window, cx)),
    }
}

/// A clip polygon in the coordinates of another plane, given that plane's inverse. `None`
/// when nothing on that plane is inside it.
fn onto_plane(
    clip: &Clip,
    inverse: &Homography,
    screen: warp_raster::Rect,
) -> Option<Vec<(f64, f64)>> {
    let across = warp_raster::compose(inverse, &clip.plane);
    let shown = warp_raster::seen(&clip.plane, &clip.polygon, screen);
    // The other plane covers only a part of the screen when it recedes to a horizon.
    let shown = warp_raster::in_front(&across, &shown);
    (shown.len() >= 3).then(|| warp_raster::map_all(&across, &shown))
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

    /// The pointer inside a box; `own` as for [`paint`]. `None` when neither the box nor a
    /// plane inside it can be hit.
    pub fn enter(mut self, node: &BoxNode, own: bool) -> Option<Self> {
        let Some(transform) = &node.transform else {
            return Some(self);
        };
        self.depth = accumulate(&self.depth, node, transform, 1.0);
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

/// The content mask in local coordinates, for culling: the bounds of the screen mask
/// mapped back through the warp.
pub(crate) fn local_mask(window: &Window) -> Bounds<Pixels> {
    let mask = window.content_mask().bounds;
    let Some(warp) = current() else {
        return mask;
    };
    visible_bounds(&warp, local_rect(mask))
}

fn visible_bounds(warp: &Warp, mask: warp_raster::Rect) -> Bounds<Pixels> {
    // A plane can reach a horizon inside the mask; `f32` cannot hold what is beyond this.
    const FAR: f64 = 1.0e7;
    warp_raster::invert(&warp.plane)
        .filter(|_| warp.visible)
        .and_then(|inverse| {
            let shown = warp_raster::in_front(&inverse, &warp_raster::corners(mask));
            warp_raster::bounds_of(&warp_raster::map_all(&inverse, &shown))
        })
        .map_or_else(Bounds::default, |(left, top, right, bottom)| {
            let at = |x: f64, y: f64| {
                point(px(x.clamp(-FAR, FAR) as f32), px(y.clamp(-FAR, FAR) as f32))
            };
            Bounds::from_corners(at(left, top), at(right, bottom))
        })
}

/// Paint with a rectangular local mask: natively without a warp, as a clip polygon under
/// one.
pub(crate) fn with_mask(
    window: &mut Window,
    rect: Bounds<Pixels>,
    paint: &mut dyn FnMut(&mut Window),
) {
    if !clip(window, warp_raster::corners(local_rect(rect)), paint) {
        window.with_content_mask(Some(ContentMask { bounds: rect }), |window| paint(window));
    }
}

fn mask_rect(window: &Window) -> warp_raster::Rect {
    local_rect(window.content_mask().bounds)
}

// ---------------------------------------------------------------- polygons

fn area(polygon: &[(f64, f64)]) -> f64 {
    polygon
        .iter()
        .zip(polygon.iter().cycle().skip(1))
        .map(|(a, b)| a.0 * b.1 - b.0 * a.1)
        .sum::<f64>()
        / 2.0
}

/// Clip a polygon by a convex polygon (Sutherland–Hodgman). Each contour of a filled shape
/// is clipped on its own; inside the clip the winding numbers are unchanged, so the fill
/// rule still holds. A clip without an area leaves nothing.
fn clip_polygon(subject: &[(f64, f64)], clip: &[(f64, f64)]) -> Vec<(f64, f64)> {
    if clip.len() < 3 {
        return Vec::new();
    }
    let sign = if area(clip) < 0.0 { -1.0 } else { 1.0 };
    let mut output = subject.to_vec();
    for (a, b) in clip.iter().zip(clip.iter().cycle().skip(1)) {
        let (dx, dy) = (sign * (b.0 - a.0), sign * (b.1 - a.1));
        output = warp_raster::cut(&output, [-dy, dx, dy * a.0 - dx * a.1]);
    }
    output
}

/// The parts of closed contours that show, on the screen.
fn mapped(warp: &Warp, contours: &[Vec<(f64, f64)>]) -> Vec<Vec<(f64, f64)>> {
    if !warp.visible {
        return Vec::new();
    }
    contours
        .iter()
        .map(|contour| {
            let clipped = warp
                .local_clips
                .iter()
                .fold(contour.clone(), |points, clip| clip_polygon(&points, clip));
            let shown = warp_raster::seen(&warp.plane, &clipped, warp.screen);
            warp_raster::map_all(&warp.plane, &shown)
        })
        .filter(|contour| contour.len() >= 3)
        .collect()
}

/// Contours are filled by the even-odd rule, GPUI's default, so an outer and an inner
/// contour make a ring.
fn polygon_path(warp: &Warp, contours: &[Vec<(f64, f64)>]) -> Option<gpui::Path> {
    let mapped = mapped(warp, contours);
    if mapped.is_empty() {
        return None;
    }
    let mut builder = gpui::PathBuilder::fill();
    for contour in mapped {
        let points = contour
            .iter()
            .map(|&(x, y)| point(px(x as f32), px(y as f32)))
            .collect::<Vec<_>>();
        builder.add_polygon(&points, true);
    }
    builder.build().ok()
}

fn fill_contours(window: &mut Window, warp: &Warp, contours: &[Vec<(f64, f64)>], color: Hsla) {
    if let Some(path) = polygon_path(warp, contours) {
        window.paint_path(path, color);
    }
}

/// A rounded rectangle as a closed polygon; `radii` are elliptical `(rx, ry)` per corner
/// in the order top-left, top-right, bottom-right, bottom-left.
pub(crate) fn rounded_polygon(rect: warp_raster::Rect, radii: [(f64, f64); 4]) -> Vec<(f64, f64)> {
    let (left, top, width, height) = rect;
    let (right, bottom) = (left + width, top + height);
    let centers = [
        (left + radii[0].0, top + radii[0].1, 180.0),
        (right - radii[1].0, top + radii[1].1, 270.0),
        (right - radii[2].0, bottom - radii[2].1, 0.0),
        (left + radii[3].0, bottom - radii[3].1, 90.0),
    ];
    let mut points = Vec::new();
    for (index, &(cx, cy, start)) in centers.iter().enumerate() {
        let (rx, ry) = radii[index];
        if rx <= 0.0 || ry <= 0.0 {
            points.push(match index {
                0 => (left, top),
                1 => (right, top),
                2 => (right, bottom),
                _ => (left, bottom),
            });
            continue;
        }
        let steps = 16;
        for step in 0..=steps {
            let angle = (start + 90.0 * f64::from(step) / f64::from(steps)).to_radians();
            points.push((cx + rx * angle.cos(), cy + ry * angle.sin()));
        }
    }
    points
}

fn circular(radii: Corners<Pixels>) -> [(f64, f64); 4] {
    let r = |p: Pixels| {
        let v = f64::from(f32::from(p));
        (v, v)
    };
    [
        r(radii.top_left),
        r(radii.top_right),
        r(radii.bottom_right),
        r(radii.bottom_left),
    ]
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
            window.paint_quad(quad);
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
        window.paint_quad(quad);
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

/// Paint an image into `bounds`, placed and scaled by `image_bounds`, as
/// [`Window::paint_image`] does.
pub(crate) fn image(
    window: &mut Window,
    bounds: Bounds<Pixels>,
    image_bounds: Bounds<Pixels>,
    corners: Corners<Pixels>,
    image: Arc<RenderImage>,
) {
    sampled_image(
        window,
        (bounds, image_bounds, corners),
        image,
        Sampling::Supersampled,
    );
}

/// Paints a raster, such as the raster of a box drawn as one layer, through the paint
/// transform with `sampling`.
pub(crate) fn raster_image(
    window: &mut Window,
    bounds: Bounds<Pixels>,
    raster: Arc<RenderImage>,
    sampling: Sampling,
) {
    sampled_image(
        window,
        (bounds, bounds, Corners::default()),
        raster,
        sampling,
    );
}

fn sampled_image(
    window: &mut Window,
    (bounds, image_bounds, corners): (Bounds<Pixels>, Bounds<Pixels>, Corners<Pixels>),
    image: Arc<RenderImage>,
    sampling: Sampling,
) {
    let Some(warp) = current() else {
        flat_image(window, bounds, image_bounds, corners, image, false);
        return;
    };
    let radii = circular(corners).map(|(r, _)| r);
    let region = Region {
        rounded: Some((local_rect(bounds), radii)),
        ..Region::default()
    };
    let source = image.clone();
    paint_warped(
        window,
        Key(vec![Arc::as_ptr(&image) as usize as u64]),
        Some(image),
        &warp,
        (local_rect(image_bounds), sampling),
        region,
        || {
            let size = source.size(0);
            let bytes = source.as_bytes(0)?.to_vec();
            Some((Cow::Owned(bytes), size.width.0 as u32, size.height.0 as u32))
        },
    );
}

/// Paint one of several tiles of an image. The filter mixes the texels at its edges with
/// those of the next tile.
pub(crate) fn tile(window: &mut Window, bounds: Bounds<Pixels>, tile: Arc<RenderImage>) {
    if active() {
        image(window, bounds, bounds, Corners::default(), tile);
    } else {
        flat_image(window, bounds, bounds, Corners::default(), tile, true);
    }
}

/// Paint an image that keeps its axes. Where it is enlarged, GPUI's filter mixes the outer
/// texels with the empty space around the sprite, while a browser extends them or takes
/// those of the next tile. The image then gets a frame of these texels that the drawn part
/// leaves out.
fn flat_image(
    window: &mut Window,
    bounds: Bounds<Pixels>,
    image_bounds: Bounds<Pixels>,
    corners: Corners<Pixels>,
    image: Arc<RenderImage>,
    repeats: bool,
) {
    let device = window.scale_factor();
    let snapped = |bounds: Bounds<Pixels>| {
        let edge = |at: Pixels| px((f32::from(at) * device + 0.5).floor() / device);
        Bounds::from_corners(
            point(edge(bounds.left()), edge(bounds.top())),
            point(edge(bounds.right()), edge(bounds.bottom())),
        )
    };
    let (bounds, image_bounds) = (snapped(bounds), snapped(image_bounds));
    let size = image.size(0);
    let (columns, rows) = (size.width.0 as f32, size.height.0 as f32);
    let (width, height) = (image_bounds.size.width, image_bounds.size.height);
    let enlarged = f32::from(width) * device > columns || f32::from(height) * device > rows;
    let framed = (enlarged && columns > 0.0 && rows > 0.0)
        .then(|| framed(&image, repeats, window))
        .flatten();
    let Some(framed) = framed else {
        let _ = window.paint_image(bounds, image_bounds, corners, image, 0, false);
        return;
    };
    let texel = gpui::size(width / columns, height / rows);
    let outer = Bounds {
        origin: point(
            image_bounds.origin.x - texel.width,
            image_bounds.origin.y - texel.height,
        ),
        size: gpui::size(width + texel.width * 2.0, height + texel.height * 2.0),
    };
    if corners == Corners::default() {
        // GPUI cuts a sprite at whole texels, so an image that sticks out is masked.
        let mask = ContentMask { bounds };
        window.with_content_mask(Some(mask), |window| {
            let _ = window.paint_image(image_bounds, outer, corners, framed, 0, false);
        });
    } else {
        let _ = window.paint_image(bounds, outer, corners, framed, 0, false);
    }
}

type Framed = HashMap<(usize, bool), (Arc<RenderImage>, Arc<RenderImage>)>;

thread_local! {
    /// Images with a frame, by source image and whether they repeat. Each entry keeps its
    /// source, so its address stays its own.
    static FRAMED: RefCell<Framed> = RefCell::default();
}
const FRAMED_IMAGES: usize = 128;
/// The most source pixels an image may have to get a frame. The outer texels of a larger
/// one are hardly wider than a pixel.
const FRAMED_PIXELS: i64 = 1024 * 1024;

fn framed(
    image: &Arc<RenderImage>,
    repeats: bool,
    window: &mut Window,
) -> Option<Arc<RenderImage>> {
    let key = (Arc::as_ptr(image) as usize, repeats);
    if let Some(made) = FRAMED.with(|cache| cache.borrow().get(&key).map(|(_, made)| made.clone()))
    {
        return Some(made);
    }
    let size = image.size(0);
    let (columns, rows) = (i64::from(size.width.0), i64::from(size.height.0));
    if columns * rows > FRAMED_PIXELS {
        return None;
    }
    let data = with_frame(
        image.as_bytes(0)?,
        (columns as usize, rows as usize),
        repeats,
    )?;
    let made = crate::render_image(image::RgbaImage::from_raw(
        columns as u32 + 2,
        rows as u32 + 2,
        data,
    )?);
    let dropped = FRAMED.with(|cache| {
        let mut cache = cache.borrow_mut();
        let dropped = if cache.len() >= FRAMED_IMAGES {
            std::mem::take(&mut *cache)
        } else {
            HashMap::new()
        };
        cache.insert(key, (image.clone(), made.clone()));
        dropped
    });
    if !dropped.is_empty() {
        for (_, made) in dropped.into_values() {
            crate::raster::discard(made);
        }
        crate::raster::release_later(window);
    }
    Some(made)
}

/// The pixels of an image with one more texel on each side: the edge texel again, or the
/// one at the opposite edge when the image repeats.
fn with_frame(pixels: &[u8], (columns, rows): (usize, usize), repeats: bool) -> Option<Vec<u8>> {
    let source = |at: usize, count: usize| match (at, repeats) {
        (0, true) => count - 1,
        (at, true) if at > count => 0,
        (at, _) => at.saturating_sub(1).min(count - 1),
    };
    let mut out = Vec::with_capacity((columns + 2) * (rows + 2) * 4);
    for row in 0..rows + 2 {
        for column in 0..columns + 2 {
            let at = (source(row, rows) * columns + source(column, columns)) * 4;
            out.extend_from_slice(pixels.get(at..at + 4)?);
        }
    }
    Some(out)
}

/// What a warped raster depends on. Places are relative to the raster, so a pan by whole
/// device pixels finds it again.
#[derive(Hash, PartialEq, Eq, Clone)]
struct Key(Vec<u64>);

impl Key {
    /// Numbers in local px. Layout and pan add up in `f32`, so the last bits differ from
    /// frame to frame.
    fn lengths(&mut self, values: impl IntoIterator<Item = f64>) {
        self.0.extend(
            values
                .into_iter()
                .map(|value| (value * 256.0).round() as i64 as u64),
        );
    }

    fn exact(&mut self, values: impl IntoIterator<Item = f64>) {
        self.0.extend(values.into_iter().map(f64::to_bits));
    }

    /// Where the layer `rect` lands inside `extent`, and what limits it.
    fn place(
        &mut self,
        plane: &Homography,
        rect: warp_raster::Rect,
        region: &Region,
        extent: Extent,
        device: f64,
    ) {
        let [x0, y0, x1, y1] = extent;
        self.0.extend([(x1 - x0) as u64, (y1 - y0) as u64]);
        self.exact([device]);
        let back = [
            [1.0, 0.0, -(x0 as f64) / device],
            [0.0, 1.0, -(y0 as f64) / device],
            [0.0, 0.0, 1.0],
        ];
        let unit = [
            [rect.2, 0.0, rect.0],
            [0.0, rect.3, rect.1],
            [0.0, 0.0, 1.0],
        ];
        let [x, y, w] = warp_raster::compose(&warp_raster::compose(&back, plane), &unit);
        self.lengths(x);
        self.lengths(y);
        // The last row divides the others, so it needs more digits.
        self.lengths(w.map(|value| value * 4096.0));
        self.lengths([rect.2, rect.3]);
        let origin = (rect.0, rect.1);
        if let Some((area, radii)) = &region.rounded {
            self.lengths([area.0 - origin.0, area.1 - origin.1, area.2, area.3]);
            self.lengths(*radii);
        }
        for polygon in &region.polygons {
            self.0.push(polygon.len() as u64);
            self.lengths(
                polygon
                    .iter()
                    .flat_map(|p| [p.0 - origin.0, p.1 - origin.1]),
            );
        }
        for shape in [&region.within, &region.outside] {
            self.0.push(u64::from(shape.is_some()));
            if let Some(shape) = shape {
                self.lengths(shape.numbers(origin));
            }
        }
    }
}

#[derive(Default)]
struct Cache {
    tick: u64,
    pixels: usize,
    /// Each entry keeps its source image alive, so a key naming a source by address can
    /// never match a later image at the same address.
    entries: HashMap<Key, Entry>,
}

/// The rasters of a layer and their device pixels, from the corner of its extent.
type Warped = Vec<(Arc<RenderImage>, Extent)>;

struct Entry {
    tick: u64,
    pixels: usize,
    _source: Option<Arc<RenderImage>>,
    warped: Warped,
}

const CACHED: usize = 256;
/// The most device pixels the cache holds, unless one layer alone needs more.
const CACHED_PIXELS: usize = 2 * warp_raster::MAX_PIXELS;

impl Cache {
    fn get(&mut self, key: &Key) -> Option<Warped> {
        self.tick += 1;
        let tick = self.tick;
        self.entries.get_mut(key).map(|entry| {
            entry.tick = tick;
            entry.warped.clone()
        })
    }

    /// Adds an entry and returns the images of the entries that made room for it, the ones
    /// not used for the longest time.
    fn insert(
        &mut self,
        key: Key,
        source: Option<Arc<RenderImage>>,
        warped: Warped,
    ) -> Vec<Arc<RenderImage>> {
        let pixels = warped
            .iter()
            .map(|(_, [x0, y0, x1, y1])| ((x1 - x0) * (y1 - y0)) as usize)
            .sum::<usize>();
        let mut dropped = Vec::new();
        while self.entries.len() >= CACHED
            || (self.pixels + pixels > CACHED_PIXELS && !self.entries.is_empty())
        {
            let oldest = self
                .entries
                .iter()
                .min_by_key(|(_, entry)| entry.tick)
                .map(|(key, _)| key.clone());
            let Some(entry) = oldest.and_then(|key| self.entries.remove(&key)) else {
                break;
            };
            self.pixels -= entry.pixels;
            dropped.extend(entry.warped.into_iter().map(|(image, _)| image));
        }
        self.pixels += pixels;
        self.entries.insert(
            key,
            Entry {
                tick: self.tick,
                pixels,
                _source: source,
                warped,
            },
        );
        dropped
    }
}

/// Paint the warped raster of a layer covering the local `rect`, inside `region` and the
/// current clips. `key` names what the layer shows. `pixels` makes its straight-alpha BGRA
/// pixels and size only when the cache has no result yet.
fn paint_warped<'a>(
    window: &mut Window,
    mut key: Key,
    source: Option<Arc<RenderImage>>,
    warp: &Warp,
    (rect, sampling): (warp_raster::Rect, Sampling),
    mut region: Region,
    pixels: impl FnOnce() -> Option<(Cow<'a, [u8]>, u32, u32)>,
) {
    if !warp.visible {
        return;
    }
    let device = f64::from(window.scale_factor());
    let Some(extent) = warp_raster::extent(rect, &warp.plane, mask_rect(window), device) else {
        return;
    };
    region.polygons.extend(warp.local_clips.iter().cloned());
    key.place(&warp.plane, rect, &region, extent, device);
    key.0.push(match sampling {
        Sampling::Supersampled => 0,
        Sampling::Composited => 1,
    });
    let (left, top) = (extent[0], extent[1]);
    let cached = CACHE.with(|cache| cache.borrow_mut().get(&key));
    let warped = cached.unwrap_or_else(|| {
        let warped: Warped = pixels().map_or_else(Vec::new, |(pixels, width, height)| {
            let layer = Layer {
                pixels: &pixels,
                width,
                height,
                rect,
                sampling,
            };
            warp_raster::tiles(extent)
                .into_iter()
                .filter_map(|tile| {
                    let warped = warp_raster::warp(&layer, &warp.plane, &region, tile, device)?;
                    let [x0, y0, x1, y1] = tile;
                    Some((
                        warp_raster::render_image(warped)?,
                        [x0 - left, y0 - top, x1 - left, y1 - top],
                    ))
                })
                .collect()
        });
        let dropped = CACHE.with(|cache| cache.borrow_mut().insert(key, source, warped.clone()));
        if !dropped.is_empty() {
            for image in dropped {
                crate::raster::discard(image);
            }
            crate::raster::release_later(window);
        }
        warped
    });
    for (image, [x0, y0, x1, y1]) in warped {
        let at = |x: i64, y: i64| {
            point(
                px(((left + x) as f64 / device) as f32),
                px(((top + y) as f64 / device) as f32),
            )
        };
        let bounds = Bounds::from_corners(at(x0, y0), at(x1, y1));
        let _ = window.paint_image(bounds, bounds, Corners::default(), image, 0, false);
    }
}

/// One glyph of a line: how to rasterize it and where its raster goes, in raster pixels
/// from the start of the baseline.
#[derive(Clone)]
struct Glyph {
    params: RenderGlyphParams,
    raster: Bounds<gpui::DevicePixels>,
    /// Left, top, right, bottom.
    at: Extent,
}

/// Groups glyphs into runs that each fit in one raster.
fn glyph_groups(glyphs: Vec<Glyph>) -> Vec<(Extent, Vec<Glyph>)> {
    let fits = |[x0, y0, x1, y1]: Extent| {
        let (w, h) = (x1 - x0, y1 - y0);
        let side = i64::from(warp_raster::MAX_DIMENSION);
        w <= side && h <= side && w * h <= warp_raster::MAX_PIXELS as i64
    };
    let mut groups: Vec<(Extent, Vec<Glyph>)> = Vec::new();
    for glyph in glyphs {
        let at = glyph.at;
        if let Some((bounds, group)) = groups.last_mut() {
            let joined = [
                bounds[0].min(at[0]),
                bounds[1].min(at[1]),
                bounds[2].max(at[2]),
                bounds[3].max(at[3]),
            ];
            if fits(joined) {
                *bounds = joined;
                group.push(glyph);
                continue;
            }
        }
        groups.push((at, vec![glyph]));
    }
    groups
}

/// Paint a shaped line of one color with its top-left at `origin`, as
/// [`ShapedLine::paint`] does with left alignment.
pub(crate) fn line(
    line: &ShapedLine,
    origin: Point<Pixels>,
    line_height: Pixels,
    color: Hsla,
    window: &mut Window,
    cx: &mut App,
) {
    let Some(warp) = current() else {
        let _ = line.paint(origin, line_height, TextAlign::Left, None, window, cx);
        return;
    };
    let Some(fonts) = crate::text_shadow::platform_fonts(cx) else {
        return;
    };
    let ascent = f64::from(f32::from(line.ascent));
    let descent = f64::from(f32::from(line.descent));
    let baseline = f64::from(f32::from(origin.y))
        + (f64::from(f32::from(line_height)) - ascent - descent) / 2.0
        + ascent;
    let left = f64::from(f32::from(origin.x));
    let width = f64::from(f32::from(line.width));
    let extent = (
        left,
        baseline - ascent,
        width.max(1.0),
        (ascent + descent).max(1.0),
    );
    let device = f64::from(window.scale_factor());
    // Steps of the resolution, so that rounding noise does not make a new raster.
    let sharpest = warp_raster::stretch(&warp.plane, extent, warp.screen) * device;
    // A glyph is about one font size large and has to fit in one raster.
    let most =
        f64::from(warp_raster::MAX_DIMENSION) / 2.0 / f64::from(f32::from(line.font_size)).max(1.0);
    let sharpest = sharpest.clamp(1.0, 16.0);
    // The warp reads two by two texels at each of its two by two samples of a device pixel.
    // Glyphs four times as fine turn that into their exact coverage of the pixel; at the
    // resolution of the device they would be blurred. Large glyphs hardly show it, and
    // Chrome itself resamples device resolution glyphs under a projection.
    let affine = dui_layout::transform::affine(&warp.plane).is_some();
    let detail = if affine && f64::from(f32::from(line.font_size)) * sharpest <= 200.0 {
        4.0
    } else {
        1.0
    };
    let raster = (((sharpest * detail).min(most) * 64.0).ceil() / 64.0) as f32;
    let k = f64::from(raster);
    let shown = local_rect(local_mask(window));
    let mut glyphs = Vec::new();
    for run in &line.runs {
        for glyph in &run.glyphs {
            let params = RenderGlyphParams {
                font_id: run.font_id,
                glyph_id: glyph.id,
                font_size: line.font_size,
                subpixel_variant: point(0, 0),
                scale_factor: raster,
                is_emoji: glyph.is_emoji,
                subpixel_rendering: false,
                dilation: 0,
            };
            let Ok(rect) = fonts.glyph_raster_bounds(&params) else {
                continue;
            };
            let (w, h) = (i64::from(rect.size.width.0), i64::from(rect.size.height.0));
            if w <= 0 || h <= 0 {
                continue;
            }
            let x = (f64::from(f32::from(glyph.position.x)) * k).round() as i64
                + i64::from(rect.origin.x.0);
            let y = (f64::from(f32::from(glyph.position.y)) * k).round() as i64
                + i64::from(rect.origin.y.0);
            let at = [x, y, x + w, y + h];
            // A long line is mostly outside the window.
            let [l, t, r, b] = at.map(|value| value as f64 / k);
            if left + r < shown.0
                || left + l > shown.0 + shown.2
                || baseline + b < shown.1
                || baseline + t > shown.1 + shown.3
            {
                continue;
            }
            glyphs.push(Glyph {
                params,
                raster: rect,
                at,
            });
        }
    }
    let [r, g, b, a] = {
        let rgba = color.to_rgb();
        [rgba.r, rgba.g, rgba.b, rgba.a].map(|v| (v * 255.0).round().clamp(0.0, 255.0) as u8)
    };
    for (bounds, glyphs) in glyph_groups(glyphs) {
        let (w, h) = (bounds[2] - bounds[0], bounds[3] - bounds[1]);
        if w * h > warp_raster::MAX_PIXELS as i64 {
            eprintln!("unrenderable transformed text: a glyph exceeds raster limits");
            continue;
        }
        let rect = (
            left + bounds[0] as f64 / k,
            baseline + bounds[1] as f64 / k,
            w as f64 / k,
            h as f64 / k,
        );
        let mut key = Key(vec![0, u64::from(u32::from_be_bytes([r, g, b, a]))]);
        key.exact([k, f64::from(f32::from(line.font_size))]);
        for glyph in &glyphs {
            key.0.extend([
                glyph.params.font_id.0 as u64,
                u64::from(glyph.params.glyph_id.0),
                (glyph.at[0] - bounds[0]) as u64,
                (glyph.at[1] - bounds[1]) as u64,
            ]);
        }
        paint_warped(
            window,
            key,
            None,
            &warp,
            (rect, Sampling::Supersampled),
            Region::default(),
            || {
                let mut pixels = vec![0u8; (w * h * 4) as usize];
                for glyph in &glyphs {
                    let Ok((dimensions, bytes)) =
                        fonts.rasterize_glyph(&glyph.params, glyph.raster)
                    else {
                        continue;
                    };
                    let (gw, gh) = (
                        i64::from(dimensions.width.0),
                        i64::from(dimensions.height.0),
                    );
                    let color_glyph = bytes.len() as i64 == gw * gh * 4;
                    for row in 0..gh {
                        for column in 0..gw {
                            let dx = glyph.at[0] - bounds[0] + column;
                            let dy = glyph.at[1] - bounds[1] + row;
                            if dx < 0 || dy < 0 || dx >= w || dy >= h {
                                continue;
                            }
                            let out = ((dy * w + dx) * 4) as usize;
                            if color_glyph {
                                let source = ((row * gw + column) * 4) as usize;
                                if let Some(texel) = bytes.get(source..source + 4)
                                    && texel[3] > pixels[out + 3]
                                {
                                    pixels[out..out + 4].copy_from_slice(texel);
                                }
                            } else if let Some(&coverage) = bytes.get((row * gw + column) as usize)
                            {
                                let alpha =
                                    ((u16::from(coverage) * u16::from(a) + 127) / 255) as u8;
                                if alpha > pixels[out + 3] {
                                    pixels[out..out + 4].copy_from_slice(&[b, g, r, alpha]);
                                }
                            }
                        }
                    }
                }
                Some((Cow::Owned(pixels), w as u32, h as u32))
            },
        );
    }
}

/// One box shadow layer under the current warp (CSS Backgrounds 3 §7). The coverage is
/// the `shape` blurred by a Gaussian of standard deviation half the blur radius, then cut:
/// an outer shadow is painted only outside `cut` (the border box), an inset shadow is the
/// inverse of its `shape` (the hole) painted only inside `cut` (the padding box). Radii are
/// `(horizontal, vertical)` per corner, top-left first. Returns `false` without a warp.
/// The cut is not blurred, so it is made when the raster is resampled for the screen.
#[allow(clippy::too_many_arguments)]
pub(crate) fn shadow(
    window: &mut Window,
    shape: Bounds<Pixels>,
    shape_radii: [(f32, f32); 4],
    cut: Bounds<Pixels>,
    cut_radii: [(f32, f32); 4],
    inset: bool,
    blur: Pixels,
    color: Hsla,
) -> bool {
    let outline = |bounds: Bounds<Pixels>, radii: [(f32, f32); 4]| {
        let rect = local_rect(bounds);
        let radii = radii.map(|(x, y)| (f64::from(x), f64::from(y)));
        Outline::new(rect, radii, rounded_polygon(rect, radii))
    };
    outlined_shadow(
        window,
        outline(shape, shape_radii),
        outline(cut, cut_radii),
        inset,
        blur,
        color,
    )
}

/// The raster of a blurred shape: its local rectangle and its pixels per local px.
#[derive(Clone, Copy, Debug, PartialEq)]
struct BlurRaster {
    rect: warp_raster::Rect,
    k: f64,
}

/// `support` can be painted, `shown` is visible. The raster covers what the blur reaches
/// from the visible part. `sharpest` is the resolution of the screen.
fn blur_raster(
    support: warp_raster::Rect,
    shown: warp_raster::Rect,
    sigma: f64,
    sharpest: f64,
) -> Option<BlurRaster> {
    let pad = (3.0 * sigma).ceil();
    let left = support.0.max(shown.0 - pad);
    let top = support.1.max(shown.1 - pad);
    let width = (support.0 + support.2).min(shown.0 + shown.2 + pad) - left;
    let height = (support.1 + support.3).min(shown.1 + shown.3 + pad) - top;
    if width <= 0.0 || height <= 0.0 {
        return None;
    }
    let side = f64::from(warp_raster::MAX_DIMENSION - 1);
    // Eight pixels per standard deviation show a blur without steps.
    let k = sharpest
        .min(8.0 / sigma)
        .min(side / width)
        .min(side / height)
        .min((warp_raster::MAX_PIXELS as f64 / 1.1 / (width * height)).sqrt());
    Some(BlurRaster {
        rect: (left, top, width, height),
        k,
    })
}

/// [`shadow`] with corners of any shape.
pub(crate) fn outlined_shadow(
    window: &mut Window,
    shape: Outline,
    cut: Outline,
    inset: bool,
    blur: Pixels,
    color: Hsla,
) -> bool {
    let Some(warp) = current() else {
        return false;
    };
    let device = f64::from(window.scale_factor());
    let sigma = f64::from(f32::from(blur)).max(0.0) / 2.0;
    let rgba = color.to_rgb();
    let ink = [rgba.r, rgba.g, rgba.b, rgba.a].map(|v| (v * 255.0).round().clamp(0.0, 255.0) as u8);
    let mut key = Key(vec![
        1,
        u64::from(inset),
        u64::from(u32::from_be_bytes(ink)),
    ]);
    key.exact([sigma]);
    // The area that can receive paint. The cut is made at the resolution of the screen.
    let pad = (3.0 * sigma).ceil();
    let grown = |r: warp_raster::Rect| (r.0 - pad, r.1 - pad, r.2 + 2.0 * pad, r.3 + 2.0 * pad);
    let mut region = Region::default();
    if inset {
        region.within = Some(cut.clone());
    } else {
        region.outside = Some(cut.clone());
    }
    let sharpest = warp_raster::stretch(&warp.plane, grown(shape.rect()), warp.screen) * device;
    if sigma * sharpest < 0.2 {
        // Without a blur one texel of colour behind the outlines is the whole shadow.
        let rect = if inset { cut.rect() } else { shape.rect() };
        if inset {
            region.outside = Some(shape);
        } else {
            region.within = Some(shape);
        }
        let [r, g, b, a] = ink;
        paint_warped(
            window,
            key,
            None,
            &warp,
            (rect, Sampling::Supersampled),
            region,
            || Some((Cow::Owned(vec![b, g, r, a]), 1, 1)),
        );
        return true;
    }
    let support = grown(if inset { cut.rect() } else { shape.rect() });
    let shown = local_rect(local_mask(window));
    let Some(BlurRaster { rect, k }) = blur_raster(support, shown, sigma, sharpest.clamp(1.0, 4.0))
    else {
        return true;
    };
    if sigma * k < 0.5 {
        eprintln!("unrenderable transformed shadow: its blur is finer than the largest raster");
        return true;
    }
    let (w, h) = ((rect.2 * k).ceil() as u32, (rect.3 * k).ceil() as u32);
    let layer_rect = (rect.0, rect.1, f64::from(w) / k, f64::from(h) / k);
    key.lengths(shape.numbers((rect.0, rect.1)));
    paint_warped(
        window,
        key,
        None,
        &warp,
        (layer_rect, Sampling::Supersampled),
        region,
        || {
            let mut mask = image::GrayImage::new(w, h);
            for (column, row, value) in mask.enumerate_pixels_mut() {
                let x = rect.0 + (f64::from(column) + 0.5) / k;
                let y = rect.1 + (f64::from(row) + 0.5) / k;
                value.0[0] = if shape.contains(x, y) != inset {
                    255
                } else {
                    0
                };
            }
            let mask = image::imageops::blur(&mask, (sigma * k) as f32);
            Some((Cow::Owned(warp_raster::tint(mask.as_raw(), ink)), w, h))
        },
    );
    true
}

/// Clip `paint` to a convex local polygon (an overflow clip or a rounded box). Returns
/// `false` without painting when no warp is active, so the caller clips natively.
pub(crate) fn clip(
    window: &mut Window,
    polygon: Vec<(f64, f64)>,
    paint: &mut dyn FnMut(&mut Window),
) -> bool {
    let Some(warp) = current() else {
        return false;
    };
    if let Some((warp, bounds)) = clipped(warp, polygon) {
        with_warp(Some(warp), || {
            window.with_content_mask(Some(ContentMask { bounds }), |window| paint(window));
        });
    }
    true
}

/// The warp inside one more clip and the screen bounds of that clip, `None` when nothing
/// inside it shows. A collapsed box has an outline without an area, which hides all of its
/// content.
fn clipped(mut warp: Warp, polygon: Vec<(f64, f64)>) -> Option<(Warp, Bounds<Pixels>)> {
    // Clip polygons must be convex. A concave outline (a scooped or notched corner) clips
    // by its convex hull; the analysis reports it.
    let polygon = convex_hull(polygon);
    if !warp.visible || area(&polygon).abs() < 1e-9 {
        return None;
    }
    let shown = warp_raster::seen(&warp.plane, &polygon, warp.screen);
    let (left, top, right, bottom) =
        warp_raster::bounds_of(&warp_raster::map_all(&warp.plane, &shown))?;
    warp.clips.push(Clip {
        plane: warp.plane,
        polygon: polygon.clone(),
    });
    warp.local_clips.push(polygon);
    let bounds = Bounds::from_corners(
        point(px(left as f32), px(top as f32)),
        point(px(right as f32), px(bottom as f32)),
    );
    Some((warp, bounds))
}

/// The convex hull of a polygon's points, counter-clockwise in y-down coordinates
/// (Andrew's monotone chain).
fn convex_hull(mut points: Vec<(f64, f64)>) -> Vec<(f64, f64)> {
    points.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    points.dedup();
    if points.len() < 3 {
        return points;
    }
    let cross = |o: (f64, f64), a: (f64, f64), b: (f64, f64)| {
        (a.0 - o.0) * (b.1 - o.1) - (a.1 - o.1) * (b.0 - o.0)
    };
    let mut hull: Vec<(f64, f64)> = Vec::with_capacity(points.len() * 2);
    for pass in 0..2 {
        let start = hull.len();
        let ordered: Box<dyn Iterator<Item = &(f64, f64)>> = if pass == 0 {
            Box::new(points.iter())
        } else {
            Box::new(points.iter().rev())
        };
        for &p in ordered {
            while hull.len() >= start + 2
                && cross(hull[hull.len() - 2], hull[hull.len() - 1], p) <= 0.0
            {
                hull.pop();
            }
            hull.push(p);
        }
        hull.pop();
    }
    hull
}

// ---------------------------------------------------------------- paths

/// Build a GPUI path under the current warp. An affine warp transforms the path's points
/// before GPUI strokes it, and scales a stroke's width by the warp's area factor, which is
/// exact for rotations and equal scales. GPUI cannot map a path through a perspective
/// projection, so a projected path uses the projection's affine map at the center of
/// `area`; the analysis reports those strokes.
pub(crate) fn path(mut builder: gpui::PathBuilder, area: Bounds<Pixels>) -> Option<gpui::Path> {
    let Some(warp) = current() else {
        return builder.build().ok();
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
    builder.build().ok()
}

/// The affine map that agrees with `h` to first order at `p`.
fn tangent(h: &Homography, p: (f64, f64)) -> Option<[f64; 6]> {
    let (x, y) = p;
    let (u, v) = t::map_point(h, x, y)?;
    let [a, b, c, d] = warp_raster::jacobian(h, p)?;
    Some([a, b, c, d, u - a * x - c * y, v - b * x - d * y])
}

/// Under a warp, the filled polygons as one mapped and clipped GPUI path (`Some(None)`
/// when nothing remains); `None` without a warp, so the caller paints natively.
pub(crate) fn polygons(contours: &[Vec<(f64, f64)>]) -> Option<Option<gpui::Path>> {
    let warp = current()?;
    Some(polygon_path(&warp, contours))
}

/// Points of a GPUI polygon in local coordinates.
pub(crate) fn points(points: &[Point<Pixels>]) -> Vec<(f64, f64)> {
    points
        .iter()
        .map(|p| (f64::from(f32::from(p.x)), f64::from(f32::from(p.y))))
        .collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn an_enlarged_image_extends_or_repeats_its_edge_texels() {
        // Chrome, a 2 by 1 image as `background: … 0 0 / 40px 20px`: with `no-repeat` the
        // outer half texel is flat, while repeated tiles run into each other.
        let pixels = [1, 1, 1, 255, 2, 2, 2, 255];
        let row = |repeats| -> Vec<u8> {
            super::with_frame(&pixels, (2, 1), repeats)
                .expect("frame")
                .as_chunks::<4>()
                .0
                .iter()
                .take(4)
                .map(|texel| texel[0])
                .collect()
        };
        assert_eq!(row(false), [1, 1, 2, 2]);
        assert_eq!(row(true), [2, 1, 2, 1]);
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

    use super::*;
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
        match way(outer, node, transform, true, 1.0, screen) {
            Way::Warped(warp) => *warp,
            Way::Moved(..) => panic!("moved"),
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
        let Way::Moved(k, x, y) = way(Some(&warp), back, transform, true, 1.0, WINDOW) else {
            panic!("not upright");
        };
        assert!((k - 1.0).abs() < 1e-9 && x.abs() < 1e-9 && y.abs() < 1e-9);
        let plain = &card.children[1];
        let transform = plain.transform.as_ref().expect("transform");
        assert!(matches!(
            way(Some(&warp), plain, transform, false, 1.0, WINDOW),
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
            way(None, &node, &transform, true, 1.0, WINDOW)
        };
        assert!(matches!(way_of(30.0), Way::Moved(..)));
        assert!(matches!(way_of(30.5), Way::Warped(_)));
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
    fn a_long_line_is_split_into_rasters_that_fit() {
        // `scale(2.2, 1)` at two device px: a 991px line needs 4360 px, over the limit.
        let glyphs = (0..100)
            .map(|index| Glyph {
                params: RenderGlyphParams {
                    font_id: gpui::FontId(0),
                    glyph_id: gpui::GlyphId(index),
                    font_size: px(20.0),
                    subpixel_variant: point(0, 0),
                    scale_factor: 4.4,
                    is_emoji: false,
                    subpixel_rendering: false,
                    dilation: 0,
                },
                raster: Bounds::default(),
                at: [i64::from(index) * 44, -60, i64::from(index) * 44 + 40, 10],
            })
            .collect();
        let groups = glyph_groups(glyphs);
        assert_eq!(groups.len(), 2);
        assert_eq!(groups.iter().map(|group| group.1.len()).sum::<usize>(), 100);
        for (bounds, _) in groups {
            assert!(bounds[2] - bounds[0] <= i64::from(warp_raster::MAX_DIMENSION));
        }
    }

    #[test]
    fn a_large_blur_fits_in_one_raster() {
        // `width: 1100px; box-shadow: 0 0 30px` under `rotate(1deg)` at two device px.
        let raster = |support, shown, sigma, sharpest| {
            blur_raster(support, shown, sigma, sharpest).expect("raster")
        };
        let window = (0.0, 0.0, 1300.0, 300.0);
        let wide = raster((-45.0, 15.0, 1190.0, 190.0), window, 15.0, 2.0);
        assert!(wide.rect.2 * wide.k <= f64::from(warp_raster::MAX_DIMENSION));
        assert!(wide.k * 15.0 >= 2.0);
        // Only what can reach the window is made.
        let huge = raster((-1e5, 0.0, 2e5, 100.0), window, 1.0, 2.0);
        assert_eq!((huge.rect.0, huge.rect.2), (-3.0, 1306.0));
        assert_eq!(huge.k, 2.0);
        assert!(blur_raster((2000.0, 0.0, 10.0, 10.0), window, 1.0, 2.0).is_none());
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
    fn the_raster_cache_keeps_to_its_pixel_budget() {
        let mut cache = Cache::default();
        let image = || {
            let pixels = image::RgbaImage::new(1, 1);
            Arc::new(RenderImage::new(smallvec::SmallVec::from_elem(
                image::Frame::new(pixels),
                1,
            )))
        };
        // A rotated 1440 by 900 image at two device px, once per step of a pan.
        let mut dropped = 0;
        for step in 0..200 {
            cache.get(&Key(vec![0]));
            let extent = [0, 0, 2880, 1800];
            dropped += cache
                .insert(Key(vec![step]), None, vec![(image(), extent)])
                .len();
            assert!(cache.pixels <= CACHED_PIXELS);
        }
        assert_eq!(dropped + cache.entries.len(), 200);
        // The entry that every step used is still there.
        assert!(cache.get(&Key(vec![0])).is_some());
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
