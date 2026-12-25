//! Compiling these sources with no area modules makes any dependency from
//! foundation on an area a compile error, including via a re-export.
#[path = "../src/foundation/mod.rs"]
pub mod foundation;

use foundation::register::{Area, ControlKind, Register, RegisterError};

static CONTROLS: &[ControlKind] = &[ControlKind {
    platform: "sample",
    class: "Button",
    read: |_| {
        Ok(dui_core::source_model::Control {
            kind: "button".into(),
            ..Default::default()
        })
    },
}];
static FIRST: Area = Area {
    name: "one",
    kinds: &[],
    groups: &[],
    controls: CONTROLS,
};
static OTHER: Area = Area {
    name: "two",
    kinds: &[],
    groups: &[],
    controls: CONTROLS,
};

#[test]
fn controls_and_value_kinds_are_registered_once() {
    let table =
        Register::new(&[&foundation::AREA, &FIRST], &[]).expect("independent registrations");
    let button = table.control("sample", "Button").expect("registered");
    assert_eq!((button.read)(&[]).expect("read").kind, "button");
    assert!(table.control("other", "Button").is_none());
    assert!(table.kind("dp").is_some());
    assert!(matches!(
        Register::new(&[&FIRST, &OTHER], &[]),
        Err(RegisterError::DuplicateControl("sample", "Button"))
    ));
    assert!(matches!(
        Register::new(&[&FIRST, &FIRST], &[]),
        Err(RegisterError::DuplicateArea("one"))
    ));
}

#[test]
fn the_pending_list_and_register_cover_the_real_rules() {
    let converter = dui_native_map::converter().expect("valid native rules");
    for pending in dui_native_map::not_ported::NOT_PORTED {
        assert!(
            converter.rules.kinds().any(|name| name == pending.kind),
            "stale pending kind {}",
            pending.kind
        );
    }
}
