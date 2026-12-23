//! From a model and a moment to the model of that moment.

use crate::motion::defaults;
use crate::motion::effect;
use crate::motion::geometry;
use crate::motion::interpolate::Blend;
use crate::motion::moment::Moment;
use crate::motion::placement::Placement;
use crate::motion::running::{Running, running, token_values, without_token};
use crate::source_model::animation::{Animation, AnimationTrack, TransformPart};
use crate::source_model::{
    Node, SourceModel, StyleDeclaration, StyleProperty, StyleSource, StyleSyntax, StyleValue,
    TransformOperation, accepts_style_value,
};
use std::collections::BTreeMap;

/// The model of one moment. It holds no animations any more, so sampling it again changes
/// nothing.
#[derive(Clone, Debug)]
pub struct Sample {
    pub model: SourceModel,
    pub notes: Vec<MotionNote>,
}

/// An animation that is not in the picture, by name.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct MotionNote {
    pub animation: String,
    pub target: String,
    pub property: Option<StyleProperty>,
    pub kind: MotionNoteKind,
}

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum MotionNoteKind {
    /// Its trigger has not happened.
    Waiting,
    /// The picture is not that of the moment: the reason names what is missing.
    Open(&'static str),
    /// It changes a property of the source, by this name, that the model does not have.
    Unmodeled(String),
}

/// The screen of `model` at `moment`. The result goes through layout and painters like any
/// other model.
pub fn sample(model: &SourceModel, moment: &Moment) -> Sample {
    let mut notes = Vec::new();
    let tokens = token_values(model);
    let running = running(model, moment, &tokens, &mut notes);
    let mut targets: BTreeMap<&str, Vec<&Running>> = BTreeMap::new();
    for running in &running {
        let target = running.animation.target.as_str();
        targets.entry(target).or_default().push(running);
    }
    let mut frame = Frame {
        moment,
        tokens,
        targets,
        writes: BTreeMap::new(),
        notes,
    };
    for component in &model.components {
        frame.visit(&component.root, &mut Vec::new(), Placement::default());
    }
    frame.note_missing_targets();
    let (writes, mut notes) = (frame.writes, frame.notes);
    let mut model = model.clone();
    for component in &mut model.components {
        apply(&mut component.root, &writes);
    }
    model.motion.clear();
    model.animations.clear();
    notes.sort();
    notes.dedup();
    Sample { model, notes }
}

struct Write {
    property: StyleProperty,
    /// Absent when the property goes back to having no declaration.
    value: Option<StyleValue>,
    from: StyleSource,
}

struct Frame<'a> {
    moment: &'a Moment,
    tokens: BTreeMap<String, StyleValue>,
    targets: BTreeMap<&'a str, Vec<&'a Running>>,
    writes: BTreeMap<String, Vec<Write>>,
    notes: Vec<MotionNote>,
}

/// One value on its way through the animations of a node.
struct Current<'a> {
    value: StyleValue,
    last: &'a Animation,
}

type Values<'a> = BTreeMap<(StyleProperty, Option<TransformPart>), Current<'a>>;

