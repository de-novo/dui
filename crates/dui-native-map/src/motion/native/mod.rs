//! Motion facts of one native element as animations of the model (source model §9).
//!
//! A fact has `platform`, `from`, where the platform tells the way back from the way there
//! `backwards`, and one `motion`:
//! - `change`: values of `inputs`, or the `box` (`position`, `size` or `both`), move by `spec`
//!   when the application changes them; the box may take a `path`;
//! - `animate`: `input` runs through `values` (`from`, `by`, `to`) or the keyframes of `spec`;
//!   one that takes over from an animation under way has what is `shown` then, and one of a
//!   layer may be `removedAfter` some seconds;
//! - `phases`: `input` goes through `phases` with one of `animations` on the way to each, without
//!   end or `once`;
//! - `group`: several `animations`, each an `animate` fact, run by the clock of `spec`;
//! - `transition`: `transition` says how the element appears and goes away; a piece of `glass`
//!   has the other pieces around it, and a text whose `glyphs` change has those of both texts;
//! - `widget`: a widget of the platform animates its content by itself;
//! - `shared`: the element comes from the box of `matched` on another screen, and `cutBy` is the
//!   nearest shared element around it with a cut of its own;
//! - `effect`: a view animation resource, such as `<alpha>` in a `<set>`; on a child of a group
//!   with a `layoutAnimation`, it waits by the child's `place`;
//! - `scroll`: `input` has one of the `values` by the place of the element in its scroll view;
//! - `scrollTo`: the content of a scroll view moves to a `target` in it, or gets another size;
//! - `started`: the application starts, snaps, stops or seeks a value with `call`, and the facts
//!   around it give the values on both sides;
//! - `pictures`: a sequence of `pictures` takes the place of the element's own, or of its
//!   background with `asBackground`;
//! - `symbol`: an `effect` of Apple's symbols;
//! - `animatedVector`: the animators of an Android animated vector run on the nodes of its
//!   vector, and `animatedSelector`: an Android animated selector runs the transition between
//!   the items its view changes between;
//! - `route`: the page of a Flutter page route that is pushed, or the page below it, moves by
//!   the transition its route and theme choose;
//! - `bodies`: physics move the element among other items;
//! - `navigation`: an Android window or fragment comes or goes by its window animation style,
//!   `navigationBackdrop`: the screen under the windows of a navigation, `windowMove`: a shown
//!   window whose frame moves, and `windowTransition`: its views do by the transition of a side
//!   of the navigation;
//! - `sceneTransition`: the views of an Android scene root change to those of another scene, and
//!   `popupTransition`: an Android popup comes or goes by the transition of its style.
//!
//! `given` has the values that the source reads from the running application. In a fact, a field
//! that is missing is an undefined one of the source, and a call names the arguments that the
//! source leaves undefined on purpose in `unset`.
use super::{F, Read, assembly, overlay, prepare, scroll, solvers};
use crate::drawing;

mod animates;
mod bars;
mod bodies;
mod builders;
mod flings;
mod geometry;
mod glass;
mod glyphs;
mod ink;
mod keys;
mod layers;
mod marks;
mod outlines;
mod phases;
mod pictures;
mod release;
mod routes;
mod running;
mod scene;
mod shared;
mod solved;
mod started;
mod symbols;
mod table;
#[cfg(test)]
mod tests;
mod timing;
mod tracks;
mod transitions;
mod value;
mod visual;
mod waves;
mod widgets;

pub use table::Math;
use value::{given, rec, spelled, truth, with, without};
use widgets::widget;

/// The only field of a record that stands for a value that the caller alone can read, such as a
/// function or a cycle.
pub const HANDLE: &str = "\u{0}handle";

/// The conversion of style facts, which belongs to the caller of the motion.
pub trait Host {
    /// The style and the unresolved style of one style fact.
    fn convert(&self, fact: &F) -> Read<F>;
    /// The style properties that an input of a platform writes.
    fn writes(&self, platform: &str, input: &str) -> Read<Vec<String>>;
    /// Whether a call to the caller failed, so that nothing more is to be converted.
    fn stopped(&self) -> bool {
        false
    }
}
/// The segments of path data, or the reason why there are none.
pub enum Segments {
    Known(F),
    Unknown(String),
}
impl Segments {
    /// The segments that the platforms read from the text.
    pub fn read(data: &str) -> Self {
        let text = F::Text(data.to_owned());
        let segments = drawing::path::segments(&text, &mut drawing::path::Pen::default());
        let written = segments.and_then(|segments| {
            let written = serde_json::to_value(segments).map_err(|error| error.to_string())?;
            serde_json::from_value(written).map_err(|error| error.to_string())
        });
        written.map_or_else(Self::Unknown, Self::Known)
    }
}
/// What surrounds the element whose facts are converted.
pub struct Cx<'a> {
    pub host: &'a dyn Host,
    pub math: Math,
    pub segments: fn(&str) -> Segments,
    /// The transform origin of the element as shares of its size.
    pub origin: F,
    /// Whether the style of the element has a transform.
    pub own_transform: bool,
    pub rtl: bool,
}

