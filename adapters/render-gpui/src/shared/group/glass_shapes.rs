//! The outlines of glass surfaces: a rounded box alone, the box around the surfaces of one
//! `materialUnion`, and surfaces nearer than the `materialUnionDistance` of their container,
//! whose outlines flow into each other.
//!
//! Measured with SwiftUI on macOS 26.5: two surfaces touch at half the distance, and the
//! outline between them is the smooth minimum `min(a, b) - max(k - |a - b|, 0)² / 4k` of the
//! distances to both. `k` is the distance of the container where the outlines face each other,
//! and less by the angle between them, down to nothing where they look the same way.

use super::{glass::Glass, plan::own};
use crate::shared::{
    painter::SharedPainter,
    radii::elliptical_radii,
    style_values::{Rect, frame, length_px_value},
    surface_light::{Outline, quoted},
};
use dui_layout::BoxNode;
use gpui::{Pixels, Point, px};
use std::collections::BTreeMap;

/// One rounded box, in the pixels layout counts in.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Part {
    area: Rect,
    /// The radii from the top left corner on, clockwise.
    corners: [f32; 4],
}

impl Part {
    /// The distance to the outline, negative inside, and the direction out of it.
    fn distance(&self, (x, y): (f32, f32)) -> (f32, [f32; 2]) {
        let size = self.area.size;
        let outline = Outline {
            size: (f32::from(size.width), f32::from(size.height)),
            corners: self.corners,
            pixel: 1.0,
        };
        let origin = self.area.origin;
        outline.distance((x - f32::from(origin.x), y - f32::from(origin.y)))
    }
}

/// The surfaces that are drawn as one.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Joined {
    parts: Vec<Part>,
    /// How near two parts are when they start to flow together.
    reach: f32,
}

impl Joined {
    /// The surfaces moved by `-offset`.
    pub(super) fn moved(&self, offset: Point<Pixels>) -> Self {
        let mut moved = self.clone();
        for part in &mut moved.parts {
            part.area = part.area - offset;
        }
        moved
    }

    /// The box around the surfaces.
    pub(super) fn bounds(&self) -> Rect {
        self.parts
            .iter()
            .map(|part| part.area)
            .reduce(|all, area| all.union(&area))
            .unwrap_or_default()
    }

    /// The distance to the outline, negative inside, and the direction out of it.
    pub(super) fn distance(&self, at: (f32, f32)) -> (f32, [f32; 2]) {
        let mut parts = self.parts.iter().map(|part| part.distance(at));
        let Some(first) = parts.next() else {
            return (f32::MAX, [0.0, 0.0]);
        };
        let (distance, out) = parts.fold(first, |a, b| self.merged(a, b));
        let length = out[0].hypot(out[1]);
        let out = if length > 0.0 {
            out.map(|part| part / length)
        } else {
            out
        };
        (distance, out)
    }

    /// The smooth minimum of two distances, and its direction.
    fn merged(&self, a: (f32, [f32; 2]), b: (f32, [f32; 2])) -> (f32, [f32; 2]) {
        let (near, far) = if a.0 <= b.0 { (a, b) } else { (b, a) };
        let facing = (near.1[0] * far.1[0] + near.1[1] * far.1[1]).clamp(-1.0, 1.0);
        let reach = self.reach * facing.acos() / std::f32::consts::PI;
        let over = reach - (far.0 - near.0);
        if reach <= 0.0 || over <= 0.0 {
            return near;
        }
        let share = over / (2.0 * reach);
        let mix = |axis: usize| near.1[axis] * (1.0 - share) + far.1[axis] * share;
        (near.0 - over * over / (4.0 * reach), [mix(0), mix(1)])
    }
}

/// A glass surface found in the tree.
struct Found {
    /// The box that draws it: the first of its surfaces.
    id: String,
    glass: Glass,
    union: Option<String>,
    /// The nearest container that joins surfaces, and its distance.
    container: Option<(String, f32)>,
    joined: Joined,
}

impl Found {
    /// Whether the two are one surface or start to flow together.
    fn meets(&self, other: &Self) -> bool {
        if self.glass != other.glass || self.container != other.container {
            return false;
        }
        let reach = self.joined.reach;
        self.joined.parts.iter().any(|part| {
            let near = part.area.dilate(px(reach));
            other
                .joined
                .parts
                .iter()
                .any(|other| near.intersects(&other.area))
        })
    }
}

