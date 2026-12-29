//! Lay out a whole group before taking its visible prefix. Flexible gaps
//! depend on every slot, even when the last group is only partly filled.
use super::*;
#[derive(Default, Clone, Copy)]
struct Gap {
    least: f64,
    flexible: bool,
}
impl Gap {
    fn read(v: &F) -> Self {
        Self {
            least: val(args(v), "_"),
            flexible: kind(v) == "flexible",
        }
    }
    fn length(self, share: f64) -> f64 {
        self.least + if self.flexible { share } else { 0. }
    }
}
fn edge(node: &F, key: &str) -> Gap {
    Gap::read(args(node).at("edgeSpacing").at(key))
}
struct Slot<'a> {
    node: &'a F,
    size: Pair,
    gaps: [Gap; 3],
}
fn line(group: &F, room: Pair, i: usize) -> Result<Vec<Slot<'_>>> {
    let a = args(group);
    let gap = Gap::read(a.at("interItemSpacing"));
    let repeat = a
        .field("repeatingSubitem")
        .unwrap_or_else(|| a.at("subitem"));
    let count = val(a, "count");
    let mut slots = vec![];
    let mut used = 0.;
    let subitems = a.at("subitems").items();
    loop {
        let index = slots.len();
        let repeated = repeat != &F::Null;
        let node = if repeated {
            if index >= count as usize {
                break;
            }
            repeat
        } else {
            if subitems.is_empty() {
                return Err("A size of the layout names no length".into());
            }
            &subitems[index % subitems.len()]
        };
        let mut extent = size(node, room)?;
        let before = edge(node, BEFORE[i]);
        let after = edge(node, AFTER[i]);
        let between = if index > 0 { gap } else { Gap::default() };
        if repeated {
            extent[i] = (room[i] - gap.least * (count - 1.)) / count;
        } else {
            let outer = extent[i] + before.least + after.least;
            let next = used + outer + between.least;
            if index > 0 && (next > room[i] + 0.01 || next <= used) {
                break;
            }
            used = next;
        }
        slots.push(Slot {
            node,
            size: extent,
            gaps: [before, between, after],
        });
    }
    Ok(slots)
}
fn across(node: &F, extent: Pair, room: Pair, j: usize) -> f64 {
    let above = edge(node, BEFORE[j]);
    let below = edge(node, AFTER[j]);
    let rest = (room[j] - extent[j] - above.least - below.least).max(0.);
    above.length(if below.flexible { rest / 2. } else { rest })
}
fn group_in(node: &F, frame: Rect, i: usize) -> Result<Vec<Piece<'_>>> {
    let a = args(node);
    let frame = frame.inner(a, None);
    if kind(node) == "custom" {
        let F::List(made) = a.at("itemProvider") else {
            return Err(
                "The frames that the application's own code gives the items of a group".into(),
            );
        };
        return made
            .iter()
            .map(|p| {
                let [x, y, w, h, ..] = p.at("frame").items() else {
                    return Err("A size of the layout names no length".into());
                };
                let out = Rect {
                    at: [
                        frame.at[0] + x.number().unwrap_or(0.),
                        frame.at[1] + y.number().unwrap_or(0.),
                    ],
                    size: [w.number().unwrap_or(0.), h.number().unwrap_or(0.)],
                };
                Ok(Piece {
                    custom: true,
                    frame: out,
                    z: p.field("zIndex"),
                    outer: Some(out),
                    ..Piece::default()
                })
            })
            .collect();
    }
    let line = line(node, frame.size, i)?;
    let rest = frame.size[i]
        - line.iter().map(|s| s.size[i]).sum::<f64>()
        - line
            .iter()
            .flat_map(|s| s.gaps)
            .map(|g| g.least)
            .sum::<f64>();
    let flexible = line
        .iter()
        .flat_map(|s| s.gaps)
        .filter(|g| g.flexible)
        .count();
    let share = rest.max(0.) / flexible.max(1) as f64;
    let mut at = 0.;
    let mut items = vec![];
    for slot in line {
        let [before, between, after] = slot.gaps;
        at += between.length(share) + before.length(share);
        let mut place = Rect {
            at: frame.at,
            size: slot.size,
        };
        place.at[i] += at;
        place.at[1 - i] += across(slot.node, slot.size, frame.size, 1 - i);
        at += slot.size[i] + after.length(share);
        match kind(slot.node) {
            "custom" | "horizontal" | "vertical" => items.extend(group_in(
                slot.node,
                place,
                usize::from(kind(slot.node) == "vertical"),
            )?),
            _ => items.push(Piece {
                frame: place.inner(args(slot.node), None),
                outer: Some(place),
                badges: args(slot.node).at("supplementaryItems").items(),
                ..Piece::default()
            }),
        }
    }
    Ok(items)
}
fn end(items: &[Piece<'_>], i: usize) -> f64 {
    items
        .iter()
        .map(|x| x.outer.unwrap_or(x.frame).end(i))
        .fold(f64::NEG_INFINITY, f64::max)
}
pub(super) fn sequence(
    a: &F,
    area: Rect,
    mut at: f64,
    count: usize,
    i: usize,
    extent: Pair,
) -> Result<(Vec<Piece<'_>>, f64)> {
    let group = a.at("group");
    let mut items = vec![];
    while items.len() < count {
        at += if items.is_empty() {
            0.
        } else {
            val(a, "interGroupSpacing")
        } + edge(group, BEFORE[i]).least;
        let mut place = Rect {
            at: area.at,
            size: extent,
        };
        place.at[i] = at;
        place.at[1 - i] += across(group, extent, area.size, 1 - i);
        let mut full = group_in(group, place, usize::from(kind(group) == "vertical"))?;
        if full.is_empty() {
            return Err("A group of the layout has no room for an item".into());
        }
        let far = end(&full, i);
        full.truncate(count - items.len());
        at += extent[i] - (far - end(&full, i)) + edge(group, AFTER[i]).least;
        items.extend(full);
    }
    Ok((items, at))
}
