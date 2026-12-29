//! Whole resources and scenes: the plan of a navigation, a window, a scene or a vector drawable
//! as the animations of its elements.
use super::animates::{animate, effect, shared};
use super::table::{gap, gap_of, list_in, plan, prep};
use super::value::{coerced, entries, given, is_known, rec, spelled, truth, with, without};
use super::{Cx, F, Read, prepare};
use crate::motion::assembly::Action;

fn pick(fact: &F, names: &[&str]) -> F {
    F::Record(
        names
            .iter()
            .filter_map(|name| Some(((*name).to_owned(), fact.field(name)?.clone())))
            .collect(),
    )
}
const STYLE: [&str; 8] = [
    "attribute",
    "popup",
    "popupAnimationStyle",
    "isDropDown",
    "aboveAnchor",
    "windowAnimationStyle",
    "styles",
    "resources",
];
/// A fact of its own for the steps that a plan makes of this one.
fn step_of(fact: &F, motion: &str) -> F {
    with(
        &pick(fact, &["platform", "from"]),
        rec! {"motion" => motion},
    )
}

/// An Android window or fragment comes or goes by its window animation style.
pub(super) fn navigation(c: &Cx, fact: &F) -> Read<Vec<F>> {
    let around = pick(fact, &["screen", "window", "screenCornerRadius"]);
    let plan = plan(Action::Navigation, with(&pick(fact, &STYLE), around))?;
    if !plan.is_object() {
        return Ok(vec![]);
    }
    let trigger = rec! {"trigger" => plan.field("trigger")};
    if let Some(F::List(steps)) = plan.field("animations") {
        let mut animations = Vec::new();
        let base = with(fact, rec! {"motion" => "animate"});
        for step in steps {
            for animation in animate(c, &with(&base, step.clone()))? {
                animations.push(with(&animation, trigger.clone()));
            }
        }
        return Ok(animations);
    }
    let mut inner = with(fact, rec! {"motion" => "effect"});
    inner = with(&inner, plan.at("effect").clone());
    inner.assign("trigger", plan.field("trigger"));
    inner.assign("size", fact.field("size").filter(|size| size.is_object()));
    let mut movements = effect(c, &inner)?;
    if let Some(error) = plan.string("error") {
        return gap(error);
    }
    if let Some(around) = plan.field("around").filter(|v| truth(Some(v))) {
        movements.push(with(&trigger, around.clone()));
    }
    Ok(movements)
}

/// The screen under the windows of a navigation.
pub(super) fn backdrop(fact: &F) -> Read<Vec<F>> {
    let names = [
        "optionsColor",
        "colorBackground",
        "translucent",
        "wallpaper",
    ];
    let mut input = with(&pick(fact, &STYLE), pick(fact, &names));
    if let Some(F::List(windows)) = fact.field("windows") {
        let windows = windows.iter().map(|window| pick(window, &STYLE)).collect();
        input.put("windows", F::List(windows));
    }
    Ok(plan(Action::Backdrop, input)?.items().to_vec())
}

/// A shown window whose frame moves.
pub(super) fn window_move(c: &Cx, fact: &F) -> Read<Vec<F>> {
    let names = [
        "windowNoMoveAnimation",
        "theme",
        "pinned",
        "before",
        "after",
    ];
    let moved = plan(Action::Move, pick(fact, &names))?;
    if !moved.is_object() {
        return Ok(vec![]);
    }
    effect(c, &with(&pick(fact, &["platform", "from"]), moved))
}

/// The facts of a view that a transition reads.
fn view_facts(view: &F) -> Read<F> {
    let mut facts = pick(
        view,
        &[
            "box",
            "id",
            "itemId",
            "transitionGroup",
            "transitionName",
            "outline",
            "visible",
            "alpha",
            "classes",
            "class",
            "differs",
            "phase",
            "path",
        ],
    );
    for flag in ["background", "shared"] {
        facts.put(flag, F::Bool(truth(view.field(flag))));
    }
    facts.assign("children", views(view, "children")?.as_ref());
    Ok(facts)
}
/// A view tree may say with a null that it has none.
fn views(fact: &F, name: &str) -> Read<Option<F>> {
    if given(fact, name).is_none() {
        return Ok(None);
    }
    let views = list_in(fact, name)?.iter().map(view_facts);
    Ok(Some(F::List(views.collect::<Read<_>>()?)))
}
fn observations(fact: &F) -> Read<F> {
    let mut seen = pick(
        fact,
        &[
            "attribute",
            "theme",
            "items",
            "transitions",
            "window",
            "root",
            "direction",
            "density",
            "refreshRate",
            "part",
            "node",
            "differs",
            "epicenter",
        ],
    );
    seen.assign("views", views(fact, "views")?.as_ref());
    seen.assign(
        "view",
        fact.field("view").map(view_facts).transpose()?.as_ref(),
    );
    if let Some(waits) = given(fact, "waitsMs") {
        let known = waits.number().filter(|waits| waits.is_finite());
        seen.put("waitsMs", known.map_or(F::Bool(true), F::numeric));
    }
    if given(fact, "matched").is_some() {
        seen.put("matched", F::Bool(true));
    }
    Ok(seen)
}
/// How long the transition of a fact runs.
pub(super) fn transition_length(fact: &F) -> Read<f64> {
    Ok(coerced(Some(&plan(Action::Length, observations(fact)?)?)))
}

