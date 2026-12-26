//! `@keyframes` animations of the elements of a screen.

use super::declared::{Lists, Source};
use super::nodes::{Nodes, Probes};
use super::parts::{PARTS, others_unset, without_important_others};
use super::probe::{Marks, Rule, Side, with_rules};
use super::tracks::{Frame, Territory, tracks};
use crate::expansion::expand_model_inner;
use crate::options::{ExpandError, ExpandOptions};
use dui_core::motion::{MotionNote, MotionNoteKind};
use dui_core::source_model as sm;
use dui_css::animation_list::{ListedAnimation, ListedTimeline, Scroller, listed_animations};
use sm::animation::{Animation, AnimationTimeline, Easing, TransformPart};
use std::collections::{BTreeMap, BTreeSet};

/// CSS animations stand above transitions and below script animations.
const FIRST_ORDER: u32 = 1_000;

/// One animation of one element, or of a box it generates.
struct Use {
    node: String,
    index: usize,
    listed: ListedAnimation,
    timeline: Option<AnimationTimeline>,
    /// The effect of a script; without one the style sheet starts the animation.
    script: Option<Animation>,
}

pub(super) fn animations(
    source: &Source,
    options: &ExpandOptions,
    base: &Nodes,
    scripted: &[Animation],
    notes: &mut Vec<MotionNote>,
) -> Result<Vec<Animation>, ExpandError> {
    let mut uses = uses(source, base, notes);
    for effect in scripted {
        match scripted_use(effect).filter(|entry| has_frames(source, entry)) {
            Some(entry) => uses.push(entry),
            None => notes.push(MotionNote {
                animation: effect.id.clone(),
                target: effect.target.clone(),
                property: None,
                kind: MotionNoteKind::Open(UNREAD_FRAMES),
            }),
        }
    }
    let split = names_with_parts(source, &uses);
    let mut animations = Vec::new();
    for names in independent_groups(&uses, base) {
        let group: Vec<&Use> = (uses.iter())
            .filter(|animation| names.contains(animation.listed.name.as_str()))
            .collect();
        let probes = probe(source, options, &names, &group, &split)?;
        let marked: BTreeSet<&str> = group.iter().map(|entry| entry.node.as_str()).collect();
        for entry in &group {
            let Some(definition) = source.definition(&entry.listed.name) else {
                continue;
            };
            let frames = Frame::all(definition, &entry.listed);
            let territory = Territory {
                node: &entry.node,
                base,
                marked: &marked,
                probes: &probes,
                parts: split.contains(entry.listed.name.as_str()),
                easing: &entry.listed.easing,
            };
            notes.extend(
                territory
                    .unmodeled(&frames)
                    .into_iter()
                    .map(|css| MotionNote {
                        animation: animation_id(entry),
                        target: entry.node.clone(),
                        property: None,
                        kind: MotionNoteKind::Unmodeled(css.to_owned()),
                    }),
            );
            for (node, tracks) in tracks(&territory, &frames, &animation_id(entry), notes) {
                animations.push(animation(entry, node, tracks, base));
            }
        }
    }
    Ok(animations)
}

/// The animations of the new state that ran in the old one too: a change of state starts
/// only the names a node did not have before (CSS Animations 1 §4.2).
pub(super) fn continued(
    (old_source, old): (&Source, &Nodes),
    (source, new): (&Source, &Nodes),
) -> Vec<MotionNote> {
    let mut unread = Vec::new();
    let before = uses(old_source, old, &mut unread);
    let before: BTreeSet<(&str, &str)> = (before.iter())
        .map(|entry| (entry.node.as_str(), entry.listed.name.as_str()))
        .collect();
    let continued = uses(source, new, &mut unread).into_iter().filter(|entry| {
        entry.listed.timeline == ListedTimeline::Clock
            && before.contains(&(entry.node.as_str(), entry.listed.name.as_str()))
    });
    continued
        .map(|entry| MotionNote {
            animation: animation_id(&entry),
            target: entry.node,
            property: None,
            kind: MotionNoteKind::Open(BEGAN_BEFORE),
        })
        .collect()
}

/// The reason for an animation whose time is counted from the change for want of a better.
pub const BEGAN_BEFORE: &str = "it began before the change, at a time that is not given";

const UNREAD_FRAMES: &str = "its keyframes are conditional or cannot be read";

fn has_frames(source: &Source, entry: &Use) -> bool {
    let definition = source.definition(&entry.listed.name);
    definition.is_some_and(|definition| !definition.frames.is_empty())
}