impl<'a> Frame<'a> {
    /// `styles` are the declarations of the ancestors, outermost first, and `place` where
    /// they are drawn.
    fn visit<'n>(
        &mut self,
        node: &'n Node,
        styles: &mut Vec<&'n [StyleDeclaration]>,
        place: Placement,
    ) {
        styles.push(own_style(node));
        let mut place = place;
        if let Some(running) = self.targets.remove(node.id()) {
            place = self.animate(node.id(), &running, styles, place);
        }
        for child in drawn_children(node) {
            self.visit(child, styles, place);
        }
        styles.pop();
    }

    fn animate(
        &mut self,
        node: &str,
        running: &[&'a Running],
        styles: &[&[StyleDeclaration]],
        parent: Placement,
    ) -> Placement {
        let mut values = Values::new();
        for running in running.iter().copied() {
            for track in &running.animation.tracks {
                self.advance(running, track, styles, &mut values);
            }
        }
        let under = self.transform_under_parts(running, styles);
        let mut writes = self.joined(node, values, under, styles);
        let place = self.reshape(node, running, styles, parent, &mut writes);
        self.writes.insert(node.to_owned(), writes);
        place
    }

    /// Takes one value through one track.
    fn advance(
        &mut self,
        running: &'a Running,
        track: &'a AnimationTrack,
        styles: &[&[StyleDeclaration]],
        values: &mut Values<'a>,
    ) {
        let animation = &running.animation;
        let key = (track.property, track.part);
        let under = match values.remove(&key) {
            Some(current) => Some(current.value),
            None if track.part.is_some() => {
                Some(track.base.clone().unwrap_or(StyleValue::Transforms {
                    operations: Vec::new(),
                }))
            }
            None => defaults::value(track.property, styles)
                .map(|value| without_token(value, &self.tokens)),
        };
        let composition = animation.composition.unwrap_or_default();
        let value = match effect::value(track, composition, &running.progress, under.as_ref()) {
            Blend::Value(value) => Some(value),
            Blend::Discrete => under,
            Blend::Unsupported(reason) => {
                self.note(animation, track.property, reason);
                under
            }
        };
        let last = animation;
        values.extend(value.map(|value| (key, Current { value, last })));
    }

    /// The node's own transform, on which the animated parts act. Where a track names the
    /// value of its part without animation, the tracks already hold the whole transform.
    fn transform_under_parts(
        &self,
        running: &[&Running],
        styles: &[&[StyleDeclaration]],
    ) -> Vec<TransformOperation> {
        let mut tracks = running.iter().flat_map(|running| &running.animation.tracks);
        if tracks.any(|track| track.base.is_some()) {
            return Vec::new();
        }
        let own = styles.last().copied().unwrap_or_default();
        (own.iter().rev())
            .find(|declaration| declaration.property == StyleProperty::Transform)
            .map(|declaration| without_token(declaration.value.clone(), &self.tokens))
            .map_or_else(Vec::new, operations)
    }

    /// Joins the parts of a transform and checks each value against its property.
    fn joined(
        &mut self,
        node: &str,
        values: Values<'a>,
        under: Vec<TransformOperation>,
        styles: &[&[StyleDeclaration]],
    ) -> Vec<Write> {
        let transform = StyleProperty::Transform;
        let (parts, whole): (Values, Values) =
            (values.into_iter()).partition(|((_, part), _)| part.is_some());
        let mut values = whole;
        if let Some(last) = parts.values().next_back().map(|current| current.last) {
            if values.remove(&(transform, None)).is_some() {
                self.note(
                    last,
                    transform,
                    "a whole transform and its parts move together",
                );
            }
            // The functions apply first and the translation last.
            let parts = (parts.into_values().rev()).flat_map(|part| operations(part.value));
            let operations = under.into_iter().chain(parts).collect();
            let value = StyleValue::Transforms { operations };
            values.insert((transform, None), Current { value, last });
        }
        let own = styles.last().copied().unwrap_or_default();
        let mut writes = Vec::new();
        for ((property, _), current) in values {
            let value = accepted(current.value);
            if (value.as_ref()).is_none_or(|value| accepts_style_value(property, value)) {
                let from = source(own, property, current.last, node);
                writes.push(Write {
                    property,
                    value,
                    from,
                });
            } else {
                self.note(
                    current.last,
                    property,
                    "its property does not take the value",
                );
            }
        }
        writes
    }

    /// Applies the changes of the laid-out box and returns where the node is drawn.
    fn reshape(
        &mut self,
        node: &str,
        running: &[&'a Running],
        styles: &[&[StyleDeclaration]],
        parent: Placement,
        writes: &mut Vec<Write>,
    ) -> Placement {
        // The transforms of the ancestors do not reach a node that is painted over the screen.
        let raised = writes.iter().any(|write| {
            write.property == StyleProperty::TopLayer
                && matches!(&write.value, Some(StyleValue::Keyword { value }) if value != "none")
        });
        let parent = if raised { Placement::default() } else { parent };
        let mut place = parent;
        for running in running {
            let animation = &running.animation;
            let Some(transition) = &animation.geometry else {
                continue;
            };
            let Some(change) = self.moment.boxes.get(node) else {
                self.notes.push(MotionNote {
                    animation: animation.id.clone(),
                    target: animation.target.clone(),
                    property: None,
                    kind: MotionNoteKind::Open("the boxes of its two states are not given"),
                });
                continue;
            };
            let progress = running.progress.value;
            place = geometry::placement(transition, change, progress);
            let value = |property| defaults::value(property, styles);
            let sized =
                geometry::size(transition, change, &running.progress, value).and_then(|sized| {
                    let property = StyleProperty::Transform;
                    let own = place.within(parent);
                    if own == Placement::default() {
                        return Ok((sized, None));
                    }
                    let origin = geometry::origin(transition, change, progress, value)?;
                    let under = (writes.iter().find(|write| write.property == property))
                        .and_then(|write| write.value.clone())
                        .or_else(|| value(property));
                    Ok((
                        sized,
                        under.map(|under| (property, own.over(under, origin))),
                    ))
                });
            let changed = match sized {
                Ok((sized, moved)) => sized.into_iter().chain(moved),
                Err(reason) => {
                    self.notes.push(MotionNote {
                        animation: animation.id.clone(),
                        target: animation.target.clone(),
                        property: None,
                        kind: MotionNoteKind::Open(reason),
                    });
                    continue;
                }
            };
            for (property, value) in changed {
                writes.retain(|write| write.property != property);
                let own = styles.last().copied().unwrap_or_default();
                let from = source(own, property, animation, node);
                writes.push(Write {
                    property,
                    value: Some(value),
                    from,
                });
            }
        }
        place
    }

    fn note(&mut self, animation: &Animation, property: StyleProperty, reason: &'static str) {
        self.notes.push(MotionNote {
            animation: animation.id.clone(),
            target: animation.target.clone(),
            property: Some(property),
            kind: MotionNoteKind::Open(reason),
        });
    }

    fn note_missing_targets(&mut self) {
        let missing = std::mem::take(&mut self.targets);
        for running in missing.into_values().flatten() {
            self.notes.push(MotionNote {
                animation: running.animation.id.clone(),
                target: running.animation.target.clone(),
                property: None,
                kind: MotionNoteKind::Open("its target is not on the screen"),
            });
        }
    }
}

fn operations(value: StyleValue) -> Vec<TransformOperation> {
    let StyleValue::Transforms { operations } = value else {
        return Vec::new();
    };
    operations
}

/// The value as the model holds it: a transform without operations is a move by nothing, and
/// no font features are no declaration.
fn accepted(value: StyleValue) -> Option<StyleValue> {
    match value {
        StyleValue::Transforms { operations } if operations.is_empty() => {
            Some(StyleValue::Transforms {
                operations: vec![defaults::no_transform()],
            })
        }
        StyleValue::FontFeatures { settings } if settings.is_empty() => None,
        value => Some(value),
    }
}

/// Where the value comes from: the declaration it replaces, or the animation.
fn source(
    own: &[StyleDeclaration],
    property: StyleProperty,
    animation: &Animation,
    node: &str,
) -> StyleSource {
    (own.iter().rev())
        .find(|declaration| declaration.property == property)
        .map_or_else(
            || StyleSource {
                syntax: StyleSyntax::Stylesheet,
                text: format!("{} on {node}", animation.id),
                location: animation.location.clone(),
            },
            |declaration| declaration.from.clone(),
        )
}

fn own_style(node: &Node) -> &[StyleDeclaration] {
    if let Node::Element(element) = node {
        return &element.style;
    }
    if let Node::Layer(layer) = node {
        return &layer.style;
    }
    &[]
}

/// The children and the boxes a renderer draws beside them.
fn drawn_children(node: &Node) -> Vec<&Node> {
    let mut children = node.children();
    if let Node::Element(element) = node {
        if let Some(boxes) = &element.generated_boxes {
            children.extend(boxes.before.iter().chain(&boxes.after));
        }
        if let Some(shadow) = &element.shadow_root {
            children.extend(shadow.children.iter().flatten());
        }
    }
    children
}

fn apply(node: &mut Node, writes: &BTreeMap<String, Vec<Write>>) {
    let own = writes.get(node.id()).map(Vec::as_slice).unwrap_or_default();
    if let Node::Layer(layer) = node {
        write(&mut layer.style, own);
    }
    if let Node::Element(element) = node {
        write(&mut element.style, own);
        if let Some(boxes) = &mut element.generated_boxes {
            for node in boxes.before.iter_mut().chain(&mut boxes.after) {
                apply(node, writes);
            }
        }
        if let Some(shadow) = &mut element.shadow_root {
            for node in shadow.children.iter_mut().flatten() {
                apply(node, writes);
            }
        }
    }
    for child in node.children_mut() {
        apply(child, writes);
    }
}

/// An animated value stands above every declaration of its property.
fn write(style: &mut Vec<StyleDeclaration>, writes: &[Write]) {
    for write in writes {
        style.retain(|declaration| !defaults::is_part_of(declaration.property, write.property));
        style.extend(write.value.clone().map(|value| StyleDeclaration {
            property: write.property,
            value,
            important: None,
            when: None,
            provenance: None,
            cascade: None,
            font_size_evidence: None,
            from: write.from.clone(),
        }));
    }
}

#[cfg(test)]
mod tests;
