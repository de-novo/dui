//! TransitionInflater targets, captureTransitioningViews and ordered scene matching.
use super::*;
use std::collections::BTreeMap;

fn id(v: &F) -> Option<&str> {
    let s = v.text()?;
    Some(
        ["@id/", "@+id/", "@android:id/", "@+android:id/"]
            .iter()
            .find_map(|p| s.strip_prefix(p))
            .unwrap_or(s),
    )
}
fn class(view: &F, k: &F) -> bool {
    if let F::List(list) = view.at("classes") {
        list.contains(k)
    } else {
        view.at("class") == k
    }
}
pub(super) fn takes(node: &F, view: &F) -> Read<bool> {
    let (mut includes, mut matches, mut needs_class) = (false, false, false);
    for item in children(node)
        .iter()
        .filter(|c| name(c) == "targets")
        .flat_map(children)
    {
        let given = args(item);
        let Some(k) = [
            "targetId",
            "excludeId",
            "targetName",
            "excludeName",
            "excludeClass",
            "targetClass",
        ]
        .into_iter()
        .find(|k| given.has(k)) else {
            continue;
        };
        let v = given.at(k);
        let found = if k.ends_with("Id") {
            if v.text().is_some() {
                id(v) == id(view.at("id"))
            } else {
                view.field("id") == Some(v)
            }
        } else if k.ends_with("Class") {
            class(view, v)
        } else {
            view.field("transitionName") == Some(v)
        };
        if k.starts_with("exclude") {
            if found {
                return Ok(false);
            }
        } else {
            includes = true;
            matches |= found;
            needs_class |= k == "targetClass";
        }
    }
    if needs_class && !truth(view.at("classes")) && !truth(view.at("class")) {
        return Err(gap(
            "A transition that takes views by class reads the classes of each view",
            &path(view.at("path")),
        ));
    }
    Ok(!includes || matches)
}
fn group(v: &F) -> bool {
    if let F::Bool(flag) = v.at("transitionGroup") {
        return *flag;
    }
    truth(v.at("background"))
        || v.has("transitionName")
        || (v.has("outline") && v.string("outline") != Some("background"))
}
pub(super) fn rect(v: &F) -> Read<[f64; 4]> {
    let [x, y, w, h] = v.items() else {
        return Err("The movement needs finite numbers".into());
    };
    let value = |a: &F| a.number().ok_or("The movement needs finite numbers");
    Ok([value(x)?, value(y)?, value(w)?, value(h)?])
}