/// The use of a definition by an effect of a script. Its curve is that of the whole
/// iteration, and a segment without one of its own is linear (Web Animations 1 §5.3).
fn scripted_use(effect: &Animation) -> Option<Use> {
    Some(Use {
        node: effect.target.clone(),
        index: 0,
        listed: ListedAnimation {
            name: effect.keyframes.clone()?,
            timing: effect.timing.clone(),
            easing: Easing::Linear,
            composition: effect.composition.unwrap_or_default(),
            timeline: ListedTimeline::Clock,
            range: None,
        },
        timeline: None,
        script: Some(effect.clone()),
    })
}

fn animation_id(entry: &Use) -> String {
    if let Some(effect) = &entry.script {
        return effect.id.clone();
    }
    format!("{}/animation-{}", entry.node, entry.index)
}

fn animation(
    entry: &Use,
    node: String,
    tracks: Vec<sm::animation::AnimationTrack>,
    base: &Nodes,
) -> Animation {
    let own = animation_id(entry);
    let id = if node == entry.node {
        own
    } else {
        format!("{own}/{node}")
    };
    if let Some(effect) = &entry.script {
        return Animation {
            id,
            target: node,
            tracks,
            keyframes: None,
            ..effect.clone()
        };
    }
    let owner = &base.0[&entry.node];
    Animation {
        id,
        start_ms: None,
        timeline: entry.timeline.clone(),
        target: node,
        trigger: None,
        timing: entry.listed.timing.clone(),
        composition: Some(entry.listed.composition).filter(|c| *c != Default::default()),
        order: FIRST_ORDER.saturating_add(u32::try_from(entry.index).unwrap_or(u32::MAX)),
        tracks,
        keyframes: None,
        geometry: None,
        reduced_motion: None,
        location: (owner.unmodeled.iter())
            .find(|style| style.css_property.contains("animation"))
            .map_or(&owner.location, |style| &style.location)
            .clone(),
    }
}

fn timeline<'a>(
    listed: &ListedAnimation,
    node: &str,
    base: &'a Nodes,
    sources: &std::cell::OnceCell<super::timelines::Sources<'a>>,
) -> Result<Option<AnimationTimeline>, &'static str> {
    let range = listed.range;
    Ok(match &listed.timeline {
        ListedTimeline::Clock => None,
        ListedTimeline::Scroll(axis, scroller) => Some(AnimationTimeline::Scroll {
            axis: *axis,
            source: match scroller {
                Scroller::Nearest => None,
                Scroller::Root => base.chain(node).last().map(str::to_owned),
                Scroller::Own => Some(node.to_owned()),
            },
            range,
        }),
        ListedTimeline::View(axis) => Some(AnimationTimeline::View {
            axis: *axis,
            subject: Some(node.to_owned()),
            range,
        }),
        ListedTimeline::Named(name) => Some(
            sources
                .get_or_init(|| super::timelines::Sources::new(base))
                .resolve(node, name, range)?,
        ),
    })
}

/// Every animation with a readable definition. A name without a definition animates nothing
/// (CSS Animations 1 §4.1); every other gap is noted.
fn uses(source: &Source, base: &Nodes, notes: &mut Vec<MotionNote>) -> Vec<Use> {
    let mut uses = Vec::new();
    let sources = std::cell::OnceCell::new();
    for (node, styled) in &base.0 {
        let lists = Lists::animation(styled);
        if lists.is_empty() {
            continue;
        }
        let mut note = |animation: String, reason| {
            notes.push(MotionNote {
                animation,
                target: node.clone(),
                property: None,
                kind: MotionNoteKind::Open(reason),
            });
        };
        let listed = match lists.values().map(|values| listed_animations(&values)) {
            Some(Ok(listed)) => listed,
            Some(Err(property)) => {
                note(property.into(), "the value of this property cannot be read");
                continue;
            }
            None => {
                note("animation".into(), "two shorthands set parts of one list");
                continue;
            }
        };
        for (index, listed) in listed.into_iter().enumerate() {
            match source.definition(&listed.name) {
                None => {}
                Some(definition) if definition.frames.is_empty() => {
                    let empty = definition.properties.is_empty() && !definition.properties_unknown;
                    if !empty {
                        note(listed.name, UNREAD_FRAMES);
                    }
                }
                Some(_) => match timeline(&listed, node, base, &sources) {
                    Ok(timeline) => uses.push(Use {
                        node: node.clone(),
                        index,
                        listed,
                        timeline,
                        script: None,
                    }),
                    Err(reason) => note(listed.name, reason),
                },
            }
        }
    }
    uses
}

