//! Planes of 3D rendering contexts and their depth order: one pass per plane, back to front, as
//! layout ordered them (CSS Transforms 2 §6).

use super::Clip;
use crate::warp_raster::Rect;
use dui_layout::BoxNode;
use dui_layout::transform as t;
use std::cell::RefCell;

thread_local! {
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
    /// The box of the plane.
    plane: Rect,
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

/// The box `target` inside `node`, with the ids on the way to it.
fn path_to<'a>(node: &'a BoxNode, target: &str, path: &mut Vec<String>) -> Option<&'a BoxNode> {
    path.push(node.id.clone());
    if node.id == target {
        return Some(node);
    }
    let found = (node.children.iter()).find_map(|child| path_to(child, target, path));
    if found.is_none() {
        path.pop();
    }
    found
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
    let Some(plane) = path_to(root, target, &mut path) else {
        return;
    };
    let plane = (plane.x, plane.y, plane.width, plane.height);
    ROUTES.with(|routes| {
        routes.borrow_mut().push(Route {
            root: root.id.clone(),
            clip,
            plane,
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
pub(super) fn pass_clip(node: &BoxNode, scale: f64) -> Option<Clip> {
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

/// Whether these corners, at any scale, are those of a plane that is painted in parts.
pub(super) fn is_cut_plane(corners: &[(f64, f64)]) -> bool {
    let Some(&[first, _, last, _]) = corners.first_chunk::<4>().filter(|_| corners.len() == 4)
    else {
        return false;
    };
    ROUTES.with(|routes| {
        let routes = routes.borrow();
        let cut = |route: &&Route| route.at_target && route.clip.is_some();
        routes.last().filter(cut).is_some_and(|route| {
            let (x, y, width, height) = route.plane;
            let scale = (last.0 - first.0) / width;
            let near = |a: f64, b: f64| (a - b * scale).abs() < 1e-3;
            near(first.0, x)
                && near(first.1, y)
                && near(last.0, x + width)
                && near(last.1, y + height)
        })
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

/// Whether a plane shares its 3D rendering context with planes inside it.
pub(crate) fn holds_planes(node: &BoxNode) -> bool {
    node.children.iter().any(|child| {
        child
            .transform
            .as_ref()
            .is_some_and(|transform| transform.shares_depth)
    })
}