/// A rule's own calls with the arguments of the widget put in for `$name`.
fn filled(value: &F, values: &F) -> F {
    match value {
        F::Text(text) => match text.strip_prefix('$').and_then(|name| values.field(name)) {
            Some(value) => filled(value, values),
            None => value.clone(),
        },
        F::List(items) => F::List(items.iter().map(|item| filled(item, values)).collect()),
        F::Record(fields) => F::Record(
            fields
                .iter()
                .map(|(key, item)| (key.clone(), filled(item, values)))
                .collect(),
        ),
        F::Null | F::Bool(_) | F::Number(_) => value.clone(),
    }
}

/// The animations of one fact, before the parts of a fade are cut.
fn emitted(c: &Cx, fact: &F) -> Read<Vec<F>> {
    let platform = animates::platform_of(fact);
    let triggered = |rest: F| with(&rec! {"trigger" => fact.field("trigger")}, rest);
    match fact.string("motion").unwrap_or_default() {
        "change" => animates::change(c, fact),
        "animate" => animates::animate(c, fact),
        "started" => Ok(vec![started::started_motion(c, fact)?]),
        "navigation" => scene::navigation(c, fact),
        "navigationBackdrop" => scene::backdrop(fact),
        "windowMove" => scene::window_move(c, fact),
        "windowTransition" => scene::window_transition(c, fact),
        "sceneTransition" => scene::scene_transition(c, fact),
        "popupTransition" => scene::popup_transition(c, fact),
        // The value of a view that goes through phases.
        "phases" => phases::phase_motion(c, platform, fact)?
            .into_iter()
            .map(|(timing, frames)| {
                Ok(triggered(rec! {
                    "timing" => animates::held(platform, &timing)?,
                    "tracks" => tracks::tracks_of(c, fact, frames, false)?,
                }))
            })
            .collect(),
        "group" => animates::group(c, fact),
        "transition" => animates::transition(c, fact),
        "widget" => widget(c, fact),
        "shared" => animates::shared(c, fact),
        "effect" => animates::effect(c, fact),
        "bodies" => {
            let moves = bodies::body_motion(c, platform, fact)?;
            Ok(vec![animates::holding(platform, &moves)?])
        }
        // An effect that follows the scroll position.
        "scroll" => {
            let run = solved::scrolled(fact)?;
            let frames = run.at("frames").items().to_vec();
            let tracks = tracks::tracks_of(c, fact, frames, false)?;
            Ok(vec![with(
                &without(&run, &["frames"]),
                rec! {"tracks" => tracks},
            )])
        }
        // Content that the application scrolls or that grows, by the timing of the transaction.
        "scrollTo" => {
            let timing = fact
                .field("spec")
                .filter(|spec| truth(Some(spec)))
                .map(|spec| {
                    let run = timing::timing_of(c, platform, Some(spec))?;
                    animates::held(platform, run.at("timing"))
                })
                .transpose()?;
            Ok(vec![solved::scroll_to(fact, timing)?])
        }
        // An effect of a symbol starts as the symbol comes or goes where the fact has a `phase`.
        // Only an effect that stays holds its end: a round hands over to the next one.
        "symbol" => {
            let runs = symbols::symbol_motion(c, platform, fact)?;
            let phase = fact.field("phase").filter(|phase| truth(Some(phase)));
            let trigger = match phase {
                Some(phase) => Some(animates::presence(Some(phase))),
                None => fact.field("trigger").cloned(),
            };
            let head = rec! {"trigger" => trigger};
            Ok(runs.into_iter().map(|run| with(&head, run)).collect())
        }
        "pictures" => Ok(vec![pictures::picture_motion(c, platform, fact)?]),
        "animatedVector" => scene::vector(c, fact),
        "animatedSelector" => scene::selector(c, fact),
        "route" => routes::route_motion(c, platform, fact),
        _ => table::gap_of("The kind of motion is not known", fact.field("motion")),
    }
}

/// A part that Compose fades is also cut to its layer.
fn with_fade_cuts(platform: &str, items: Vec<F>) -> Read<Vec<F>> {
    if platform != "Compose" {
        return Ok(items);
    }
    let written = items.iter().map(F::to_json).collect();
    let cuts = drawing::layers::animations(&platform.into(), &serde_json::Value::Array(written))
        .ok_or("Invalid drawing operation")?;
    let mut items = items;
    let read = |cut: &serde_json::Value| serde_json::from_value::<F>(cut.clone()).ok();
    for cut in cuts.as_array().into_iter().flatten() {
        let index = cut["index"]
            .as_u64()
            .and_then(|at| usize::try_from(at).ok());
        let Some(item) = index.and_then(|index| items.get_mut(index)) else {
            continue;
        };
        if let Some(geometry) = cut.get("geometry").and_then(read) {
            let geometry = with(item.at("geometry"), geometry);
            item.put("geometry", geometry);
        } else if let Some(track) = cut.get("track").and_then(read) {
            let mut tracks = item.at("tracks").items().to_vec();
            tracks.push(track);
            item.put("tracks", F::List(tracks));
        }
    }
    Ok(items)
}

