//! The differences between a screen and its keyframes, as tracks of values.

use super::halfway::changes_halfway;
use super::keyframes::Probes;
use super::nodes::{Nodes, telling};
use super::parts::PARTS;
use crate::cascade::{logical_competitors, model_properties_for_css_property};
use dui_core::motion::{MotionNote, MotionNoteKind};
use dui_core::source_model as sm;
use dui_css::animation_list::{ListedAnimation, composition};
use dui_css::easing::easing;
use sm::animation::{
    AnimationComposition, AnimationKeyframe, AnimationTrack, ColorBlend, Easing, ImageBlend,
    TransformPart,
};
use sm::{StyleProperty, StyleValue};
use std::collections::BTreeSet;

/// One keyframe block.
pub(super) struct Frame<'a> {
    offsets: &'a [f64],
    /// The longhands it writes.
    writes: BTreeSet<&'a str>,
    /// The curve to the next keyframe, `None` when it cannot be read.
    easing: Option<Easing>,
    composition: Option<AnimationComposition>,
}

impl<'a> Frame<'a> {
    pub fn all(definition: &'a sm::BuiltCssKeyframes, listed: &ListedAnimation) -> Vec<Self> {
        (definition.frames.iter())
            .map(|frame| Self::of(frame, listed))
            .collect()
    }

    fn of(frame: &'a sm::BuiltCssKeyframe, listed: &ListedAnimation) -> Self {
        let declared = |name: &str| {
            (frame.declarations.iter().rev())
                .find(|declaration| {
                    let property = declaration.css_property.as_str();
                    property.strip_prefix("-webkit-").unwrap_or(property) == name
                })
                .and_then(|declaration| declaration.from.text.split_once(':'))
                .map(|(_, value)| value.trim_end_matches(';').trim())
        };
        let own = frame
            .declarations
            .iter()
            .filter(|declaration| !declaration.important);
        Self {
            offsets: &frame.offsets,
            writes: own.flat_map(written).collect(),
            easing: match declared("animation-timing-function") {
                Some(raw) => easing(raw),
                None => Some(listed.easing.clone()),
            },
            composition: declared("animation-composition").and_then(composition),
        }
    }
}

/// The longhands a declaration writes. A property the grammar does not know is its own.
fn written(declaration: &sm::BuiltCssDeclaration) -> Vec<&str> {
    let longhands = (declaration.longhands.iter()).chain(&declaration.omitted_longhand_resets);
    let names: Vec<&str> = longhands
        .map(|longhand| longhand.css_property.as_str())
        .collect();
    if names.is_empty() {
        return vec![&declaration.css_property];
    }
    names
}

/// The nodes one animation can change: its element and what lies inside, up to the next
/// animated element.
pub(super) struct Territory<'a> {
    pub node: &'a str,
    pub base: &'a Nodes,
    pub marked: &'a BTreeSet<&'a str>,
    pub probes: &'a Probes,
    /// The transform is kept in parts.
    pub parts: bool,
    /// The curve of the animation, which a missing first keyframe has.
    pub easing: &'a Easing,
}

