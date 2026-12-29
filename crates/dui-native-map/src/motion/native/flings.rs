//! Flings of Compose that snap to an item, a page or an anchor. The specs are read only where the
//! movement needs them: a fling that stands still has no decay, and one that is already at its place
//! no spring.
use super::release::observed;
use super::solved::opt_number;
use super::table::{Known, gap, gap_of, number_of};
use super::timing::timing_of;
use super::value::{coerced, each, given, is, named, rec, with};
use super::{Cx, F, Read};
use crate::motion::solvers::sample::Action;

/// The fact of a fling with the readers that all of its kinds share.
struct Fling<'a> {
    platform: &'a str,
    fact: &'a F,
    rule: &'a F,
}
impl Fling<'_> {
    fn number(&self, value: Option<&F>, name: &str) -> Read<f64> {
        number_of(self.platform, value, name)
    }
    fn field(&self, name: &str) -> Read<f64> {
        self.number(self.fact.field(name), name)
    }
    fn list(&self, name: &str) -> Read<Vec<f64>> {
        each(self.fact.at(name).items(), |n| self.number(Some(n), name))
    }
    fn argument(&self, key: &str) -> Option<&F> {
        named(self.fact.at("arguments"), self.rule.at(key))
    }
    /// A spec that the call takes, or the one it has without it.
    fn spec(&self, name: &str, usual: &str) -> F {
        let written = self.argument(name).filter(|v| *v != &F::Null);
        match written {
            Some(name) if name.text().is_some() => rec! {"type" => name},
            Some(spec) => spec.clone(),
            None => self.rule.at(usual).clone(),
        }
    }
    fn threshold(&self) -> f64 {
        coerced(self.rule.field("threshold"))
    }
    /// The decay of the spec from the speed that the argument `name` takes.
    fn decay(&self, c: &Cx, name: &str, velocity: f64) -> Read<(F, F)> {
        let spec = self.spec("decaySpec", "decay");
        let args = with(spec.at("arguments"), rec! {name => velocity});
        let call = with(&spec, rec! {"arguments" => args});
        Ok((spec, timing_of(c, self.platform, Some(&call))?))
    }
    fn run(&self, run: &F) -> F {
        rec! {
            "timing" => run.field("timing"),
            "property" => self.fact.field("input"),
            "frames" => run.field("frames"),
        }
    }
    fn framed(&self, c: &Cx, frames: &F) -> Read<F> {
        let run = c.math.sample(Action::Framed, rec! {"frames" => frames})?;
        Ok(self.run(&run))
    }
    fn sprung(&self, c: &Cx, spec: &F, start: F, frames: &F) -> Read<F> {
        let run = timing_of(c, self.platform, Some(spec))?;
        let easing = run.at("timing").at("easing");
        if easing.string("kind") != Some("spring") {
            return gap_of(
                "The way to the snap point is not a spring",
                spec.field("type"),
            );
        }
        let usual = F::numeric(self.threshold());
        let near = given(spec.at("arguments"), "visibilityThreshold").unwrap_or(&usual);
        let near = self.number(Some(near), "visibilityThreshold")?;
        let more = rec! {"spring" => easing, "threshold" => near, "frames" => frames};
        let run = c.math.sample(Action::Snap, with(&start, more))?;
        Ok(self.run(&run))
    }
}

struct Pager {
    size: f64,
    spacing: f64,
    count: f64,
    bounds: Vec<f64>,
    drag: f64,
    positions: Option<Vec<f64>>,
}
fn pager_of(fling: &Fling) -> Read<Pager> {
    let fact = fling.fact;
    let is_list = |key: &str| matches!(fact.at(key), F::List(_));
    if !fact.has("pageSize") || !fact.has("pageCount") || !is_list("bounds") {
        return gap("pagerFling");
    }
    if !fact.has("dragDelta") {
        return gap("pagerDrag");
    }
    let zero = F::numeric(0.);
    let spacing = given(fact, "pageSpacing").unwrap_or(&zero);
    Ok(Pager {
        size: fling.field("pageSize")?,
        spacing: fling.number(Some(spacing), "pageSpacing")?,
        count: fling.field("pageCount")?,
        bounds: fling.list("bounds")?,
        drag: fling.field("dragDelta")?,
        positions: positions_of(fling)?,
    })
}
/// Where each page snaps in the viewport: at its start, or where the layout puts it, as a carousel
/// does by its keylines (KeylineSnapPosition); the adapter gives those as `snapPositions`.
fn positions_of(fling: &Fling) -> Read<Option<Vec<f64>>> {
    let Some(positions) = fling.fact.field("snapPositions") else {
        return Ok(None);
    };
    let count = coerced(fling.fact.field("pageCount"));
    if !matches!(positions, F::List(_)) || positions.items().len() as f64 != count {
        return gap("The snap positions are not one for each page");
    }
    fling.list("snapPositions").map(Some)
}
/// The most pages that a fling goes, or nothing where no distance limits it.
fn pages_limit(fling: &Fling) -> Read<Option<f64>> {
    let rule = fling.rule;
    if rule.string("pages") == Some("suggested") {
        return Ok(None);
    }
    let Some(distance) = fling.argument("snapDistance") else {
        return Ok(Some(coerced(rule.field("pages"))));
    };
    let name = distance.field("type");
    if name != rule.field("atMost") {
        return gap_of(
            "A snap distance of the application decides how far the fling goes",
            name.filter(|v| *v != &F::Null).or(Some(distance)),
        );
    }
    let pages = given(distance.at("arguments"), "pages")
        .or_gap("The snap distance names no number of pages")?;
    let pages = fling.number(Some(pages), "pages")?;
    Ok(Some(pages).filter(|n| *n != f64::INFINITY))
}

