//! What HTML itself moves: the content of a `<marquee>` (HTML §15.5.13) and the bar of a
//! `<progress>` without a value (HTML §4.10.13).
//!
//! HTML gives the distances of a marquee and leaves the time between two steps to the user
//! agent. Chrome runs evenly instead of in steps: `scrollamount` px in `scrolldelay` ms.

use crate::cascade::plain_element;
use dui_core::source_model as sm;
use sm::StyleProperty as P;
use sm::animation::{
    Animation, AnimationDirection, AnimationFill, AnimationIterations, AnimationKeyframe,
    AnimationTiming, AnimationTrack, Easing, EndlessIterations, StepPosition,
};

/// The time Chrome takes to move the block to the end of the bar, and again to bring it back.
const PROGRESS_MS: f64 = 1250.0;

/// Chrome moves the block every 125 ms, so in this many steps along the bar.
const PROGRESS_STEPS: u32 = 10;

/// Adds the moving box of every marquee and the animations to `animations`.
pub(crate) fn add(node: &mut sm::Node, animations: &mut Vec<Animation>) {
    for child in node.children_mut() {
        add(child, animations);
    }
    let sm::Node::Element(element) = node else {
        return;
    };
    if element.module.is_some() {
        return;
    }
    let motion = match element.tag.as_str() {
        "marquee" => marquee(element),
        "progress" if !element.props.get("value").is_some_and(is_given) => progress(element),
        _ => return,
    };
    animations.extend(motion);
}

/// Whether the attribute is on the element, also with a value that is not known here.
fn is_given(value: &sm::Expr) -> bool {
    match value {
        sm::Expr::Literal { value } => !value.is_null(),
        sm::Expr::Undefined => false,
        _ => true,
    }
}

/// The text of an attribute; JSX may write its name in another case.
fn attribute(element: &sm::Element, name: &str) -> Option<String> {
    let mut props = element.props.iter();
    let (_, value) = props.find(|(prop, _)| prop.eq_ignore_ascii_case(name))?;
    match value {
        sm::Expr::Literal {
            value: serde_json::Value::String(text),
        } => Some(text.clone()),
        sm::Expr::Literal {
            value: serde_json::Value::Number(number),
        } => Some(number.to_string()),
        sm::Expr::Literal {
            value: serde_json::Value::Bool(true),
        } => Some(String::new()),
        _ => None,
    }
}

/// A valid integer at the start of an attribute (HTML §2.3.4.1).
fn integer(element: &sm::Element, name: &str) -> Option<i32> {
    let text = attribute(element, name)?;
    let text = text.trim_start_matches(|c: char| c.is_ascii_whitespace());
    let digits = text.trim_start_matches(['+', '-']);
    let sign = text.len() - digits.len();
    let end = digits.bytes().take_while(u8::is_ascii_digit).count();
    (sign <= 1).then(|| text[..sign + end].parse().ok())?
}

/// How far the box goes: percentages of the marquee and of the box itself.
type Place = (f64, f64);

/// Before the start of the marquee, at its start, at its end, and past its end.
const BEFORE: Place = (0.0, -100.0);
const START: Place = (0.0, 0.0);
const END: Place = (100.0, -100.0);
const PAST: Place = (100.0, 0.0);