/// The tracks of each node the animation changes.
pub(super) fn tracks(
    territory: &Territory<'_>,
    frames: &[Frame<'_>],
    animation: &str,
    notes: &mut Vec<MotionNote>,
) -> Vec<(String, Vec<AnimationTrack>)> {
    let mut found = Vec::new();
    for node in territory.nodes() {
        let mut tracks = Vec::new();
        if territory.changes_text(node) {
            notes.push(MotionNote {
                animation: animation.to_owned(),
                target: node.to_owned(),
                property: None,
                kind: MotionNoteKind::Unmodeled("content".into()),
            });
        }
        for property in territory.changed(node, frames.len()) {
            if property == StyleProperty::Transform && territory.parts && node == territory.node {
                continue;
            }
            let mut note = |reason| {
                notes.push(MotionNote {
                    animation: animation.to_owned(),
                    target: node.to_owned(),
                    property: Some(property),
                    kind: MotionNoteKind::Open(reason),
                });
            };
            let writes = territory.writers(node, property, frames);
            let value = |index: usize| territory.value(node, property, (index, None));
            match territory.keyframes(frames, |index| writes.contains(&index), value) {
                Ok(keyframes) => tracks.push(AnimationTrack {
                    interpolation: territory.space(node, property),
                    layout_sizes: is_size(property) && territory.base.blends_layout_sizes(node),
                    ..track(property, keyframes)
                }),
                Err(reason) => note(reason),
            }
        }
        if territory.parts && node == territory.node {
            tracks.extend(territory.transform_parts(frames, animation, notes));
        }
        if !tracks.is_empty() {
            found.push((node.to_owned(), tracks));
        }
    }
    found
}

/// A track as CSS blends it. Backgrounds fade between two pictures; every other image
/// changes halfway (Chrome; CSS Images 4 §4 is not decided).
pub(super) fn track(property: StyleProperty, keyframes: Vec<AnimationKeyframe>) -> AnimationTrack {
    AnimationTrack {
        property,
        part: None,
        base: None,
        keyframes,
        layout_sizes: false,
        images: match property {
            StyleProperty::FillLayers => Some(ImageBlend::Pictures),
            StyleProperty::MaskLayers => Some(ImageBlend::None),
            _ => None,
        },
        interpolation: None,
        discrete: changes_halfway(property),
    }
}

/// Whether `interpolate-size` is about the property.
pub(super) fn is_size(property: StyleProperty) -> bool {
    use StyleProperty as P;
    matches!(
        property,
        P::Width | P::Height | P::MinWidth | P::MinHeight | P::MaxWidth | P::MaxHeight
    )
}

impl Territory<'_> {
    /// The keyframes of one track in ascending order. Of several blocks with one offset the last
    /// that writes the value counts.
    fn keyframes(
        &self,
        frames: &[Frame<'_>],
        writes: impl Fn(usize) -> bool,
        value: impl Fn(usize) -> Option<StyleValue>,
    ) -> Result<Vec<AnimationKeyframe>, &'static str> {
        let mut keyframes: Vec<AnimationKeyframe> = Vec::new();
        for (index, frame) in frames
            .iter()
            .enumerate()
            .filter(|(index, _)| writes(*index))
        {
            let easing = (frame.easing.clone()).ok_or("the easing of a keyframe cannot be read")?;
            let value =
                value(index).ok_or("a keyframe removes the value and its default is unknown")?;
            for offset in frame.offsets {
                keyframes.retain(|keyframe| keyframe.offset != *offset);
                keyframes.push(AnimationKeyframe {
                    offset: *offset,
                    value: Some(value.clone()),
                    easing: Some(easing.clone()).filter(|easing| *easing != Easing::Linear),
                    composition: frame.composition,
                });
            }
        }
        keyframes.sort_by(|a, b| a.offset.total_cmp(&b.offset));
        if keyframes.first().is_some_and(|first| first.offset > 0.0) {
            let start = AnimationKeyframe {
                offset: 0.0,
                value: None,
                easing: Some(self.easing.clone()).filter(|easing| *easing != Easing::Linear),
                composition: None,
            };
            keyframes.insert(0, start);
        }
        Ok(keyframes)
    }

    /// The space in which some keyframe has the colors of the value.
    fn space(&self, node: &str, property: StyleProperty) -> Option<ColorBlend> {
        (self.probes.values()).find_map(|nodes| nodes.0.get(node)?.spaces.get(&property).copied())
    }

    fn nodes(&self) -> impl Iterator<Item = &str> {
        let nearest = |id| self.base.chain(id).find(|id| self.marked.contains(id));
        (self.base.0.keys())
            .map(String::as_str)
            .filter(move |id| nearest(id) == Some(self.node))
    }

    /// The properties of `node` that differ in some keyframe.
    fn changed(&self, node: &str, frames: usize) -> Vec<StyleProperty> {
        let Some(base) = self.base.0.get(node) else {
            return Vec::new();
        };
        let base = base.values();
        let mut changed = BTreeSet::new();
        for index in 0..frames {
            let Some(probe) = (self.probes.get(&(index, None))).and_then(|nodes| nodes.0.get(node))
            else {
                continue;
            };
            let probe = probe.values();
            let differs = |property: &&StyleProperty| base.get(property) != probe.get(property);
            changed.extend(base.keys().chain(probe.keys()).filter(differs));
        }
        telling(changed)
    }

    fn value(
        &self,
        node: &str,
        property: StyleProperty,
        probe: (usize, Option<TransformPart>),
    ) -> Option<StyleValue> {
        self.probes.get(&probe)?.0.get(node)?.value(property)
    }

    /// The longhands of the keyframes that change the picture and have no place in the model:
    /// the screen of the keyframe keeps them as they are written.
    pub fn unmodeled<'f>(&self, frames: &'f [Frame<'_>]) -> BTreeSet<&'f str> {
        let left_over = |index: usize, css: &str| {
            let node = self.probes.get(&(index, None))?.0.get(self.node)?;
            let mut styles = node.unmodeled.iter();
            Some(styles.any(|style| style.css_property == css))
        };
        let of = |(index, frame): (usize, &'f Frame<'_>)| {
            let written = frame.writes.iter().copied();
            written.filter(move |css| left_over(index, css) == Some(true))
        };
        (frames.iter().enumerate().flat_map(of))
            .filter(|css| !css.contains("animation"))
            .filter(|css| dui_css::property_effects::classify(css).degrades())
            .collect()
    }

    /// Whether a keyframe changes the text of `node`, which no track can hold.
    fn changes_text(&self, node: &str) -> bool {
        let base = self.base.0.get(node);
        let texts = (self.probes.values()).filter_map(|nodes| Some(&nodes.0.get(node)?.text));
        base.is_some_and(|base| texts.into_iter().any(|text| *text != base.text))
    }

    /// The keyframes that say what `property` is, also those that say what it already was.
    fn writers(
        &self,
        node: &str,
        property: StyleProperty,
        frames: &[Frame<'_>],
    ) -> BTreeSet<usize> {
        let writers = |css: &str| -> BTreeSet<usize> {
            let writes =
                |(index, frame): (usize, &Frame<'_>)| frame.writes.contains(css).then_some(index);
            frames.iter().enumerate().filter_map(writes).collect()
        };
        let all: BTreeSet<&str> = frames
            .iter()
            .flat_map(|frame| &frame.writes)
            .copied()
            .collect();
        let direct: BTreeSet<usize> = (all.iter())
            .filter(|css| node == self.node && sets(css, property))
            .flat_map(|css| writers(css))
            .collect();
        if !direct.is_empty() {
            return direct;
        }
        // The value depends on another one, such as the text color or the font size. That one
        // is written in every keyframe that changes this value; the narrowest such set fits.
        let base = (self.base.0.get(node)).and_then(|node| node.value(property));
        let changing: BTreeSet<usize> = (0..frames.len())
            .filter(|index| self.value(node, property, (*index, None)) != base)
            .collect();
        (all.iter())
            .map(|css| writers(css))
            .filter(|writers| writers.is_superset(&changing))
            .min_by_key(BTreeSet::len)
            .unwrap_or(changing)
    }

    /// The four parts of the element's own transform, each with its value at rest.
    fn transform_parts(
        &self,
        frames: &[Frame<'_>],
        animation: &str,
        notes: &mut Vec<MotionNote>,
    ) -> Vec<AnimationTrack> {
        let property = StyleProperty::Transform;
        let rest = self
            .probes
            .keys()
            .map(|(index, _)| *index)
            .max()
            .unwrap_or_default();
        let mut tracks = Vec::new();
        for (part, css) in PARTS {
            let value = |index: usize| self.value(self.node, property, (index, Some(part)));
            let writes = |index: usize| frames[index].writes.contains(css);
            match self.keyframes(frames, writes, value) {
                Ok(keyframes) => tracks.push(AnimationTrack {
                    part: Some(part),
                    base: value(rest),
                    ..track(property, keyframes)
                }),
                Err(reason) => notes.push(MotionNote {
                    animation: animation.to_owned(),
                    target: self.node.to_owned(),
                    property: Some(property),
                    kind: MotionNoteKind::Open(reason),
                }),
            }
        }
        tracks
    }
}

/// Whether the CSS longhand writes the model property, by either name of a logical pair.
pub(super) fn sets(css: &str, property: StyleProperty) -> bool {
    model_properties_for_css_property(css).contains(&property)
        || logical_competitors(css).is_some_and(|names| {
            (names.iter()).any(|name| model_properties_for_css_property(name).contains(&property))
        })
}
