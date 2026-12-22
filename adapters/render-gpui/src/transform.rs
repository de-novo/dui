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
//! Stroked paths (dashed borders, wavy decorations) keep GPUI's uniform stroke width under
//! a warp, which is exact for rotations and equal scales; the analysis reports the other
//! cases.

use crate::warp_raster::{self, Layer, Region};
use dui_layout::BoxNode;
use dui_layout::transform::{self as t, BoxTransform, Homography, Matrix4};
use gpui::{
    App, Bounds, ContentMask, Corners, Hsla, Pixels, Point, RenderImage, ShapedLine, TextAlign,
    Window, point, px, size,
};
use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Clone)]
struct Warp {
    depth: Matrix4,
    plane: Homography,
    /// Convex clip polygons in the coordinates of the subtree being painted.
    clips: Vec<Vec<(f64, f64)>>,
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

/// Paint the plane `target` of the context rooted at `root` alone.
pub(crate) fn with_plane(root: &BoxNode, order: &[String], target: &str, paint: impl FnOnce()) {
    let mut path = Vec::new();
    if !path_to(root, target, &mut path) {
        return;
    }
    ROUTES.with(|routes| {
        routes.borrow_mut().push(Route {
            root: root.id.clone(),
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
    let transformed = match values.get("transform") {
        Some(crate::RValue::Transforms(serde_json::Value::Array(operations))) => {
            !operations.is_empty()
        }
        Some(_) => true,
        None => false,
    };
    let perspective = values.contains_key("perspectiveDistance")
        && keyword("perspectiveDistance") != Some("none");
    let motion = values.contains_key("offsetPath") && keyword("offsetPath") != Some("none");
    transformed || perspective || motion || keyword("transformDepthMode") == Some("shared")
}

/// Whether paint is currently mapped through a warp.
pub(crate) fn active() -> bool {
    WARP.with(|warp| warp.borrow().is_some())
}

/// The factor a warp stretches local lengths by near `rect`, at least one. Rasters made
/// before painting (SVG drawings) use it to keep their resolution.
pub(crate) fn raster_stretch(rect: Bounds<Pixels>) -> f32 {
    current().map_or(1.0, |warp| {
        warp_raster::stretch(&warp.plane, local_rect(rect)).max(1.0) as f32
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

/// Paint a transformed box. `paint` paints the box and its subtree, untransformed, with the
/// given painter length scale. `through` is a pass to a plane inside the box, which has its
/// own back face.
pub(crate) fn paint(
    node: &BoxNode,
    transform: &BoxTransform,
    through: bool,
    scale: f32,
    window: &mut Window,
    cx: &mut App,
    paint: impl FnOnce(&BoxNode, f32, &mut Window, &mut App),
) {
    if transform.back_face_hidden && !through {
        return;
    }
    let local = scaled(&transform.local, f64::from(scale));
    let step = t::around(&local, node.x, node.y, 0.0);
    let outer = current();
    let base = outer.as_ref().map_or(t::IDENTITY, |warp| warp.depth);
    let flatten = if transform.shares_depth {
        t::IDENTITY
    } else {
        FLATTEN
    };
    let total = t::multiply(&t::multiply(&base, &flatten), &step);
    let plane = t::plane(&total);
    let children_share = node.children.iter().any(|child| {
        child
            .transform
            .as_ref()
            .is_some_and(|transform| transform.shares_depth)
    });
    let outer_clips = outer.as_ref().is_some_and(|warp| !warp.clips.is_empty());
    if let Some((k, x, y)) = similarity(&plane)
        && (planar(&total) || !children_share)
        && !outer_clips
    {
        let mut moved = node.clone();
        moved.transform = None;
        crate::shared::project(&mut moved, point(px(x as f32), px(y as f32)), k);
        // Descendant transforms conjugate by the new painter scale when they paint.
        with_warp(None, || paint(&moved, scale * k as f32, window, cx));
        return;
    }
    // Outer clip polygons are in the parent's coordinates; bring them into this box's.
    let clips = match &outer {
        Some(warp) if !warp.clips.is_empty() => {
            let Some(inverse) = warp_raster::invert(&t::plane(&t::multiply(&flatten, &step)))
            else {
                return;
            };
            warp.clips
                .iter()
                .map(|polygon| {
                    polygon
                        .iter()
                        .filter_map(|&(x, y)| t::map_point(&inverse, x, y))
                        .collect::<Vec<_>>()
                })
                .collect()
        }
        _ => Vec::new(),
    };
    // A plane seen edge-on paints nothing.
    if warp_raster::invert(&plane).is_none() {
        return;
    }
    with_warp(
        Some(Warp {
            depth: total,
            plane,
            clips,
        }),
        || paint(node, scale, window, cx),
    );
}

/// The content mask in local coordinates, for culling: the bounds of the screen mask
/// mapped back through the warp, or unbounded when part of it is behind the viewer.
pub(crate) fn local_mask(window: &Window) -> Bounds<Pixels> {
    let mask = window.content_mask().bounds;
    let Some(warp) = current() else {
        return mask;
    };
    let unbounded = Bounds {
        origin: point(px(-1.0e7), px(-1.0e7)),
        size: size(px(2.0e7), px(2.0e7)),
    };
    let Some(inverse) = warp_raster::invert(&warp.plane) else {
        return unbounded;
    };
    let (x, y, w, h) = local_rect(mask);
    let corners = [(x, y), (x + w, y), (x + w, y + h), (x, y + h)]
        .iter()
        .map(|&(x, y)| t::map_point(&inverse, x, y))
        .collect::<Option<Vec<_>>>();
    // A point behind the viewer maps through the inverse to a finite point that does not
    // bound the visible region.
    let in_front = corners.as_ref().is_some_and(|corners| {
        corners
            .iter()
            .all(|&(x, y)| t::map_point(&warp.plane, x, y).is_some())
    }) && t::affine(&warp.plane).is_some();
    match corners {
        Some(corners) if in_front => {
            let min_x = corners.iter().map(|p| p.0).fold(f64::INFINITY, f64::min);
            let max_x = corners
                .iter()
                .map(|p| p.0)
                .fold(f64::NEG_INFINITY, f64::max);
            let min_y = corners.iter().map(|p| p.1).fold(f64::INFINITY, f64::min);
            let max_y = corners
                .iter()
                .map(|p| p.1)
                .fold(f64::NEG_INFINITY, f64::max);
            Bounds::from_corners(
                point(px(min_x as f32), px(min_y as f32)),
                point(px(max_x as f32), px(max_y as f32)),
            )
        }
        _ => unbounded,
    }
}

/// Paint with a rectangular local mask: natively without a warp, as a clip polygon under
/// one.
pub(crate) fn with_mask(
    window: &mut Window,
    rect: Bounds<Pixels>,
    paint: &mut dyn FnMut(&mut Window),
) {
    let (x, y, w, h) = local_rect(rect);
    let polygon = vec![(x, y), (x + w, y), (x + w, y + h), (x, y + h)];
    if !clip(window, polygon, paint) {
        window.with_content_mask(Some(ContentMask { bounds: rect }), |window| paint(window));
    }
}

fn mask_rect(window: &Window) -> warp_raster::Rect {
    local_rect(window.content_mask().bounds)
}

// ---------------------------------------------------------------- polygons

/// Clip a polygon by a convex polygon (Sutherland–Hodgman). Each contour of a filled shape
/// is clipped on its own; inside the clip the winding numbers are unchanged, so the fill
/// rule still holds.
fn clip_polygon(subject: &[(f64, f64)], clip: &[(f64, f64)]) -> Vec<(f64, f64)> {
    if clip.len() < 3 {
        return subject.to_vec();
    }
    // Orient the clip counter-clockwise in y-down coordinates.
    let area: f64 = clip
        .iter()
        .zip(clip.iter().cycle().skip(1))
        .map(|(a, b)| a.0 * b.1 - b.0 * a.1)
        .sum();
    let mut clip = clip.to_vec();
    if area < 0.0 {
        clip.reverse();
    }
    let mut output = subject.to_vec();
    for index in 0..clip.len() {
        if output.is_empty() {
            break;
        }
        let a = clip[index];
        let b = clip[(index + 1) % clip.len()];
        let inside = |p: (f64, f64)| (b.0 - a.0) * (p.1 - a.1) - (b.1 - a.1) * (p.0 - a.0) >= 0.0;
        let intersect = |p: (f64, f64), q: (f64, f64)| {
            let (dx, dy) = (q.0 - p.0, q.1 - p.1);
            let (ex, ey) = (b.0 - a.0, b.1 - a.1);
            let denominator = dx * ey - dy * ex;
            if denominator.abs() < 1e-12 {
                return p;
            }
            let s = ((a.0 - p.0) * ey - (a.1 - p.1) * ex) / denominator;
            (p.0 + s * dx, p.1 + s * dy)
        };
        let input = std::mem::take(&mut output);
        for (i, &current) in input.iter().enumerate() {
            let previous = input[(i + input.len() - 1) % input.len()];
            match (inside(current), inside(previous)) {
                (true, true) => output.push(current),
                (true, false) => {
                    output.push(intersect(previous, current));
                    output.push(current);
                }
                (false, true) => output.push(intersect(previous, current)),
                (false, false) => {}
            }
        }
    }
    output
}

/// Contours are filled by the even-odd rule, GPUI's default, so an outer and an inner
/// contour make a ring.
fn polygon_path(warp: &Warp, contours: &[Vec<(f64, f64)>]) -> Option<gpui::Path> {
    let mut builder = gpui::PathBuilder::fill();
    let mut any = false;
    for contour in contours {
        let mut points = contour.clone();
        for clip in &warp.clips {
            points = clip_polygon(&points, clip);
        }
        let mapped = points
            .iter()
            .filter_map(|&(x, y)| t::map_point(&warp.plane, x, y))
            .collect::<Vec<_>>();
        if mapped.len() < 3 || mapped.len() != points.len() {
            continue;
        }
        builder.move_to(point(px(mapped[0].0 as f32), px(mapped[0].1 as f32)));
        for &(x, y) in &mapped[1..] {
            builder.line_to(point(px(x as f32), px(y as f32)));
        }
        builder.close();
        any = true;
    }
    if any { builder.build().ok() } else { None }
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
    let Some(warp) = current() else {
        let _ = window.paint_image(bounds, image_bounds, corners, image, 0, false);
        return;
    };
    let radii = circular(corners).map(|(r, _)| r);
    let key = Key::new(
        Arc::as_ptr(&image) as usize,
        &warp,
        &[
            local_rect(bounds),
            local_rect(image_bounds),
            mask_rect(window),
        ],
        &radii,
    );
    let region = Region {
        rounded: Some((local_rect(bounds), radii)),
        polygons: warp.clips.clone(),
    };
    let source = image.clone();
    paint_warped(
        window,
        key,
        Some(image),
        &warp,
        local_rect(image_bounds),
        &region,
        || {
            let size = source.size(0);
            let bytes = source.as_bytes(0)?.to_vec();
            Some((Cow::Owned(bytes), size.width.0 as u32, size.height.0 as u32))
        },
    );
}

#[derive(Hash, PartialEq, Eq, Clone)]
struct Key(Vec<u64>);

impl Key {
    fn new(id: usize, warp: &Warp, rects: &[warp_raster::Rect], extra: &[f64]) -> Self {
        let mut parts = vec![id as u64];
        for row in &warp.plane {
            parts.extend(row.iter().map(|value| value.to_bits()));
        }
        for polygon in &warp.clips {
            parts.extend(polygon.iter().flat_map(|p| [p.0.to_bits(), p.1.to_bits()]));
        }
        for rect in rects {
            parts.extend([rect.0, rect.1, rect.2, rect.3].map(f64::to_bits));
        }
        parts.extend(extra.iter().map(|value| value.to_bits()));
        Self(parts)
    }
}

#[derive(Default)]
struct Cache {
    tick: u64,
    /// Each entry keeps its source image alive, so a key naming a source by address can
    /// never match a later image at the same address.
    entries: HashMap<Key, Entry>,
}

struct Entry {
    tick: u64,
    _source: Option<Arc<RenderImage>>,
    warped: Option<(Arc<RenderImage>, Bounds<Pixels>)>,
}

const CACHED: usize = 256;

/// Paint the warped raster of a layer covering the local `rect`. `pixels` makes the
/// layer's straight-alpha BGRA pixels and size only when the cache has no result yet.
fn paint_warped<'a>(
    window: &mut Window,
    key: Key,
    source: Option<Arc<RenderImage>>,
    warp: &Warp,
    rect: warp_raster::Rect,
    region: &Region,
    pixels: impl FnOnce() -> Option<(Cow<'a, [u8]>, u32, u32)>,
) {
    let device = f64::from(window.scale_factor());
    let mask = mask_rect(window);
    let mut key = key;
    key.0.push(device.to_bits());
    let cached = CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        cache.tick += 1;
        let tick = cache.tick;
        cache.entries.get_mut(&key).map(|entry| {
            entry.tick = tick;
            entry.warped.clone()
        })
    });
    let entry = match cached {
        Some(entry) => entry,
        None => {
            let entry = pixels().and_then(|(pixels, width, height)| {
                let layer = Layer {
                    pixels: &pixels,
                    width,
                    height,
                    rect,
                };
                warp_raster::warp(&layer, &warp.plane, region, mask, device)
            });
            let entry = entry.and_then(|warped| {
                let bounds = Bounds {
                    origin: point(
                        px((warped.x as f64 / device) as f32),
                        px((warped.y as f64 / device) as f32),
                    ),
                    size: size(
                        px((f64::from(warped.width) / device) as f32),
                        px((f64::from(warped.height) / device) as f32),
                    ),
                };
                Some((warp_raster::render_image(warped)?, bounds))
            });
            let evicted = CACHE.with(|cache| {
                let mut cache = cache.borrow_mut();
                let evicted = if cache.entries.len() >= CACHED {
                    let oldest = cache
                        .entries
                        .iter()
                        .min_by_key(|(_, entry)| entry.tick)
                        .map(|(key, _)| key.clone());
                    oldest.and_then(|key| cache.entries.remove(&key))
                } else {
                    None
                };
                let tick = cache.tick;
                cache.entries.insert(
                    key,
                    Entry {
                        tick,
                        _source: source,
                        warped: entry.clone(),
                    },
                );
                evicted
            });
            if let Some(Entry {
                warped: Some((image, _)),
                ..
            }) = evicted
            {
                let _ = window.drop_image(image);
            }
            entry
        }
    };
    if let Some((image, bounds)) = entry {
        let _ = window.paint_image(bounds, bounds, Corners::default(), image, 0, false);
    }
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
    let raster = (warp_raster::stretch(&warp.plane, extent) * device).clamp(1.0, 16.0) as f32;
    let mut glyphs = Vec::new();
    let mut bounds = (i64::MAX, i64::MAX, i64::MIN, i64::MIN);
    for run in &line.runs {
        for glyph in &run.glyphs {
            let params = gpui::RenderGlyphParams {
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
            let x = (f64::from(f32::from(glyph.position.x)) * f64::from(raster)).round() as i64
                + i64::from(rect.origin.x.0);
            let y = (f64::from(f32::from(glyph.position.y)) * f64::from(raster)).round() as i64
                + i64::from(rect.origin.y.0);
            bounds = (
                bounds.0.min(x),
                bounds.1.min(y),
                bounds.2.max(x + w),
                bounds.3.max(y + h),
            );
            glyphs.push((params, rect, x, y));
        }
    }
    if glyphs.is_empty() {
        return;
    }
    let (w, h) = (bounds.2 - bounds.0, bounds.3 - bounds.1);
    if w <= 0
        || h <= 0
        || w > i64::from(warp_raster::MAX_DIMENSION)
        || h > i64::from(warp_raster::MAX_DIMENSION)
        || (w * h) as usize > warp_raster::MAX_PIXELS
    {
        return;
    }
    let [r, g, b, a] = {
        let rgba = color.to_rgb();
        [rgba.r, rgba.g, rgba.b, rgba.a].map(|v| (v * 255.0).round().clamp(0.0, 255.0) as u8)
    };
    let k = f64::from(raster);
    let rect = (
        left + bounds.0 as f64 / k,
        baseline + bounds.1 as f64 / k,
        w as f64 / k,
        h as f64 / k,
    );
    let mut extra = vec![
        f64::from(raster),
        f64::from(u32::from_be_bytes([r, g, b, a])),
    ];
    for (params, _, x, y) in &glyphs {
        extra.extend([
            params.font_id.0 as f64,
            f64::from(params.glyph_id.0),
            *x as f64,
            *y as f64,
        ]);
    }
    let key = Key::new(
        0,
        &warp,
        &[rect, local_rect(window.content_mask().bounds)],
        &extra,
    );
    let region = Region {
        rounded: None,
        polygons: warp.clips.clone(),
    };
    paint_warped(window, key, None, &warp, rect, &region, || {
        let mut pixels = vec![0u8; (w * h * 4) as usize];
        for (params, rect, x, y) in &glyphs {
            let Ok((dimensions, bytes)) = fonts.rasterize_glyph(params, *rect) else {
                continue;
            };
            let (gw, gh) = (
                i64::from(dimensions.width.0),
                i64::from(dimensions.height.0),
            );
            let color_glyph = bytes.len() as i64 == gw * gh * 4;
            for row in 0..gh {
                for column in 0..gw {
                    let (dx, dy) = (x - bounds.0 + column, y - bounds.1 + row);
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
                    } else if let Some(&coverage) = bytes.get((row * gw + column) as usize) {
                        let alpha = ((u16::from(coverage) * u16::from(a) + 127) / 255) as u8;
                        if alpha > pixels[out + 3] {
                            pixels[out..out + 4].copy_from_slice(&[b, g, r, alpha]);
                        }
                    }
                }
            }
        }
        Some((Cow::Owned(pixels), w as u32, h as u32))
    });
}

/// One box shadow layer under the current warp (CSS Backgrounds 3 §7). The coverage is
/// the `shape` blurred by a Gaussian of standard deviation half the blur radius, then cut:
/// an outer shadow is painted only outside `cut` (the border box), an inset shadow is the
/// inverse of its `shape` (the hole) painted only inside `cut` (the padding box). Radii are
/// `(horizontal, vertical)` per corner, top-left first. Returns `false` without a warp.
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
    let Some(warp) = current() else {
        return false;
    };
    let device = f64::from(window.scale_factor());
    let sigma = f64::from(f32::from(blur)).max(0.0) / 2.0;
    let pad = (3.0 * sigma).ceil();
    let shape = local_rect(shape);
    let cut = local_rect(cut);
    // The area that can receive paint.
    let area = if inset {
        cut
    } else {
        (
            shape.0 - pad,
            shape.1 - pad,
            shape.2 + 2.0 * pad,
            shape.3 + 2.0 * pad,
        )
    };
    if area.2 <= 0.0 || area.3 <= 0.0 {
        return true;
    }
    let k = (warp_raster::stretch(&warp.plane, area) * device).clamp(1.0, 4.0);
    // An inset hole is blurred from outside the padding box too.
    let margin = if inset { pad } else { 0.0 };
    let (w, h) = (
        ((area.2 + 2.0 * margin) * k).ceil() as u32,
        ((area.3 + 2.0 * margin) * k).ceil() as u32,
    );
    if w == 0 || h == 0 || w > 2048 || h > 2048 {
        return true;
    }
    let origin = (area.0 - margin, area.1 - margin);
    let pairs = |r: [(f32, f32); 4]| r.map(|(x, y)| (f64::from(x), f64::from(y)));
    let rgba = color.to_rgb();
    let ink = [rgba.r, rgba.g, rgba.b, rgba.a].map(|v| (v * 255.0).round().clamp(0.0, 255.0) as u8);
    let layer_rect = (origin.0, origin.1, f64::from(w) / k, f64::from(h) / k);
    let mut extra = vec![
        sigma,
        f64::from(inset as u8),
        f64::from(u32::from_be_bytes(ink)),
    ];
    extra.extend([
        shape.0, shape.1, shape.2, shape.3, cut.0, cut.1, cut.2, cut.3,
    ]);
    extra.extend(
        shape_radii
            .iter()
            .chain(&cut_radii)
            .flat_map(|&(x, y)| [f64::from(x), f64::from(y)]),
    );
    let key = Key::new(
        1,
        &warp,
        &[layer_rect, local_rect(window.content_mask().bounds)],
        &extra,
    );
    let region = Region {
        rounded: None,
        polygons: warp.clips.clone(),
    };
    paint_warped(window, key, None, &warp, layer_rect, &region, || {
        let outline = rounded_polygon(shape, pairs(shape_radii));
        let cut_outline = rounded_polygon(cut, pairs(cut_radii));
        let at = |column: u32, row: u32| {
            (
                origin.0 + (f64::from(column) + 0.5) / k,
                origin.1 + (f64::from(row) + 0.5) / k,
            )
        };
        let mut mask = image::GrayImage::new(w, h);
        for (column, row, value) in mask.enumerate_pixels_mut() {
            let (x, y) = at(column, row);
            let inside =
                shape.2 > 0.0 && shape.3 > 0.0 && warp_raster::inside_convex(&outline, x, y);
            value.0[0] = if inside != inset { 255 } else { 0 };
        }
        let mut mask = if sigma * k >= 0.2 {
            image::imageops::blur(&mask, (sigma * k) as f32)
        } else {
            mask
        };
        for (column, row, value) in mask.enumerate_pixels_mut() {
            let (x, y) = at(column, row);
            if warp_raster::inside_convex(&cut_outline, x, y) != inset {
                value.0[0] = 0;
            }
        }
        let pixels = warp_raster::tint(mask.as_raw(), ink);
        Some((Cow::Owned(pixels), w, h))
    });
    true
}

/// Clip `paint` to a convex local polygon (an overflow clip or a rounded box). Returns
/// `false` without painting when no warp is active, so the caller clips natively.
pub(crate) fn clip(
    window: &mut Window,
    polygon: Vec<(f64, f64)>,
    paint: &mut dyn FnMut(&mut Window),
) -> bool {
    let Some(mut warp) = current() else {
        return false;
    };
    // Clip polygons must be convex. A concave outline (a scooped or notched corner) clips
    // by its convex hull; the analysis reports it.
    let polygon = convex_hull(polygon);
    let mapped = polygon
        .iter()
        .filter_map(|&(x, y)| t::map_point(&warp.plane, x, y))
        .collect::<Vec<_>>();
    if mapped.len() != polygon.len() || mapped.is_empty() {
        return true;
    }
    let min_x = mapped.iter().map(|p| p.0).fold(f64::INFINITY, f64::min);
    let max_x = mapped.iter().map(|p| p.0).fold(f64::NEG_INFINITY, f64::max);
    let min_y = mapped.iter().map(|p| p.1).fold(f64::INFINITY, f64::min);
    let max_y = mapped.iter().map(|p| p.1).fold(f64::NEG_INFINITY, f64::max);
    let bounds = Bounds::from_corners(
        point(px(min_x as f32), px(min_y as f32)),
        point(px(max_x as f32), px(max_y as f32)),
    );
    warp.clips.push(polygon);
    with_warp(Some(warp), || {
        window.with_content_mask(Some(ContentMask { bounds }), |window| paint(window));
    });
    true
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
    let [a, b, c, d, e, f] = match t::affine(&warp.plane) {
        Some(affine) => affine,
        None => {
            let (x, y, w, h) = local_rect(area);
            tangent(&warp.plane, (x + w / 2.0, y + h / 2.0))?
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
    let w = h[2][0] * x + h[2][1] * y + h[2][2];
    if w <= 0.0 {
        return None;
    }
    let (u, v) = t::map_point(h, x, y)?;
    // d(u)/dx = (h00 - u h20) / w, and so on.
    let a = (h[0][0] - u * h[2][0]) / w;
    let b = (h[1][0] - v * h[2][0]) / w;
    let c = (h[0][1] - u * h[2][1]) / w;
    let d = (h[1][1] - v * h[2][1]) / w;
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
            with_plane(&tree, &order, target, || {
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
    fn transforms_perspective_preserve_3d_and_motion_paths_form_stacking_contexts() {
        use crate::RValue;
        let values = |entries: &[(&str, RValue)]| {
            entries
                .iter()
                .map(|(name, value)| ((*name).to_owned(), value.clone()))
                .collect::<std::collections::BTreeMap<_, _>>()
        };
        let keyword = |value: &str| RValue::Keyword(value.into());
        let ops = |list: serde_json::Value| RValue::Transforms(list);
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
            ops(serde_json::json!({"kind":"clipShape","clips":[]}))
        )])));
        assert!(!forms_stacking_context(&values(&[(
            "offsetPath",
            keyword("none")
        )])));
    }

    use super::*;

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