/// The names whose transforms are kept in parts: those that write `translate`, `rotate` or
/// `scale`, and those that share an element with one of them.
fn names_with_parts<'a>(source: &Source, uses: &'a [Use]) -> BTreeSet<&'a str> {
    let writes_part = |name: &str| {
        let definition = source.definition(name);
        (definition
            .into_iter()
            .flat_map(|definition| &definition.properties))
        .any(|property| matches!(property.as_str(), "translate" | "rotate" | "scale"))
    };
    let mut names: BTreeSet<&str> = (uses.iter())
        .map(|entry| entry.listed.name.as_str())
        .filter(|name| writes_part(name))
        .collect();
    loop {
        let nodes: BTreeSet<&str> = (uses.iter())
            .filter(|entry| names.contains(entry.listed.name.as_str()))
            .map(|entry| entry.node.as_str())
            .collect();
        let before = names.len();
        names.extend(
            (uses.iter())
                .filter(|entry| nodes.contains(entry.node.as_str()))
                .map(|entry| entry.listed.name.as_str()),
        );
        if names.len() == before {
            return names;
        }
    }
}

/// Names whose elements are not inside each other can be probed at once, because then every
/// difference belongs to exactly one of them.
fn independent_groups<'a>(uses: &'a [Use], base: &Nodes) -> Vec<BTreeSet<&'a str>> {
    let mut nodes: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for entry in uses {
        let name = entry.listed.name.as_str();
        nodes.entry(name).or_default().insert(&entry.node);
    }
    let inside = |inner: &BTreeSet<&str>, outer: &BTreeSet<&str>| {
        (inner.iter()).any(|node| base.chain(node).any(|id| outer.contains(id)))
    };
    let mut groups: Vec<BTreeSet<&str>> = Vec::new();
    for (name, own) in &nodes {
        let free = groups.iter_mut().find(|group| {
            (group.iter()).all(|other| !inside(own, &nodes[other]) && !inside(&nodes[other], own))
        });
        match free {
            Some(group) => {
                group.insert(name);
            }
            None => groups.push(BTreeSet::from([*name])),
        }
    }
    groups
}

/// One expansion for each keyframe index, and one more for each part of the transform that
/// a keyframe writes. The index after the last keyframe holds the parts without animation.
fn probe(
    source: &Source,
    options: &ExpandOptions,
    names: &BTreeSet<&str>,
    group: &[&Use],
    split: &BTreeSet<&str>,
) -> Result<Probes, ExpandError> {
    let definitions: Vec<&sm::BuiltCssKeyframes> = names
        .iter()
        .filter_map(|name| source.definition(name))
        .collect();
    let mut marks = Marks::default();
    let mut sides = BTreeSet::new();
    for entry in group {
        let (element, side) = Side::split(&entry.node);
        marks.add(
            element,
            &token(&entry.listed.name, side, definitions.as_slice()),
        );
        sides.insert((entry.listed.name.as_str(), side));
    }
    let last = definitions
        .iter()
        .map(|d| d.frames.len())
        .max()
        .unwrap_or_default();
    let mut variants: Vec<(usize, Option<TransformPart>)> = (0..last).map(|i| (i, None)).collect();
    if definitions.iter().any(|d| split.contains(d.name.as_str())) {
        variants.extend(
            PARTS
                .into_iter()
                .flat_map(|(part, _)| (0..=last).map(move |index| (index, Some(part)))),
        );
    }
    let mut probes = Probes::new();
    for (index, part) in variants {
        let mut rules = Vec::new();
        for definition in &definitions {
            let declarations = declarations(definition, index, part);
            if declarations.is_empty() {
                continue;
            }
            for (_, side) in sides.iter().filter(|(name, _)| *name == definition.name) {
                rules.push(Rule {
                    token: token(&definition.name, *side, &definitions),
                    side: *side,
                    declarations: declarations.clone(),
                });
            }
        }
        let model = match part {
            Some(part) => with_rules(&without_important_others(&source.still, part), rules),
            None => with_rules(&source.still, rules),
        };
        let expanded = expand_model_inner(&model, options, false, &marks)?;
        probes.insert((index, part), Nodes::of(&expanded.model, &source.colors));
    }
    Ok(probes)
}

fn token(name: &str, side: Side, definitions: &[&sm::BuiltCssKeyframes]) -> String {
    let index = definitions
        .iter()
        .position(|definition| definition.name == name);
    format!("k{}{side:?}", index.unwrap_or_default())
}

/// What a keyframe declares. CSS Animations 1 §3 ignores important declarations. An isolated
/// part has the other parts of the transform set to `none`.
fn declarations(
    definition: &sm::BuiltCssKeyframes,
    index: usize,
    part: Option<TransformPart>,
) -> Vec<sm::BuiltCssDeclaration> {
    let frame = definition.frames.get(index);
    let own = frame.into_iter().flat_map(|frame| &frame.declarations);
    let mut declarations: Vec<_> = own
        .filter(|declaration| !declaration.important)
        .filter(|declaration| !declaration.css_property.starts_with("animation"))
        .cloned()
        .collect();
    if let Some(part) = part {
        declarations.extend(others_unset(part, &definition.location));
    }
    declarations
}
