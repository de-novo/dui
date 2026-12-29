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
    selectors: &[],
    name: "one",
    kinds: &[],
    groups: &[],
    controls: CONTROLS,
};
static OTHER: Area = Area {
    selectors: &[],
    name: "two",
    kinds: &[],
    groups: &[],
    controls: CONTROLS,
};

#[test]
fn controls_and_value_kinds_are_registered_once() {
    let table = Register::new(&[&foundation::AREA, &FIRST]).expect("independent registrations");
    let button = table.control("sample", "Button").expect("registered");
    assert_eq!((button.read)(&[]).expect("read").kind, "button");
    assert!(table.control("other", "Button").is_none());
    assert!(table.kind("dp").is_some());
    assert!(matches!(
        Register::new(&[&FIRST, &OTHER]),
        Err(RegisterError::DuplicateControl("sample", "Button"))
    ));
    assert!(matches!(
        Register::new(&[&FIRST, &FIRST]),
        Err(RegisterError::DuplicateArea("one"))
    ));
}

#[test]
fn readers_cannot_shadow_a_selector_or_cover_an_unknown_kind() {
    use foundation::register::{Converted, GroupKind, ValueKind};
    static COLLISION: Area = Area {
        name: "other",
        controls: &[],
        groups: &[],
        selectors: &[],
        kinds: &[ValueKind {
            name: "owner",
            convert: |_, _| Converted::Nothing,
        }],
    };
    static GROUP: Area = Area {
        name: "group",
        controls: &[],
        kinds: &[],
        selectors: &[],
        groups: &[GroupKind {
            name: "owner",
            combine: |_, _| None,
            unresolved: "missing",
        }],
    };
    for pair in [
        [&foundation::AREA, &COLLISION],
        [&GROUP, &foundation::AREA],
        [&COLLISION, &GROUP],
    ] {
        assert!(matches!(
            Register::new(&pair),
            Err(RegisterError::Duplicate("owner"))
        ));
    }
    let empty = Register::new(&[]).expect("empty register");
    for name in ["owner", "reactNativeShadow", "unlisted"] {
        assert_eq!(
            empty.check([name].into_iter()),
            Err(RegisterError::Unknown(name.into()))
        );
    }
}