/// The facts of the layout and the screen that the fling needs.
struct Layout {
    from: f64,
    velocity: f64,
    pager: Option<Pager>,
    item: Option<f64>,
    points: Vec<f64>,
    frame: f64,
    density: f64,
}
fn layout_of(fling: &Fling) -> Read<Layout> {
    let fact = fling.fact;
    if !fact.has("velocity") {
        return gap("flingSpeed");
    }
    let from = fact.at("values").field("from").or_gap("startedValues")?;
    let pager = (fling.rule.string("kind") == Some("pager"))
        .then(|| pager_of(fling))
        .transpose()?;
    let laid_out = fact.has("itemSize") && matches!(fact.at("snapPoints"), F::List(_));
    if pager.is_none() && !laid_out {
        return gap("snapLayout");
    }
    if !fact.has("frameMs") || !fact.has("density") {
        return gap("snapFrames");
    }
    let items = pager.is_none();
    Ok(Layout {
        from: fling.number(Some(from), "from")?,
        velocity: fling.field("velocity")?,
        pager,
        item: items.then(|| fling.field("itemSize")).transpose()?,
        points: if items {
            fling.list("snapPoints")?
        } else {
            vec![]
        },
        frame: fling.field("frameMs")?,
        density: fling.field("density")?,
    })
}

/// The way of the decay to the last place before the snap.
fn approach(c: &Cx, fling: &Fling, layout: &Layout) -> Read<F> {
    let rule = fling.rule;
    let velocity = layout.velocity;
    let mut input = rec! {
        "platform" => fling.platform,
        "from" => layout.from,
        "velocity" => velocity,
        "points" => layout.pager.is_none().then(|| layout.points.clone()),
        "itemSize" => layout.item,
        "frameMs" => layout.frame,
        "density" => observed(layout.density),
        "pager" => layout.pager.is_some(),
        "whole" => rule.field("whole"),
        "minFlingDp" => rule.field("minFlingDp"),
    };
    if velocity != 0. {
        let (spec, decay) = fling.decay(c, "initialVelocity", velocity)?;
        let kind = decay.at("timing").at("easing").string("kind");
        if !matches!(kind, Some("points" | "decay")) {
            return gap_of(
                "The decay of the approach is not one whose place is known at each frame",
                spec.field("type"),
            );
        }
        let decay = rec! {
            "distance" => decay.field("distance"),
            "timing" => decay.field("timing"),
        };
        input.put("decay", decay);
    }
    if let Some(pager) = &layout.pager {
        let limit = if velocity != 0. && pager.size + pager.spacing != 0. {
            pages_limit(fling)?
        } else {
            None
        };
        let threshold = fling.argument("positional").filter(|v| *v != &F::Null);
        let pages = rec! {
            "pageSize" => pager.size,
            "spacing" => pager.spacing,
            "count" => pager.count,
            "bounds" => pager.bounds.clone(),
            "drag" => observed(pager.drag),
            "rtl" => is(fling.fact.field("rtl"), true),
            "positions" => pager.positions.clone(),
            "limit" => limit,
            "name" => rule.field("positional"),
            "threshold" => threshold.or_else(|| rule.field("positionalDefault")),
        };
        input.put("pages", pages);
    }
    c.math.sample(Action::Approach, input)
}

/// The fling of a list or a pager that snaps to one of its items.
pub(super) fn snap_fling(c: &Cx, platform: &str, fact: &F, rule: &F) -> Read<F> {
    let fling = Fling {
        platform,
        fact,
        rule,
    };
    // The provider that says where the fling snaps: one of the lazy layouts, whose rules are known.
    if rule.has("provider") {
        let written = fling.argument("provider");
        let name = written.and_then(|v| v.field("type")).or(written);
        let known = rule.at("providers").items();
        if !name.is_some_and(|name| known.contains(name)) {
            return gap_of("snapProvider", name);
        }
    }
    let layout = layout_of(&fling)?;
    let start = approach(c, &fling, &layout)?;
    let frames = start.at("frames");
    if start.at("distance").number() == Some(0.) {
        return fling.framed(c, frames);
    }
    let spec = fling.spec("snapSpec", "snap");
    let more = rec! {"whole" => rule.field("whole"), "frameMs" => layout.frame};
    fling.sprung(c, &spec, with(&start, more), frames)
}

