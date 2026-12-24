use super::*;

fn location() -> sm::Location {
    serde_json::from_str(r#"{"file":"a.html","line":1,"column":1,"start":0,"end":1}"#)
        .expect("location")
}

/// The element after its motion was added, and the motion.
fn moved(tag: &str, attributes: &[(&str, &str)]) -> (sm::Element, Vec<Animation>) {
    let text = sm::Node::Text(sm::Text {
        id: "text".into(),
        parts: vec![sm::Expr::Literal {
            value: "Moving".into(),
        }],
        location: location(),
    });
    let mut element = plain_element("e".into(), tag, location(), vec![text]);
    for (name, value) in attributes {
        let value = sm::Expr::Literal {
            value: (*value).into(),
        };
        element.props.insert((*name).to_owned(), value);
    }
    let mut node = sm::Node::Element(element);
    let mut animations = Vec::new();
    add(&mut node, &mut animations);
    let sm::Node::Element(element) = node else {
        panic!("an element");
    };
    (element, animations)
}

/// Percentages of the marquee and of the text, at both ends, along the way.
fn ends(attributes: &[(&str, &str)]) -> Vec<Place> {
    let (_, animations) = moved("marquee", attributes);
    let keyframes = &animations[0].tracks[0].keyframes;
    let place = |keyframe: &AnimationKeyframe| match &keyframe.value {
        Some(sm::StyleValue::Transforms { operations }) => match operations.as_slice() {
            [
                sm::TransformOperation::TranslateInContainer(outer),
                sm::TransformOperation::Translate(own),
            ] => {
                let outer = &outer.translate_in_container;
                let own = &own.translate;
                (outer.x + outer.y, own.x.value + own.y.value)
            }
            other => panic!("two moves: {other:?}"),
        },
        other => panic!("a transform: {other:?}"),
    };
    keyframes.iter().map(place).collect()
}

fn timing(attributes: &[(&str, &str)]) -> AnimationTiming {
    moved("marquee", attributes).1[0].timing.clone()
}

#[test]
fn the_content_of_a_marquee_moves_in_a_box_of_its_own() {
    let (element, animations) = moved("marquee", &[]);
    let [sm::Node::Element(mover)] = element.children.as_slice() else {
        panic!("one box");
    };
    assert_eq!(mover.children.len(), 1);
    assert_eq!(animations[0].target, mover.id);
}

#[test]
fn each_behavior_has_its_way() {
    assert_eq!(ends(&[]), [PAST, BEFORE]);
    assert_eq!(ends(&[("direction", "right")]), [BEFORE, PAST]);
    assert_eq!(ends(&[("direction", "up")]), [PAST, BEFORE]);
    assert_eq!(ends(&[("behavior", "slide")]), [PAST, START]);
    let right = |behavior| [("behavior", behavior), ("direction", "right")];
    assert_eq!(ends(&right("slide")), [BEFORE, END]);
    assert_eq!(ends(&[("behavior", "alternate")]), [END, START]);
    assert_eq!(ends(&right("alternate")), [START, END]);
}

#[test]
fn the_speed_and_the_rounds_follow_the_attributes() {
    let speed = |attributes: &[(&str, &str)]| timing(attributes).speed;
    let usual = Some(6.0 / 85.0 * 1000.0);
    assert_eq!(speed(&[]), usual);
    assert_eq!(speed(&[("scrollamount", "-5")]), usual);
    assert_eq!(speed(&[("scrolldelay", "10")]), usual);
    assert_eq!(
        speed(&[("scrolldelay", "10"), ("truespeed", "")]),
        Some(600.0)
    );
    assert_eq!(
        speed(&[("scrollamount", "20"), ("scrolldelay", "100")]),
        Some(200.0)
    );
    assert!(moved("marquee", &[("scrollamount", "0")]).1.is_empty());

    let rounds = |attributes: &[(&str, &str)]| timing(attributes).iterations;
    let endless = Some(AnimationIterations::Endless(EndlessIterations::Infinite));
    assert_eq!(rounds(&[]), endless);
    assert_eq!(rounds(&[("loop", "0")]), endless);
    let count = |count| Some(AnimationIterations::Count(count));
    assert_eq!(rounds(&[("loop", "2")]), count(2.0));
    assert_eq!(rounds(&[("behavior", "slide")]), count(1.0));
}

#[test]
fn only_a_progress_bar_without_a_value_moves() {
    let (_, animations) = moved("progress", &[]);
    assert_eq!(animations[0].timing.duration_ms, Some(2500.0));
    let track = &animations[0].tracks[0];
    assert_eq!(track.property, P::ActivityOffset);
    let steps = Easing::Steps {
        count: 10,
        position: StepPosition::JumpEnd,
    };
    assert!(
        track
            .keyframes
            .iter()
            .all(|frame| frame.easing.as_ref() == Some(&steps))
    );
    assert!(moved("progress", &[("value", "0.4")]).1.is_empty());
}
