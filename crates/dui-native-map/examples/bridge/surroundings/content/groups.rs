//! Expand the first grouping argument that an entry gives. Entries that cannot
//! be expanded stay as they are, so that the caller can report them, also when
//! there is no group for them.
use super::*;

/// A list of the values that can also be one value or none.
pub(super) fn many(v: Js) -> Js {
    flat_one(list(&[fallback(v, array)]))
}

fn own_field(v: Js, key: Js) -> Js {
    if truth(v) && own(v, key) {
        get(v, key)
    } else {
        NONE
    }
}
fn children(groups: Js, entry: Js) -> Option<Js> {
    let holds = own_field(groups, entry.field("type"));
    if !truth(holds) {
        return None;
    }
    let given = |key: Js| own_field(entry.field("arguments"), key);
    let name = entries(many(holds)).find(|&key| given(key) != NONE)?;
    truth(name).then(|| given(name))
}
pub(super) fn expand(items: Js, groups: Js) -> Outcome {
    let out = array();
    let mut levels = vec![(NONE, many(items), 0)];
    while let Some((_, level, next)) = levels.last_mut() {
        if *next == length(*level) {
            levels.pop();
            continue;
        }
        let entry = at(*level, *next);
        *next += 1;
        let Some(inner) = children(groups, entry) else {
            append(out, entry);
            continue;
        };
        if levels
            .iter()
            .any(|&(open, ..)| open != NONE && equal(open, entry))
        {
            return Err(builtins::cycle());
        }
        levels.push((entry, many(inner), 0))
    }
    Ok(out)
}
