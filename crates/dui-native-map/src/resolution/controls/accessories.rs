//! A custom view can be placed relative to a system accessory. Resolve
//! those anchors in system order before inserting any custom views.
use super::*;

fn turn(v: &F, system: &[(usize, &F)], leading: bool) -> Option<usize> {
    let Some(at) = v.field("at") else {
        return Some(if leading { system.len() } else { 0 });
    };
    if let Some(n) = at.number().filter(|x| x.fract() == 0.) {
        return Some((n as usize).min(system.len()));
    }
    let index = system
        .iter()
        .position(|(_, item)| item.field("name") == at.field("other"));
    match at.string("label")? {
        "before" => Some(index.unwrap_or(0)),
        "after" => Some(index.map_or(system.len(), |i| i + 1)),
        _ => None,
    }
}

pub(super) fn arrange(v: &F) -> Option<F> {
    let sides = v.at("sides");
    let items = v.at("items").items();
    let mut result = F::object([]);
    for view in items.iter().filter(|i| i.has("custom")) {
        if !sides.has(view.string("custom")?) {
            return None;
        }
    }
    for (side, order) in sides.pairs() {
        let leading = side == "leading";
        let mut system: Vec<_> = items
            .iter()
            .enumerate()
            .filter(|(_, item)| {
                let first =
                    sides.at("leading").items().contains(item.at("name")) && !flag(item, "header");
                !item.has("custom") && side == if first { "leading" } else { "trailing" }
            })
            .collect();
        system.sort_by_key(|(_, item)| {
            order
                .items()
                .iter()
                .position(|w| w == item.at("name"))
                .unwrap_or(usize::MAX)
        });
        let mut before = vec![vec![]; system.len() + 1];
        for (idx, item) in items
            .iter()
            .enumerate()
            .filter(|(_, i)| i.string("custom") == Some(side))
        {
            before[turn(item, &system, leading)?].push(pos(idx)?);
        }
        for (i, (idx, _)) in system.iter().enumerate() {
            before[i].push(pos(*idx)?);
        }
        let row: Vec<_> = before.into_iter().flatten().collect();
        if !row.is_empty() {
            let key = v.at("slots").string(side).unwrap_or(side);
            let joined = [result.at(key).items(), &row].concat();
            result.put(key, F::List(joined));
        }
    }
    Some(result)
}
