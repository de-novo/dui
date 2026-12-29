//! Scene changes and shared elements use the same ChangeBounds handoff.
use super::{schedule::*, transitions::*, *};

fn transition(f: &F, manager: &F) -> Read<F> {
    let entries = children(manager)
        .iter()
        .filter(|c| name(c) == "transition")
        .map(args)
        .filter(|a| a.field("toScene") == f.field("toScene"));
    let Some(entry) = entries
        .clone()
        .find(|a| a.field("fromScene") == f.field("fromScene"))
        .or_else(|| entries.clone().find(|a| !a.has("fromScene")))
    else {
        return Ok(inherited(
            &obj([("type", text("autoTransition"))]),
            &F::Null,
        ));
    };
    let key = entry.string("transition").ok_or_else(|| {
        gap(
            "The transition manager names no transition for the scenes",
            &label(f.at("toScene")),
        )
    })?;
    Ok(inherited(lookup(f, key)?, &F::Null))
}
fn orders<'a>(tree: &'a F, found: &mut Option<&'a F>) -> Read<()> {
    if let Some(order) = args(tree).field("matchOrder")
        && found.replace(order).is_some_and(|v| v != order)
    {
        return Err(
            "Transitions of one set that match views in different orders are not read".into(),
        );
    }
    for child in parts(tree) {
        orders(child, found)?
    }
    Ok(())
}
fn movement(node: &F, delay: f64, overlay: bool, default_duration: bool) -> F {
    let mut given = obj([
        ("startDelay", n(delay)),
        ("windowSharedElementsUseOverlay", F::Bool(overlay)),
    ]);
    if default_duration || node.has("duration") {
        given.put("duration", n(num(node, "duration", 300.)))
    }
    if truth(node.at("interpolator")) {
        given.put("interpolator", node.at("interpolator").clone())
    }
    obj([("shared", given)])
}
fn moved(view: &F, runs: &[Run<'_>]) -> Read<Option<F>> {
    let bounds = runs.iter().find(|r| name(r.leaf) == "changeBounds");
    let parent = runs.iter().find(|r| name(r.leaf) == "changeTransform");
    if !yes(view, "parentMoves") {
        return Ok(bounds.map(|b| movement(b.leaf, b.delay, false, true)));
    }
    if !yes(view, "reparented") {
        if bounds.is_some() {
            return Err("ChangeBounds moves a view by its place in its parent, and the change of scene moves the parent too".into());
        }
        return Ok(None);
    }
    let r = parent.ok_or(
        "Without ChangeTransform's reparent the view of a new parent moves only by its place in it",
    )?;
    let matches = bounds.map_or(yes(view, "stays"), |b| {
        b.delay == r.delay
            && b.duration() == r.duration()
            && b.leaf.field("interpolator") == r.leaf.field("interpolator")
    });
    if !matches {
        return Err("ChangeBounds and ChangeTransform move the view with different timing".into());
    }
    Ok(Some(movement(
        r.leaf,
        r.delay,
        !no(args(r.leaf), "reparentWithOverlay"),
        true,
    )))
}
pub(super) fn scene(f: &F) -> Read<F> {
    let mut tree = transition(f, f.at("manager"))?;
    orders(&tree, &mut None)?;
    if truth(f.at("window")) {
        let style = items(f)?;
        if !yes(&style, "windowContentTransitions") || truth(f.at("first")) {
            return Ok(F::List(vec![]));
        }
        if let Some(key) = style.string("windowContentTransitionManager") {
            let manager = need(
                f.at("managers"),
                key,
                &gap("The transition manager is a fact of the application", key),
            )?;
            tree = transition(f, manager)?;
        }
    }
    let views = views::change(f, &tree)?;
    let root = views::rect(need(
        f,
        "root",
        "A change of scene runs in its scene root, whose box is a fact of the layout",
    )?)?;
    let scene = geometry(f, root, "")?;
    let plan = schedule(&tree, &views, &scene)?;
    let (side, at) = if truth(f.at("gone")) {
        ("before", f.at("gone"))
    } else {
        (
            "after",
            need(
                f,
                "node",
                "The element's place in the scene is a fact of the layout",
            )?,
        )
    };
    let Some(view) = views
        .iter()
        .find(|v| v.string("side") == Some(side) && v.at("path") == at)
    else {
        return Ok(F::List(vec![]));
    };
    let mine = plan
        .runs
        .into_iter()
        .filter(|r| std::ptr::eq(view, r.view))
        .collect::<Vec<_>>();
    let change = moved(view, &mine)?;
    let mut out = vec![];
    for r in mine.iter().filter(|r| !r.movement()) {
        visibility::append(&mut out, &scene, r, 0.)?
    }
    if let Some(change) = change {
        need(
            f,
            "matched",
            "The view of the scene before that the change matches is a fact of the adapter's nodes",
        )?;
        out.push(change)
    }
    Ok(F::List(out))
}
fn bounds(node: &F, f: &F, delay: f64, overlay: bool, out: &mut Vec<F>) -> Read<()> {
    if !views::takes(node, f.at("view"))? {
        return Ok(());
    }
    let wait = delay + start(node);
    let property = match name(node) {
        "transitionSet" => {
            let mut count = 0;
            for child in parts(node) {
                let start = out.len();
                bounds(child, f, wait, overlay, out)?;
                if out.len() != start {
                    count += 1
                }
            }
            if sequential(node) && count > 1 {
                return Err("A sequential set with more than one transition of the shared element is not read".into());
            }
            return Ok(());
        }
        "changeBounds" => {
            if parts(node)
                .any(|c| matches!(name(c), "arcMotion" | "patternPathMotion" | "pathMotion"))
            {
                return Err("A shared element along a path motion is not read".into());
            }
            out.push(movement(node, wait, overlay, false));
            return Ok(());
        }
        "fade" | "slide" | "explode" => return Ok(()),
        "changeTransform" => "transform",
        "changeImageTransform" => "imageMatrix",
        "changeClipBounds" => "clip",
        _ => return Err(unknown(node)),
    };
    if f.at("differs").items().contains(&text(property)) {
        return Err(gap(
            "The shared elements differ in what this transition changes",
            &format!("{}: {property}", name(node)),
        ));
    }
    Ok(())
}
pub(super) fn shared(f: &F) -> Read<F> {
    let a = f.string("attribute").unwrap_or_default();
    let hands = match a {
        "windowSharedElementExitTransition" | "windowSharedElementReenterTransition" => true,
        "windowSharedElementEnterTransition"
        | "windowSharedElementReturnTransition"
        | "fragmentSharedElementEnterTransition"
        | "fragmentSharedElementReturnTransition" => false,
        _ => return Err(gap("The attribute is not one of a side of a navigation", a)),
    };
    let style = items(f)?;
    let fragment = a.starts_with("fragment");
    let mut out = vec![];
    if !hands
        && (fragment || yes(&style, "windowActivityTransitions"))
        && let Some(node) = resource(f, &style, a)?
    {
        bounds(
            &inherited(node, &F::Null),
            f,
            0.,
            !fragment && !no(&style, "windowSharedElementsUseOverlay"),
            &mut out,
        )?;
        if out.len() > 1 {
            return Err("More than one ChangeBounds takes the shared element".into());
        }
        if !out.is_empty() {
            need(
                f,
                "matched",
                "The element with the same transition name on the other screen is a fact of the navigation",
            )?;
        }
    }
    Ok(F::List(out))
}