fn play(c: &Cx, fact: &F, plan: &F) -> Read<Vec<F>> {
    let mut animations = Vec::new();
    for step in plan.items() {
        if let Some(arguments) = step.field("shared").filter(|v| truth(Some(v))) {
            let inner = rec! {
                "type" => "move",
                "arguments" => arguments,
                "matched" => fact.field("matched"),
            };
            animations.extend(shared(c, &with(&step_of(fact, "shared"), inner))?);
            continue;
        }
        let trigger = rec! {"kind" => "presence", "phase" => step.field("phase")};
        let trigger = rec! {"trigger" => trigger};
        let mut inner = without(step, &["phase", "wait", "shared"]);
        if inner.has("tracks") {
            animations.push(with(&trigger, inner));
            continue;
        }
        if truth(step.field("wait")) {
            let mut spec = inner.at("spec").clone();
            let mut arguments = spec.at("arguments").clone();
            let start = coerced(arguments.field("startOffset")) + coerced(fact.field("waitsMs"));
            arguments.put("startOffset", F::numeric(start));
            spec.put("arguments", arguments);
            inner.put("spec", spec);
        }
        for animation in animate(c, &with(&step_of(fact, "animate"), inner))? {
            let timing = with(animation.at("timing"), rec! {"fill" => "both"});
            let animation = with(&animation, trigger.clone());
            animations.push(with(&animation, rec! {"timing" => timing}));
        }
    }
    Ok(animations)
}

/// The views of a window move by the transition of a side of the navigation.
pub(super) fn window_transition(c: &Cx, fact: &F) -> Read<Vec<F>> {
    play(c, fact, &plan(Action::Window, observations(fact)?)?)
}
/// An Android popup comes or goes by the transition of its style.
pub(super) fn popup_transition(c: &Cx, fact: &F) -> Read<Vec<F>> {
    let more = pick(fact, &["popupStyle", "size", "elevation"]);
    play(
        c,
        fact,
        &plan(Action::Popup, with(&observations(fact)?, more))?,
    )
}
/// The views of an Android scene root change to those of another scene.
pub(super) fn scene_transition(c: &Cx, fact: &F) -> Read<Vec<F>> {
    let names = [
        "first",
        "manager",
        "managers",
        "fromScene",
        "toScene",
        "gone",
    ];
    let mut input = with(&observations(fact)?, pick(fact, &names));
    for side in ["before", "after"] {
        input.assign(side, views(fact, side)?.as_ref());
    }
    play(c, fact, &plan(Action::Scene, input)?)
}

/// The four parts of a color of an animator.
pub(super) fn color_of(value: Option<&F>) -> Read<F> {
    if let Some(F::List(parts)) = value
        && parts.len() == 4
    {
        return Ok(F::List(parts.clone()));
    }
    let written = value.and_then(F::text).map(|text| F::Text(text.to_owned()));
    let color = prep(prepare::Action::Color, written.unwrap_or(F::Null))?;
    if color == F::Null {
        return gap_of("The color of the animator is not known", value);
    }
    Ok(color)
}

