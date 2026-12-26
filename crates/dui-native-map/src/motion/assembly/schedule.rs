//! A set shares duration and interpolator, but only the first child of a
//! sequential set inherits its delay. Empty children consume no device frame.
use super::*;
pub(super) const REVEAL: &str = "com.android.internal.transition.EpicenterTranslateClipReveal";
pub(super) fn inherited(node: &F, parent: &F) -> F {
    let mut out = node.clone();
    if name(node) == "autoTransition" {
        out.put("type", text("transitionSet"));
        out.put(
            "arguments",
            overlay(
                args(node),
                &obj([("transitionOrdering", text("sequential"))]),
            ),
        );
        let fade = |mode| {
            obj([
                ("type", text("fade")),
                ("arguments", obj([("fadingMode", text(mode))])),
            ])
        };
        let mut list = vec![
            fade("fade_out"),
            obj([("type", text("changeBounds"))]),
            fade("fade_in"),
        ];
        list.extend_from_slice(children(node));
        out.put("children", F::List(list));
    }
    let set = name(parent) == "transitionSet";
    for k in ["duration", "interpolator"] {
        let given = args(node)
            .field(k)
            .filter(|v| k != "duration" || v.number().is_some_and(|x| x >= 0.));
        out.assign(
            k,
            if set {
                parent.field(k).filter(|x| exists(x)).or(given)
            } else {
                given
            },
        );
    }
    let list = children(&out)
        .iter()
        .map(|c| {
            if name(c) == "targets" {
                c.clone()
            } else {
                inherited(c, &out)
            }
        })
        .collect();
    out.put("children", F::List(list));
    out
}
pub(super) fn parts(v: &F) -> impl Iterator<Item = &F> {
    children(v).iter().filter(|c| name(c) != "targets")
}
pub(super) fn sequential(node: &F) -> bool {
    args(node).string("transitionOrdering") == Some("sequential")
}
pub(super) fn start(node: &F) -> f64 {
    num(args(node), "startDelay", 0.).max(0.)
}
pub(super) fn unknown(node: &F) -> String {
    gap(
        if name(node) == "transition" {
            "A transition of its own class is code that the resource names"
        } else {
            "The transition is not known"
        },
        node.string("class").unwrap_or(name(node)),
    )
}
pub(super) struct Scene {
    pub root: [f64; 4],
    pub size: [f64; 2],
    pub epicenter: Option<[f64; 4]>,
    pub density: Option<f64>,
    pub rate: Option<f64>,
    pub rtl: bool,
    pub phase: &'static str,
    pub elevation: Option<f64>,
}
pub(super) struct Run<'a> {
    pub view: &'a F,
    pub leaf: &'a F,
    pub delay: f64,
    pub phase: &'a str,
    pub pixels: [f64; 4],
}
impl Run<'_> {
    pub fn duration(&self) -> f64 {
        num(self.leaf, "duration", 300.)
    }
    pub fn movement(&self) -> bool {
        matches!(name(self.leaf), "changeBounds" | "changeTransform")
    }
    pub fn arguments(&self, delay: f64) -> F {
        let mut t = obj([("duration", n(self.duration())), ("startOffset", n(delay))]);
        if truth(self.leaf.at("interpolator")) {
            t.put("interpolator", self.leaf.at("interpolator").clone())
        } else if matches!(name(self.leaf), "explode" | "slide") {
            t.put(
                "interpolator",
                text(if self.phase == "enter" {
                    "decelerate_interpolator"
                } else {
                    "accelerate_interpolator"
                }),
            )
        }
        t
    }
}
pub(super) struct Plan<'a> {
    pub runs: Vec<Run<'a>>,
    pub end: f64,
}
pub(super) fn schedule<'a>(tree: &'a F, views: &'a [F], scene: &Scene) -> Read<Plan<'a>> {
    let mut runs = vec![];
    let end = visit(
        tree,
        &views.iter().collect::<Vec<_>>(),
        scene,
        0.,
        0.,
        &mut runs,
    )?;
    Ok(Plan { runs, end })
}
fn visit<'a>(
    node: &'a F,
    views: &[&'a F],
    scene: &Scene,
    at: f64,
    delay: f64,
    runs: &mut Vec<Run<'a>>,
) -> Read<f64> {
    let mut taken = vec![];
    for &v in views {
        if views::takes(node, v)? {
            taken.push(v)
        }
    }
    let wait = delay + start(node);
    let kind = name(node);
    let first = runs.len();
    match kind {
        "transitionSet" => {
            let seq = sequential(node);
            let mut end = at;
            let mut next = at;
            let mut children = parts(node).enumerate().peekable();
            while let Some((index, child)) = children.next() {
                let count = runs.len();
                let finish = visit(
                    child,
                    &taken,
                    scene,
                    next,
                    if seq && index > 0 { 0. } else { wait },
                    runs,
                )?;
                if seq {
                    end = finish;
                    next = end;
                    if children.peek().is_some() && count != runs.len() {
                        let rate = scene.rate.ok_or(
                            "A set runs its next transition on the frame after the last one ended, and the frames are those of the device's refresh rate",
                        )?;
                        next = six_decimals(
                            ((end * rate / 1000. - 1e-5).ceil() + 1.) * (1000. / rate),
                        );
                    }
                } else if end.is_nan() || finish.is_nan() {
                    end = f64::NAN
                } else {
                    end = end.max(finish)
                }
            }
            return Ok(end);
        }
        "changeBounds"
        | "changeTransform"
        | "changeClipBounds"
        | "changeImageTransform"
        | "changeScroll" => {
            if kind != "changeBounds" {
                if taken
                    .iter()
                    .any(|v| v.at("differs").items().contains(&text(kind)))
                {
                    return Err(gap(
                        "The views of the two scenes differ in what this transition changes",
                        kind,
                    ));
                }
                if kind != "changeTransform" || no(args(node), "reparent") {
                    return Ok(at);
                }
            }
            for child in parts(node) {
                let ty = name(child).to_ascii_lowercase();
                if ty.contains("pathmotion") || ty.contains("arcmotion") {
                    return Err(gap(
                        "A path motion moves the view along a curve",
                        name(child),
                    ));
                }
            }
            taken.retain(|v| {
                if kind == "changeBounds" {
                    yes(v, "moved")
                } else {
                    yes(v, "reparented") && yes(v, "parentMoves")
                }
            });
        }
        "transition" if scene.elevation.is_some() && node.string("class") == Some(REVEAL) => {}
        "slide" | "explode" | "fade" => {
            return visibility::place(node, &taken, scene, at, wait, runs);
        }
        _ => return Err(unknown(node)),
    }
    for view in taken {
        runs.push(Run {
            view,
            leaf: node,
            delay: at + wait,
            phase: scene.phase,
            pixels: [0.; 4],
        })
    }
    Ok(if runs.len() > first || kind == "transition" {
        at + wait + num(node, "duration", 300.)
    } else {
        at
    })
}
