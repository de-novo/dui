//! What a layout of the moment tells about boxes among others: where they lie, and how much
//! room those before a held one leave for it.

use crate::motion::defaults;
use crate::motion::moment::{LaidOutBox, Moment, Places};
use crate::motion::sample::{Stage, own_style, screen};
use crate::source_model::animation::GeometryChange;
use crate::source_model::{
    Node, SourceModel, StyleDeclaration, StyleProperty as P, StyleValue as V,
};
use std::collections::{BTreeMap, BTreeSet};

/// What the boxes in the same row or column take of the size that a held one could have.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Taken {
    /// The width in a row, or else the height.
    pub across: bool,
    /// In pixels, with the space in between.
    pub before: f64,
    /// The space between it and the next box.
    pub gap: f64,
}

/// The boxes that layout gives the nodes in this moment. `layout` lays a screen out, once, or
/// twice where a held box shares a row or a column with others.
pub fn places(
    model: &SourceModel,
    moment: &Moment,
    layout: &mut dyn FnMut(&SourceModel) -> Places,
) -> Places {
    let mut taken = BTreeMap::new();
    let first = layout(&screen(model, moment, Stage::Draft(&taken)).model);
    let held: BTreeSet<&str> = (model.animations.iter())
        .filter(|animation| {
            let geometry = animation.geometry.as_ref();
            geometry.is_some_and(|it| it.holds && it.changes != GeometryChange::Position)
        })
        .map(|animation| animation.target.as_str())
        .collect();
    for component in &model.components {
        find_taken(&component.root, &held, &first, &mut taken);
    }
    if taken.is_empty() {
        return first;
    }
    let mut places = layout(&screen(model, moment, Stage::Draft(&taken)).model);
    for (id, taken) in &taken {
        let to = moment.boxes.get(id).map(|change| change.to);
        if let Some((place, to)) = places.get_mut(id).zip(to) {
            close_gap(place, &to, taken);
        }
    }
    places
}

/// A box that has less room than it wants leaves none for the space after it.
fn close_gap(place: &mut LaidOutBox, to: &LaidOutBox, taken: &Taken) {
    const EQUAL: f64 = 1e-3;
    let (size, wanted) = if taken.across {
        (&mut place.width, to.width)
    } else {
        (&mut place.height, to.height)
    };
    if wanted - *size > EQUAL {
        *size -= taken.gap;
    }
}

fn find_taken(
    node: &Node,
    held: &BTreeSet<&str>,
    places: &Places,
    taken: &mut BTreeMap<String, Taken>,
) {
    let children = node.children();
    if let Some(across) = lines_up(own_style(node)) {
        let beside: Vec<(&str, &LaidOutBox)> = (children.iter())
            .filter(|child| !is_out_of_flow(own_style(child)))
            .filter_map(|child| Some((child.id(), places.get(child.id())?)))
            .collect();
        for (index, (id, place)) in beside.iter().enumerate() {
            if beside.len() > 1 && held.contains(id) {
                let next = beside.get(index + 1).map(|(_, next)| *next);
                let found = Taken {
                    across,
                    before: distance(across, beside[0].1, place),
                    gap: next.map_or(0.0, |next| between(across, place, next)),
                };
                taken.insert((*id).to_owned(), found);
            }
        }
    }
    for child in children {
        find_taken(child, held, places, taken);
    }
}

/// From the edge where the first box begins to where the other one does. A row can run from
/// the right, and a column from the bottom.
fn distance(across: bool, first: &LaidOutBox, other: &LaidOutBox) -> f64 {
    let [(a, b), (c, d)] = [first, other].map(|place| ends(across, place));
    if c >= a { c - a } else { b - d }
}

fn between(across: bool, one: &LaidOutBox, next: &LaidOutBox) -> f64 {
    let [(a, b), (c, d)] = [one, next].map(|place| ends(across, place));
    (if c >= a { c - b } else { a - d }).max(0.0)
}

fn ends(across: bool, place: &LaidOutBox) -> (f64, f64) {
    if across {
        (place.x, place.x + place.width)
    } else {
        (place.y, place.y + place.height)
    }
}

/// Whether the children stand in one row (`true`) or in one column.
fn lines_up(style: &[StyleDeclaration]) -> Option<bool> {
    let keyword = |property| match defaults::value(property, &[style]) {
        Some(V::Keyword { value }) => Some(value),
        _ => None,
    };
    if !matches!(keyword(P::Display).as_deref(), Some("flex" | "inline-flex")) {
        return None;
    }
    match keyword(P::Direction).as_deref() {
        None | Some("row" | "row-reverse") => Some(true),
        Some("column" | "column-reverse") => Some(false),
        Some(_) => None,
    }
}

fn is_out_of_flow(style: &[StyleDeclaration]) -> bool {
    let position = defaults::value(P::Position, &[style]);
    matches!(position, Some(V::Keyword { value }) if value == "absolute" || value == "fixed")
}