/// An animator with its infinite clocks and unknown ends spelled out.
fn resource(call: &F) -> Read<F> {
    let observed = |value: &F| match value.number() {
        Some(n) if !n.is_finite() => rec! {"nonFinite" => spelled(Some(value))},
        _ => value.clone(),
    };
    let arguments = entries(call.at("arguments")).iter();
    let arguments = arguments.map(|(key, value)| (key.clone(), observed(value)));
    let children = given(call, "children")
        .map(|_| {
            list_in(call, "children")?
                .iter()
                .map(resource)
                .collect::<Read<Vec<_>>>()
        })
        .transpose()?;
    Ok(rec! {
        "type" => call.field("type"),
        "arguments" => F::Record(arguments.collect()),
        "children" => children,
    })
}
/// The numbers that `resource` spelled out.
pub(super) fn read_back(values: &F, names: &[&str]) -> F {
    let mut values = values.clone();
    for name in names {
        if let Some(written) = values.at(name).field("nonFinite").cloned() {
            values.put(name, F::numeric(coerced(Some(&written))));
        }
    }
    values
}
fn base_of(values: &F) -> F {
    let keys = ["rotation", "scaleX", "scaleY", "translateX", "translateY"];
    F::Record(
        keys.into_iter()
            .filter_map(|key| {
                let value = coerced(Some(given(values, key)?));
                Some((key.to_owned(), F::numeric(value)))
            })
            .collect(),
    )
}

/// An animation of a node of a vector, before the order of the whole drawable.
struct Leaf {
    id: Option<F>,
    row: F,
    animation: F,
}

fn leaves_of(fact: &F, called: Vec<F>, known: F) -> Read<F> {
    plan(
        Action::Vector,
        rec! {
            "platform" => fact.field("platform"),
            "targets" => called,
            "nodes" => known,
            "resources" => fact.field("resources"),
        },
    )
}
/// The call of a leaf with its times and ends as numbers again.
fn leaf_call(leaf: &F) -> F {
    let mut call = leaf.at("call").clone();
    let mut spec = call.at("spec").clone();
    let times = ["duration", "repeatCount", "startOffset"];
    spec.put("arguments", read_back(spec.at("arguments"), &times));
    call.put("spec", spec);
    if call.has("values") {
        call.put("values", read_back(call.at("values"), &["from", "to"]));
    }
    call
}
/// The animators of an Android animated vector run on the nodes of its vector.
pub(super) fn vector(c: &Cx, fact: &F) -> Read<Vec<F>> {
    let (Some(F::List(targets)), Some(nodes @ F::Record(_))) =
        (fact.field("targets"), fact.field("nodes"))
    else {
        return gap("vectorNodes");
    };
    let mut known = rec! {};
    for name in targets.iter().map(|target| spelled(target.field("name"))) {
        if let Some(node) = nodes.field(&name).filter(|node| truth(Some(node))) {
            known.put(&name, pick(node, &["type", "values"]));
        }
    }
    let called: Vec<F> = targets
        .iter()
        .map(|target| {
            let animation = resource(target.at("animation"))?;
            Ok(rec! {"name" => target.field("name"), "animation" => animation})
        })
        .collect::<Read<_>>()?;
    let leaves = leaves_of(fact, called, known)?;
    let mut ids: Vec<Option<F>> = Vec::new();
    let mut found = Vec::new();
    for leaf in leaves.items() {
        let target = targets.get(coerced(leaf.field("target")) as usize);
        let name = spelled(target.and_then(|target| target.field("name")));
        let node = nodes.at(&name);
        let id = node.field("id").cloned();
        let place = ids.iter().position(|one| *one == id).unwrap_or_else(|| {
            ids.push(id.clone());
            ids.len() - 1
        });
        let call = leaf_call(leaf);
        let run = animate(c, &with(&step_of(fact, "animate"), call))?;
        let Some(animation) = run.into_iter().next() else {
            return gap(super::table::FINAL);
        };
        let track = animation.at("tracks").items().first();
        let track = track.filter(|track| truth(track.field("part")));
        let row = rec! {
            "node" => place as f64,
            "key" => leaf.field("key"),
            "color" => leaf.field("color"),
            "timing" => animation.field("timing"),
            "track" => track,
            "base" => track.map(|_| base_of(node.at("values"))),
        };
        found.push(Leaf { id, row, animation });
    }
    let reversed = truth(fact.field("reversed"));
    let items: Vec<&F> = found.iter().map(|leaf| &leaf.row).collect();
    let items = F::List(items.into_iter().cloned().collect());
    let order = plan(
        Action::Parts,
        rec! {"items" => items, "reverse" => reversed},
    )?;
    let mut animations = Vec::new();
    for step in order.items() {
        let Some(leaf) = found.get(coerced(step.field("index")) as usize) else {
            return gap(super::table::FINAL);
        };
        let mut placed = with(&leaf.animation, rec! {"node" => leaf.id.clone()});
        if let Some(trigger) = fact.field("trigger").filter(|v| truth(Some(v))) {
            placed.put("trigger", trigger.clone());
        }
        if let Some(tracks) = given(step, "tracks") {
            placed.put("tracks", tracks.clone());
        }
        if let Some(way) = step.field("interpolation").filter(|v| truth(Some(v))) {
            let tracks = placed.at("tracks").items().iter();
            let tracks = tracks.map(|track| with(track, rec! {"interpolation" => way}));
            let tracks = F::List(tracks.collect());
            placed.put("tracks", tracks);
        }
        if reversed {
            let mut timing = leaf.animation.at("timing").clone();
            timing.assign("delayMs", step.field("delayMs"));
            timing.assign("direction", step.field("direction"));
            placed.put("timing", timing);
        }
        animations.push(placed);
    }
    Ok(animations)
}

