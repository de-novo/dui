//! Font descriptors: faces, traits, settings and what stays unknown.
use super::*;

/// Resolve a value and ask why it is not known.
fn refused(steps: &mut Steps, given: V) -> usize {
    steps.add(resolve("bad", given));
    steps.add(problem_of("bad.0.value"))
}

#[test]
fn a_zero_descriptor_size_preserves_its_face_and_attributes_keep_sdk_order() {
    let face = descriptor(json!({
        "traits":arg(json!({"weight":arg(json!("bold"))})),
        "size":dp(15),"family":arg(json!("Serif")),
    }));
    let mut steps = Steps::default();
    let font = steps.add(resolve(
        "font",
        api(
            "UIKit.UIFont.init(descriptor:size:)",
            json!({"descriptor":arg(face),"pointSize":dp(0)}),
        ),
    ));
    let kind = steps.add(type_of("font.0.value"));
    let bad = refused(&mut steps, descriptor(json!({"unsupported":arg(json!(1))})));
    let rows = steps.run();
    assert_eq!(value(&rows[kind]), "font");
    assert_eq!(
        resolved(&rows[font]),
        &json!({"size":dp(15),"familyName":arg(json!("Serif")),"weight":arg(json!("bold"))})
    );
    assert!(said(value(&rows[bad])).contains("attribute unsupported"));
}

#[test]
fn missing_runtime_facts_and_missing_open_type_settings_keep_separate_reasons() {
    let setting = |selector: i64| json!({"type":arg(json!(35)),"selector":arg(json!(selector))});
    let features = |settings: V| descriptor(json!({"featureSettings":arg(settings)}));
    let mut steps = Steps::default();
    let body = refused(&mut steps, api("SwiftUICore.Font.body", undefined()));
    let known = steps.add(resolve("font", features(json!([setting(2), setting(3)]))));
    let bad = refused(&mut steps, features(json!([setting(2), setting(3), null])));
    let rows = steps.run();
    assert!(said(value(&rows[body])).contains("contentSize"));
    assert_eq!(resolved(&rows[known])["features"], arg(json!({"ss01":0})));
    assert!(said(value(&rows[bad])).contains("OpenType"));
}

#[test]
fn a_missing_trait_is_distinct_from_a_measured_zero_and_names_keep_their_reason() {
    let traits = |v: V| descriptor(json!({"traits":arg(json!({"weight":arg(v)}))}));
    let mut steps = Steps::default();
    let regular =
        [json!(0), V::Null, json!(false), json!([])].map(|v| steps.add(resolve("font", traits(v))));
    let missing = refused(&mut steps, traits(undefined()));
    let face = refused(
        &mut steps,
        descriptor(json!({"family":arg(json!("Example")),"face":arg(undefined())})),
    );
    let rows = steps.run();
    for at in regular {
        assert_eq!(resolved(&rows[at])["weight"], arg(json!("regular")));
    }
    assert!(said(value(&rows[missing])).contains("weight of the font has no name"));
    assert!(said(value(&rows[face])).ends_with("does not name Example undefined"));
}

#[test]
fn a_malformed_descriptor_receiver_keeps_unknown_attribute_diagnostics() {
    for (name, key) in [
        ("init(fontAttributes:)", "fontAttributes"),
        ("addingAttributes(_:)", "attributes"),
    ] {
        let make = |fields: V| {
            let mut args = json!({"self":arg(V::Null)});
            args[key] = arg(fields);
            api(&format!("UIKit.UIFontDescriptor.{name}"), args)
        };
        let mut steps = Steps::default();
        let empty = [json!({}), json!({"size":dp(17)})].map(|fields| {
            steps.add(resolve("font", make(fields)));
            steps.add(show(reference("font.0.value")))
        });
        let unmeasured = refused(&mut steps, make(json!({"unmeasured":arg(json!(1))})));
        let array = refused(&mut steps, make(json!([])));
        let rows = steps.run();
        for at in empty {
            assert_eq!(rows[at], undefined(), "{name}");
        }
        assert!(said(value(&rows[unmeasured])).contains("attribute unmeasured"));
        assert!(said(value(&rows[array])).contains("Unresolved arguments"));
    }
}

#[test]
fn descriptor_traits_tell_invalid_numbers_arrays_null_and_absent_values_apart() {
    for key in ["weight", "width"] {
        let changed = |v: V| {
            let mut traits = json!({});
            traits[key] = arg(v);
            let fields = json!({"textStyle":arg(json!("body")),"traits":arg(traits)});
            resolve_in("font", descriptor(fields), json!({"contentSize":"large"}))
        };
        let mut steps = Steps::default();
        let zero = steps.add(changed(json!(0)));
        let zeros = [
            V::Null,
            json!([" \u{feff}0.00\u{feff}"]),
            json!(["0b0"]),
            json!([["0o0"]]),
            json!(["0x0"]),
        ]
        .map(|v| (steps.add(changed(v)), steps.add(type_of("font.0.value"))));
        let bad = [
            undefined(),
            number("NaN"),
            number("Infinity"),
            number("-Infinity"),
            json!(["\u{85}0\u{85}"]),
            json!([["\u{85}"]]),
        ]
        .map(|v| {
            steps.add(changed(v));
            steps.add(problem_of("font.0.value"))
        });
        let rows = steps.run();
        for (at, kind) in zeros {
            assert_eq!(value(&rows[kind]), "font");
            assert_eq!(resolved(&rows[at]), resolved(&rows[zero]));
        }
        for at in bad {
            let reason = said(value(&rows[at]));
            assert!(
                reason.contains(&format!("{key} of the font has no name")),
                "{reason}"
            );
        }
    }
}