/// What the facts of one element become.
#[derive(Default)]
struct Output {
    animations: Vec<F>,
    parts: Vec<(String, F)>,
    unresolved: Vec<F>,
}
impl Output {
    /// A fact may have many animations. Only those of a fact that was converted take a place in
    /// the order.
    fn add(&mut self, target: &str, from: &F, emitted: Vec<F>) {
        let start = self.animations.len();
        for (index, animation) in emitted.into_iter().enumerate() {
            let order = start + index;
            let part = animation.field("part").filter(|part| truth(Some(part)));
            let node = given(&animation, "node");
            let place = match (part, node) {
                (Some(part), _) => {
                    let id = format!("{target}/{}", spelled(part.field("id")));
                    let part = with(part, rec! {"id" => id.as_str()});
                    match self.parts.iter_mut().find(|(one, _)| *one == id) {
                        Some((_, known)) => *known = part,
                        None => self.parts.push((id.clone(), part)),
                    }
                    F::Text(id)
                }
                (None, Some(node)) => node.clone(),
                (None, None) => F::Text(target.to_owned()),
            };
            let trigger = animation.field("trigger").filter(|v| truth(Some(v)));
            let head = rec! {
                "id" => format!("{target}/motion-{}", order + 1),
                "target" => place,
                "trigger" => trigger,
            };
            let rest = without(&animation, &["trigger", "part", "node"]);
            let mut row = with(&head, rest);
            row.put("order", F::numeric(order as f64));
            row.assign("location", from.field("location"));
            self.animations.push(row);
        }
    }
}

/// The animations of one element and the nodes that the platform adds for them:
/// `{ animations, parts, unresolved }`. A part has a `place`: last `inside` the element, `under`
/// its other content, or `before` or `after` it in its parent, whose box it then covers. One
/// that stands for a glyph has its `text`. `target` is the node of the element.
pub fn native_motion(c: &Cx, target: &str, facts: &[F]) -> F {
    let mut out = Output::default();
    for written in facts {
        let from = written.at("from");
        let run = layers::with_given(&without(written, &["from"])).and_then(|fact| {
            let fact = with(&rec! {"from" => written.field("from")}, fact);
            with_fade_cuts(animates::platform_of(&fact), emitted(c, &fact)?)
        });
        if c.host.stopped() {
            break;
        }
        match run {
            Ok(emitted) => out.add(target, from, emitted),
            Err(reason) => out.unresolved.push(with(from, rec! {"reason" => reason})),
        }
    }
    let parts: Vec<F> = out.parts.into_iter().map(|(_, part)| part).collect();
    rec! {
        "animations" => out.animations,
        "parts" => parts,
        "unresolved" => out.unresolved,
    }
}

/// The answers of the motion that other converters ask for by themselves.
pub mod parts {
    use super::{Cx, F, Math, Read, bodies, scene, solved, timing};

    /// The places of every item of an animator after each of `steps`: `[x, y, angle]`.
    pub fn body_places(math: Math, fact: &F, steps: usize) -> Read<F> {
        let steps = bodies::body_places(math, fact, steps)?;
        let row = |places: Vec<[f64; 3]>| {
            let places = places.into_iter();
            F::List(
                places
                    .map(|at| F::List(at.map(F::numeric).to_vec()))
                    .collect(),
            )
        };
        Ok(F::List(steps.into_iter().map(row).collect()))
    }
    pub fn transition_length(fact: &F) -> Read<f64> {
        scene::transition_length(fact)
    }
    pub fn color_of(value: Option<&F>) -> Read<F> {
        scene::color_of(value)
    }
    /// The place of the transition between two items of a selector, and whether it runs back.
    pub fn chosen(transitions: &[F], from: &F, to: &F) -> Read<Option<(usize, bool)>> {
        scene::chosen(transitions, from, to)
    }
    pub fn timing_of(c: &Cx, platform: &str, spec: Option<&F>) -> Read<F> {
        timing::timing_of(c, platform, spec)
    }
    pub fn curve_of(platform: &str, value: Option<&F>) -> Read<F> {
        timing::curve_of(platform, value)
    }
    pub fn scrolled(fact: &F) -> Read<F> {
        solved::scrolled(fact)
    }
    pub fn scroll_to(fact: &F, timing: Option<F>) -> Read<F> {
        solved::scroll_to(fact, timing)
    }
}
