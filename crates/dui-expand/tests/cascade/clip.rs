//! `clip-path` and the legacy `clip`.

use crate::support::cases::expand_stylesheet;
use dui_core::source_model as sm;

fn clip_shape_of(element: &sm::Element) -> Option<&sm::StyleValue> {
    element
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::ClipShape)
        .map(|declaration| &declaration.value)
}

#[test]
fn clip_path_inset_winner_becomes_one_clip() {
    let elements = expand_stylesheet(".hidden{clip-path:inset(50%)}", &["hidden"]);
    let Some(sm::StyleValue::ClipShape { clips }) = clip_shape_of(&elements[0]) else {
        panic!(
            "clip-path must compose into one clip shape: {:#?}",
            elements[0]
        )
    };
    assert_eq!(clips.len(), 1);
    let sm::ClipShape::Inset(inset) = &clips[0].shape else {
        panic!("expected an inset shape: {:#?}", elements[0])
    };
    assert_eq!(
        inset.inset.top,
        sm::Length {
            value: 50.0,
            unit: sm::LengthUnit::Percent
        }
        .into()
    );
}

#[test]
fn clip_path_none_creates_no_clip() {
    let elements = expand_stylesheet(".plain{clip-path:none}", &["plain"]);
    assert!(
        clip_shape_of(&elements[0]).is_none(),
        "clip-path:none is the initial value and must emit no clip: {:#?}",
        elements[0]
    );
}

#[test]
fn legacy_clip_applies_on_absolute_position() {
    let elements = expand_stylesheet(
        ".clipped{position:absolute;clip:rect(0,0,0,0)}",
        &["clipped"],
    );
    let Some(sm::StyleValue::ClipShape { clips }) = clip_shape_of(&elements[0]) else {
        panic!(
            "absolute position applies the legacy clip: {:#?}",
            elements[0]
        )
    };
    assert_eq!(clips.len(), 1);
    assert!(
        matches!(clips[0].shape, sm::ClipShape::Rect(_)),
        "{:#?}",
        elements[0]
    );
}

#[test]
fn legacy_clip_does_not_apply_without_absolute_position() {
    // CSS 2 §11.1.2: the legacy clip property applies only to absolutely positioned
    // elements. With no position winner the element is static and the clip is inert.
    let elements = expand_stylesheet(".clipped{clip:rect(0,0,0,0)}", &["clipped"]);
    assert!(
        clip_shape_of(&elements[0]).is_none(),
        "legacy clip must not apply on a static element: {:#?}",
        elements[0]
    );
}

#[test]
fn clip_path_and_legacy_clip_intersect_as_two_clips() {
    let elements = expand_stylesheet(
        ".clipped{position:fixed;clip-path:inset(10%);clip:rect(1px,2px,3px,4px)}",
        &["clipped"],
    );
    let Some(sm::StyleValue::ClipShape { clips }) = clip_shape_of(&elements[0]) else {
        panic!("both winners must compose: {:#?}", elements[0])
    };
    assert_eq!(
        clips.len(),
        2,
        "clip-path and legacy clip intersect as two entries: {:#?}",
        elements[0]
    );
}

#[test]
fn unresolved_clip_path_url_stays_unresolved() {
    let elements = expand_stylesheet(".masked{clip-path:url(#mask)}", &["masked"]);
    let Some(sm::StyleValue::Unresolved { reason, .. }) = clip_shape_of(&elements[0]) else {
        panic!(
            "an unresolved clip-path winner must stay unresolved: {:#?}",
            elements[0]
        )
    };
    assert!(reason.contains("url()"), "unexpected reason: {reason}");
}

#[test]
fn animated_position_keeps_the_legacy_clip_unresolved() {
    // CSS 2 §11.1.2 gates the legacy clip on absolute positioning. A possibly applying
    // animation of position (or clip) is outside the cascade proof, so the composition
    // cannot prove applicability and must stay unresolved rather than guess either way.
    let elements = expand_stylesheet(
        ".moving{position:absolute;clip:rect(0,0,0,0);animation:pos 1s}         @keyframes pos{0%{position:fixed}}",
        &["moving"],
    );
    let Some(sm::StyleValue::Unresolved { reason, .. }) = clip_shape_of(&elements[0]) else {
        panic!(
            "animated position must keep the clip unresolved: {:#?}",
            elements[0]
        )
    };
    assert!(
        reason.contains("animation") || reason.contains("absolutely positioned"),
        "unexpected reason: {reason}"
    );
}