/// Puts the content in the box that moves and gives its animation.
fn marquee(element: &mut sm::Element) -> Option<Animation> {
    let word = |name| attribute(element, name).map(|text| text.trim().to_ascii_lowercase());
    let direction = word("direction");
    let (vertical, forwards) = match direction.as_deref() {
        Some("right") => (false, true),
        Some("up") => (true, false),
        Some("down") => (true, true),
        _ => (false, false),
    };
    let loops = integer(element, "loop").filter(|count| *count > 0);
    let (behavior, loops) = match word("behavior").as_deref() {
        Some("slide") => ("slide", Some(loops.unwrap_or(1))),
        Some("alternate") => ("alternate", loops),
        _ => ("scroll", loops),
    };
    let ends = match (behavior, forwards) {
        ("slide", false) => [PAST, START],
        ("slide", true) => [BEFORE, END],
        ("alternate", false) => [END, START],
        ("alternate", true) => [START, END],
        (_, false) => [PAST, BEFORE],
        (_, true) => [BEFORE, PAST],
    };
    let amount = integer(element, "scrollamount").filter(|px| *px >= 0);
    let delay = integer(element, "scrolldelay").filter(|ms| *ms >= 0);
    // Chrome takes its own delay in place of one that is too short.
    let least = if attribute(element, "truespeed").is_some() {
        1
    } else {
        60
    };
    let delay = delay.filter(|ms| *ms >= least).unwrap_or(85);
    let speed = f64::from(amount.unwrap_or(6)) / f64::from(delay) * 1000.0;

    let location = element.location.clone();
    let children = std::mem::take(&mut element.children);
    let mut mover = plain_element(
        format!("{}/marquee", element.id),
        "div",
        location.clone(),
        children,
    );
    mover.style.push(inline_block(&location));
    let target = mover.id.clone();
    element.children.push(sm::Node::Element(mover));
    if speed == 0.0 {
        return None;
    }
    let timing = AnimationTiming {
        speed: Some(speed),
        iterations: Some(match loops {
            Some(count) => AnimationIterations::Count(count.into()),
            None => AnimationIterations::Endless(EndlessIterations::Infinite),
        }),
        direction: (behavior == "alternate").then_some(AnimationDirection::Alternate),
        fill: Some(AnimationFill::Both),
        ..AnimationTiming::default()
    };
    let values = ends.map(|place| transform(place, vertical));
    let [from, to] = values;
    let keyframes = vec![keyframe(0.0, from), keyframe(1.0, to)];
    Some(animation(target, location, timing, P::Transform, keyframes))
}

fn inline_block(location: &sm::Location) -> sm::StyleDeclaration {
    sm::StyleDeclaration {
        property: P::Display,
        value: sm::StyleValue::Keyword {
            value: "inline-block".to_owned(),
        },
        important: None,
        when: None,
        provenance: None,
        cascade: None,
        font_size_evidence: None,
        from: sm::StyleSource {
            syntax: sm::StyleSyntax::UserAgent,
            text: "display: inline-block".to_owned(),
            location: location.clone(),
        },
    }
}

fn transform((container, own): Place, vertical: bool) -> sm::StyleValue {
    let axes = |along: f64| if vertical { (0.0, along) } else { (along, 0.0) };
    let percent = |value| sm::Length {
        value,
        unit: sm::LengthUnit::Percent,
    };
    let (x, y) = axes(container);
    let (own_x, own_y) = axes(own);
    sm::StyleValue::Transforms {
        operations: vec![
            sm::TransformOperation::TranslateInContainer(sm::TranslateInContainerOperation {
                translate_in_container: sm::ContainerPercentages { x, y },
            }),
            sm::TransformOperation::Translate(sm::TranslateOperation {
                translate: sm::TranslateAxes {
                    x: percent(own_x),
                    y: percent(own_y),
                    z: None,
                },
            }),
        ],
    }
}

fn progress(element: &sm::Element) -> Option<Animation> {
    let timing = AnimationTiming {
        duration_ms: Some(PROGRESS_MS * 2.0),
        iterations: Some(AnimationIterations::Endless(EndlessIterations::Infinite)),
        ..AnimationTiming::default()
    };
    // There and back in one round: an alternate one would step early on its way back.
    let steps = Easing::Steps {
        count: PROGRESS_STEPS,
        position: StepPosition::JumpEnd,
    };
    let keyframe = |(offset, value)| AnimationKeyframe {
        easing: Some(steps.clone()),
        ..keyframe(offset, sm::StyleValue::Number { value })
    };
    let keyframes = [(0.0, 0.0), (0.5, 1.0), (1.0, 0.0)].map(keyframe);
    let (id, location) = (element.id.clone(), element.location.clone());
    let property = P::ActivityOffset;
    Some(animation(id, location, timing, property, keyframes.into()))
}

fn keyframe(offset: f64, value: sm::StyleValue) -> AnimationKeyframe {
    AnimationKeyframe {
        offset,
        value: Some(value),
        easing: None,
        composition: None,
    }
}

fn animation(
    target: String,
    location: sm::Location,
    timing: AnimationTiming,
    property: P,
    keyframes: Vec<AnimationKeyframe>,
) -> Animation {
    Animation {
        id: format!("{target}/motion"),
        target,
        trigger: None,
        start_ms: None,
        timeline: None,
        timing,
        composition: None,
        order: 0,
        tracks: vec![AnimationTrack {
            property,
            part: None,
            base: None,
            keyframes,
            layout_sizes: false,
            images: None,
            interpolation: None,
            discrete: false,
        }],
        keyframes: None,
        geometry: None,
        reduced_motion: None,
        location,
    }
}

#[cfg(test)]
mod tests;