/// The transition between two items of a selector, and whether it runs back.
pub(super) fn chosen(transitions: &[F], from: &F, to: &F) -> Read<Option<(usize, bool)>> {
    if !transitions.iter().all(is_known) {
        return gap("A transition of the selector is not known");
    }
    let keys: Vec<F> = transitions
        .iter()
        .map(|transition| {
            rec! {
                "fromId" => spelled(transition.field("fromId")),
                "toId" => spelled(transition.field("toId")),
                "reversible" => transition.field("reversible"),
            }
        })
        .collect();
    let hit = plan(
        Action::Choose,
        rec! {"transitions" => keys, "fromId" => spelled(Some(from)), "toId" => spelled(Some(to))},
    )?;
    Ok(hit
        .field("index")
        .map(|index| (coerced(Some(index)) as usize, truth(hit.field("reversed")))))
}

/// An Android animated selector runs the transition between the items its view changes between.
pub(super) fn selector(c: &Cx, fact: &F) -> Read<Vec<F>> {
    let Some(F::List(transitions)) = fact.field("transitions") else {
        return gap("The transitions of the selector are not known");
    };
    let (Some(from), Some(to)) = (fact.field("fromId"), fact.field("toId")) else {
        return gap("The items that the state of the view goes between are a fact of the change");
    };
    let Some((index, reversed)) = chosen(transitions, from, to)? else {
        return Ok(vec![]);
    };
    let drawable = transitions.get(index).unwrap_or(&F::Null).at("drawable");
    if drawable.string("motion") != Some("animatedVector") {
        return gap_of(
            "The drawable of the transition is not an animated vector",
            drawable.field("type"),
        );
    }
    let mut inner = drawable.clone();
    for name in ["platform", "from", "trigger"] {
        inner.assign(name, fact.field(name));
    }
    inner.put("reversed", F::Bool(reversed));
    let runs = vector(c, &inner)?;
    let shown = fact.at("shown");
    let shows = ["from", "to", "transition"]
        .into_iter()
        .all(|side| truth(shown.field(side)));
    let times = runs.iter().map(|run| run.at("timing").clone()).collect();
    let swaps = plan(
        Action::Swap,
        rec! {"times" => F::List(times), "shown" => shows},
    )?;
    let trigger = fact.field("trigger").filter(|v| truth(Some(v)));
    let mut animations = Vec::new();
    for swap in swaps.items() {
        let key = swap.string("key").unwrap_or_default();
        let head = rec! {"node" => shown.field(key), "trigger" => trigger};
        animations.push(with(&head, without(swap, &["key"])));
    }
    animations.extend(runs);
    Ok(animations)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_endless_first_animator_starts_the_next_one_after_an_endless_time() {
        let leaf = |duration: f64| {
            rec! {"type" => "objectAnimator", "arguments" => rec!{
                "propertyName" => "alpha", "valueFrom" => 0., "valueTo" => 1.,
                "duration" => duration,
            }}
        };
        let set = rec! {
            "type" => "set", "arguments" => rec!{"ordering" => "sequentially"},
            "children" => [leaf(f64::INFINITY), leaf(5.)],
        };
        let called = vec![rec! {"name" => "v", "animation" => resource(&set).expect("animator")}];
        let known = rec! {"v" => rec!{"type" => "vector"}};
        let leaves = leaves_of(&rec! {"platform" => "Android"}, called, known).expect("leaves");
        let times: Vec<_> = leaves
            .items()
            .iter()
            .map(|leaf| {
                let call = leaf_call(leaf);
                let values = call.at("spec").at("arguments");
                ["startOffset", "duration"].map(|name| values.at(name).number())
            })
            .collect();
        let endless = Some(f64::INFINITY);
        assert_eq!(times, [[Some(0.), endless], [endless, Some(5.)]]);
    }
}