struct Anchored {
    from: f64,
    velocity: f64,
    anchors: Vec<f64>,
    density: f64,
    frame: f64,
}
fn anchored_of(fling: &Fling, needs_anchors: bool) -> Read<Anchored> {
    let fact = fling.fact;
    if !fact.has("velocity") {
        return gap("flingSpeed");
    }
    let from = fact.at("values").field("from").or_gap("startedValues")?;
    if needs_anchors && !matches!(fact.at("anchors"), F::List(_)) {
        return gap("anchoredLayout");
    }
    if !fact.has("frameMs") || !fact.has("density") {
        return gap("snapFrames");
    }
    Ok(Anchored {
        from: fling.number(Some(from), "from")?,
        velocity: fling.field("velocity")?,
        anchors: if needs_anchors {
            fling.list("anchors")?
        } else {
            vec![]
        },
        density: fling.field("density")?,
        frame: fling.field("frameMs")?,
    })
}
/// The way to `to` by the snap spec: a spring takes the speed and stops at the target, a spec of
/// its own length does not take it.
fn snapped(c: &Cx, fling: &Fling, spec: &F, at: &Anchored, to: Option<f64>) -> Read<F> {
    let start = F::List(vec![F::List(vec![F::numeric(0.), F::numeric(at.from)])]);
    if to == Some(at.from) {
        return fling.framed(c, &start);
    }
    let run = timing_of(c, fling.platform, Some(spec))?;
    let timing = run.at("timing");
    if timing.at("easing").string("kind") != Some("spring") {
        return Ok(rec! {
            "timing" => with(timing, rec!{"fill" => "both"}),
            "property" => fling.fact.field("input"),
            "from" => at.from,
            "to" => to,
        });
    }
    let begin = rec! {
        "ms" => 0.,
        "place" => at.from,
        "speed" => at.velocity,
        "distance" => to.unwrap_or(f64::NAN) - at.from,
        "frameMs" => at.frame,
    };
    fling.sprung(c, spec, begin, &start)
}

/// The fling of AnchoredDraggableDefaults.
pub(super) fn anchored_fling(c: &Cx, platform: &str, fact: &F, rule: &F) -> Read<F> {
    let fling = Fling {
        platform,
        fact,
        rule,
    };
    let at = anchored_of(&fling, true)?;
    let spec = fling.spec("snapSpec", "snap");
    let positional = fling.argument("positional");
    let to = c.math.sample(
        Action::Anchor,
        rec! {
            "from" => at.from,
            "velocity" => observed(at.velocity),
            "anchors" => at.anchors.clone(),
            "density" => observed(at.density),
            "frameMs" => at.frame,
            "minFlingDp" => rule.field("minFlingDp"),
            "half" => rule.field("half"),
            "custom" => positional.is_some() && positional != rule.field("positionalDefault"),
        },
    )?;
    if to.text() == Some("custom") {
        let name = positional.and_then(|v| given(v, "type")).or(positional);
        return gap_of(
            "A positional threshold of the application decides where the box goes",
            name,
        );
    }
    snapped(c, &fling, &spec, &at, to.number())
}

/// animateToWithDecay: the decay to the target when it reaches it, the snap spec otherwise.
pub(super) fn decays_to(c: &Cx, platform: &str, fact: &F, rule: &F) -> Read<F> {
    let fling = Fling {
        platform,
        fact,
        rule,
    };
    let at = anchored_of(&fling, false)?;
    let to = fact.at("values").field("to").or_gap("startedValues")?;
    let to = fling.number(Some(to), "to")?;
    let snap = || {
        let spec = fling.spec("snapSpec", "snap");
        snapped(c, &fling, &spec, &at, Some(to))
    };
    let way = to - at.from;
    if way == 0. || at.velocity == 0. || at.velocity * way < 0. {
        return snap();
    }
    let name = rule.string("velocity").unwrap_or_default();
    let (spec, decay) = fling.decay(c, name, at.velocity)?;
    if !decay.has("distance") {
        return gap_of("The spec of a fling is not a decay", spec.field("type"));
    }
    if opt_number(&decay, "distance").abs() < way.abs() {
        return snap();
    }
    let run = c.math.sample(
        Action::DecayTo,
        rec! {
            "from" => at.from,
            "to" => to,
            "frameMs" => at.frame,
            "decay" => rec!{
                "distance" => decay.field("distance"),
                "timing" => decay.field("timing"),
            },
        },
    )?;
    Ok(fling.run(&run))
}