/// The outline each box of a tree draws glass in. A glass box that is not in it is drawn by
/// the box it is joined to.
pub(super) type Outlines = BTreeMap<String, Joined>;

fn collect(
    painter: &SharedPainter<'_>,
    node: &BoxNode,
    container: Option<&(String, f32)>,
    found: &mut Vec<Found>,
) {
    let values = own(painter, node);
    let spacing = values
        .and_then(|values| length_px_value(values, "materialUnionDistance"))
        .map(|distance| (node.id.clone(), distance * painter.css_pixel(&node.id)));
    let container = spacing.as_ref().or(container);
    if let Some(values) = values
        && let Some(glass) = Glass::of(values)
    {
        let area = frame(node);
        let part = Part {
            area,
            corners: elliptical_radii(&painter.values(node), area).across(),
        };
        found.push(Found {
            id: node.id.clone(),
            glass,
            union: quoted(values, "materialUnion").map(str::to_owned),
            container: container.cloned(),
            joined: Joined {
                parts: vec![part],
                reach: container.map_or(0.0, |(_, distance)| *distance),
            },
        });
    }
    for child in &node.children {
        collect(painter, child, container, found);
    }
}

/// The surfaces of one union become the box around them, with the corners of the first.
fn unite(found: Vec<Found>) -> Vec<Found> {
    let mut united: Vec<Found> = Vec::new();
    for one in found {
        let same = united.iter_mut().find(|other| {
            one.union.is_some() && one.union == other.union && one.glass == other.glass
        });
        match same {
            Some(other) => {
                let area = other.joined.bounds().union(&one.joined.bounds());
                for part in &mut other.joined.parts {
                    part.area = area;
                }
            }
            None => united.push(one),
        }
    }
    united
}

/// The outlines of the glass in the tree of `root`.
pub(super) fn outlines(painter: &SharedPainter<'_>, root: &BoxNode) -> Outlines {
    let mut found = Vec::new();
    collect(painter, root, None, &mut found);
    let mut groups: Vec<Found> = Vec::new();
    for mut one in unite(found) {
        // The new surface may join several groups that were apart until now.
        let (near, mut apart): (Vec<_>, Vec<_>) =
            groups.into_iter().partition(|group| group.meets(&one));
        let mut parts = Vec::new();
        for group in near {
            if parts.is_empty() {
                one.id = group.id;
            }
            parts.extend(group.joined.parts);
        }
        parts.append(&mut one.joined.parts);
        one.joined.parts = parts;
        apart.push(one);
        groups = apart;
    }
    groups
        .into_iter()
        .map(|group| (group.id, group.joined))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{Bounds, point, size};

    fn boxes(areas: &[[f32; 4]], radius: f32, reach: f32) -> Joined {
        let part = |[x, y, width, height]: [f32; 4]| Part {
            area: Bounds {
                origin: point(px(x), px(y)),
                size: size(px(width), px(height)),
            },
            corners: [radius; 4],
        };
        Joined {
            parts: areas.iter().copied().map(part).collect(),
            reach,
        }
    }

    /// Two boxes 70 by 60 with a gap of 20 in a `GlassEffectContainer`, measured on macOS.
    #[test]
    fn surfaces_touch_at_half_the_distance_of_their_container() {
        let gap = |reach: f32| {
            let pair = boxes(
                &[[0.0, 0.0, 70.0, 60.0], [90.0, 0.0, 70.0, 60.0]],
                16.0,
                reach,
            );
            pair.distance((80.0, 30.0)).0
        };
        assert_eq!(gap(0.0), 10.0);
        assert!((gap(20.0) - 5.0).abs() < 1e-4);
        assert!(gap(40.0).abs() < 1e-4);
        assert!(gap(60.0) < 0.0);
        // At 30 the sides bulge by a little more than a point.
        let pair = boxes(
            &[[0.0, 0.0, 70.0, 60.0], [90.0, 0.0, 70.0, 60.0]],
            16.0,
            30.0,
        );
        assert!(pair.distance((71.0, 30.0)).0 < 0.0);
        assert!(pair.distance((71.6, 30.0)).0 > 0.0);
        // The neck between them at 60 is 7 points less high than the surfaces.
        let pair = boxes(
            &[[0.0, 0.0, 70.0, 60.0], [90.0, 0.0, 70.0, 60.0]],
            16.0,
            60.0,
        );
        assert!(pair.distance((80.0, 6.0)).0 > 0.0);
        assert!(pair.distance((80.0, 7.0)).0 < 0.0);
    }
}