// A parent index refers to the flat array on the same side, before matching.
fn capture(
    list: &[F],
    parent: Option<usize>,
    clip: Option<[f64; 4]>,
    out: &mut Vec<F>,
) -> Read<()> {
    for (i, v) in list.iter().enumerate() {
        if no(v, "visible") {
            continue;
        }
        let mut at = parent
            .map(|p| out[p].at("path").items().to_vec())
            .unwrap_or_default();
        at.push(n(i as f64));
        let mut view = obj([("path", F::List(at))]);
        for k in [
            "alpha",
            "id",
            "box",
            "transitionName",
            "class",
            "classes",
            "differs",
            "itemId",
            "phase",
        ] {
            view.assign(k, v.field(k))
        }
        if let Some([l, t, r, b]) = clip {
            if !exists(v.at("box")) {
                return Err(gap(
                    "The transition reads the box of each view",
                    &path(view.at("path")),
                ));
            }
            let [x, y, w, h] = rect(v.at("box"))?;
            let shown = [x.max(l), y.max(t), (x + w).min(r), (y + h).min(b)];
            if matches!(v.at("children"), F::List(_)) && !group(v) {
                // Only the path is needed while visiting a window group.
                let index = out.len();
                out.push(view);
                capture(children(v), Some(index), Some(shown), out)?;
                out.remove(index);
            } else if shown[0] < shown[2] && shown[1] < shown[3] && !truth(v.at("shared")) {
                out.push(view)
            }
        } else {
            if let Some(p) = parent {
                view.put("parent", n(p as f64))
            }
            let index = out.len();
            out.push(view);
            capture(children(v), Some(index), None, out)?;
        }
    }
    Ok(())
}
pub(super) fn window(v: &F, [x, y, w, h]: [f64; 4]) -> Read<Vec<F>> {
    let mut out = vec![];
    capture(v.items(), None, Some([x, y, x + w, y + h]), &mut out)?;
    Ok(out)
}
fn parent(v: &F) -> Option<usize> {
    v.at("parent").number().map(|x| x as usize)
}
fn local(list: &[F], i: usize) -> Read<([f64; 4], [f64; 2])> {
    let [x, y, w, h] = rect(list[i].at("box"))?;
    let [px, py, _, _] = if let Some(p) = parent(&list[i]) {
        rect(list[p].at("box"))?
    } else {
        [0.; 4]
    };
    let (u, v) = (x - px, y - py);
    Ok(([u, v, w, h], [x - u, y - v]))
}
fn unique(list: &[F], key: &str, paired: &[Option<usize>]) -> BTreeMap<String, Option<usize>> {
    let mut out = BTreeMap::new();
    for (i, v) in list.iter().enumerate() {
        if paired[i].is_none()
            && let Some(k) = v.field(key)
        {
            out.entry(k.to_json().to_string())
                .and_modify(|slot| *slot = None)
                .or_insert(Some(i));
        }
    }
    out
}
pub(super) fn change(f: &F, tree: &F) -> Read<Vec<F>> {
    let (mut before, mut after) = (vec![], vec![]);
    capture(
        need(
            f,
            "before",
            "A change of scene reads the views of the scene before",
        )?
        .items(),
        None,
        None,
        &mut before,
    )?;
    capture(
        need(
            f,
            "after",
            "A change of scene reads the views of the scene after",
        )?
        .items(),
        None,
        None,
        &mut after,
    )?;
    let (mut starts, mut ends) = (vec![None; before.len()], vec![None; after.len()]);
    let mut pairs = vec![];
    let order = args(tree)
        .string("matchOrder")
        .filter(|s| !s.is_empty())
        .unwrap_or("name,instance,id,itemId");
    for way in order.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        let key = match way {
            "name" => "transitionName",
            "id" => "id",
            "instance" => continue,
            "itemId" => {
                if before.iter().any(|v| v.has("itemId")) {
                    return Err("Items of a list with stable ids are matched by the adapter's ids, which the list gives at run time".into());
                }
                continue;
            }
            _ => return Err(gap("The match order of the transition is not known", way)),
        };
        let a = unique(&before, key, &starts);
        let b = unique(&after, key, &ends);
        let mut found = a
            .iter()
            .filter_map(|(k, i)| Some(((*i)?, (*b.get(k)?)?)))
            .collect::<Vec<_>>();
        found.sort_unstable();
        for (i, j) in found {
            starts[i] = Some(j);
            ends[j] = Some(i);
            pairs.push((i, j))
        }
    }
    let mut out = vec![];
    for (list, used, side, phase) in [
        (&after, &ends, "after", "enter"),
        (&before, &starts, "before", "exit"),
    ] {
        for (i, view) in list.iter().enumerate() {
            if used[i].is_none() && parent(view).is_none_or(|p| used[p].is_some()) {
                out.push(overlay(
                    view,
                    &obj([("side", text(side)), ("phase", text(phase))]),
                ))
            }
        }
    }
    for (i, j) in pairs {
        let (from, p) = local(&before, i)?;
        let (to, q) = local(&after, j)?;
        let changed = parent(&before[i]).and_then(|k| starts[k]) != parent(&after[j]);
        out.push(overlay(
            &after[j],
            &obj([
                ("side", text("after")),
                ("parentMoves", F::Bool(p != q)),
                ("reparented", F::Bool(changed)),
                (if from == to { "stays" } else { "moved" }, F::Bool(true)),
            ]),
        ))
    }
    Ok(out)
}
