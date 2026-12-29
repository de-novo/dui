//! What a picture of UIKit does not show as the look has it, for the comparison of pictures.
use crate::uikit::phone::{SHAPED_BY_PHONE, knob_of};
use dui_native_map::foundation::fact::FactValue as F;

const WITH_KNOBS: [&str; 3] = [
    "list.inset-grouped.form",
    "list.inset-grouped.form-fields",
    "list.inset-grouped.form-fields-plain",
];
/// The dots of a page on a material, which the same runtime leaves out as well.
const ON_MATERIAL: &str = "page.prominent";

/// Not a slider without a thumb, nor a control with images of the application in place of its knob.
fn has_own_knob(one: &F) -> bool {
    let own = ["thumb", "start-track", "end-track", "segment-background"];
    one.string("kind").and_then(knob_of).is_some()
        && !one.at("numbers").has("no-thumb")
        && !own.iter().any(|slot| one.at("slots").has(slot))
}
/// Why a picture of the iPhone does not show all of a case.
pub(crate) fn of_phone(id: &str, one: &F) -> Option<&'static str> {
    if has_own_knob(one) || WITH_KNOBS.contains(&id) {
        return Some("the bare runtime of an iPhone leaves out the knobs of glass");
    }
    if one.string("kind") == Some("refresh-indicator") {
        return Some(
            "the bare runtime of an iPhone draws every bar of the ring in full, and in black or white",
        );
    }
    (id == ON_MATERIAL)
        .then_some("the bare runtime of an iPhone leaves out the material under the dots")
}

fn shaped_in(one: &F) -> Option<&str> {
    let own = one
        .string("kind")
        .filter(|kind| SHAPED_BY_PHONE.contains(kind));
    // A slot holds one piece or several. A text has no kind.
    let pieces = one.at("slots").pairs().iter().flat_map(|(_, slot)| {
        if slot.is_object() {
            std::slice::from_ref(slot)
        } else {
            slot.items()
        }
    });
    own.or_else(|| pieces.into_iter().find_map(shaped_in))
}
/// Why a picture of Mac Catalyst does not show all of a case as an iPhone does.
pub(crate) fn of_mac(one: &F) -> Option<String> {
    shaped_in(one)
        .map(|other| format!("an iPhone gives a {other} another shape than Mac Catalyst does"))
}

#[test]
fn a_catalyst_picture_is_limited_where_a_control_inside_it_has_another_shape() {
    use crate::native::{arr, obj};
    let row = |kind: &str| {
        obj! { kind: "list", slots: obj! { content: [obj! { kind: "list-row", slots: obj! { content: arr![obj! { kind: kind }, "Go"] } }] } }
    };
    let known = |one: &F| of_mac(one).is_some_and(|reason| reason.contains("color-button"));
    assert!(known(&row("color-button")));
    assert!(known(&obj! { kind: "color-button" }));
    assert_eq!(of_mac(&row("slider")), None);
}
#[test]
fn a_picture_of_the_iphone_lacks_only_its_own_knobs() {
    use crate::native::obj;
    let limited = |one: F| of_phone("a", &one).is_some();
    assert!(limited(obj! { kind: "slider" }));
    assert!(limited(obj! { kind: "refresh-indicator" }));
    assert!(!limited(
        obj! { kind: "slider", numbers: obj! { "no-thumb": 1 } }
    ));
    assert!(!limited(obj! { kind: "switch", slots: obj! { thumb: "" } }));
    assert!(!limited(obj! { kind: "button" }));
    assert!(of_phone("page.prominent", &obj! {}).is_some());
    assert!(of_phone(WITH_KNOBS[0], &obj! {}).is_some());
}
