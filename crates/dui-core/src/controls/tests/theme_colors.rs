//! Colors that the theme of the app puts in the place of those of a look.

use super::*;

fn themed(control: Value, scheme: ColorScheme) -> Result<SourceModel, String> {
    let mut model = model(control, &[], json!([]));
    expand(&mut model, scheme)?;
    validate(&model).expect("the parts are a valid model");
    Ok(model)
}

fn switch(colors: Value) -> Value {
    json!({ "kind": "switch", "look": "flutter", "state": ["checked"], "colors": colors })
}

fn track(control: Value, scheme: ColorScheme) -> String {
    let model = themed(control, scheme).expect("the switch is drawn");
    paint(part(root(&model), "track")).to_owned()
}

#[test]
fn a_color_of_the_theme_replaces_that_of_the_look_in_its_scheme_only() {
    let red = json!({ "primary": { "light": "#C00000" } });
    assert_eq!(track(switch(red.clone()), ColorScheme::Light), "#c00000");
    assert_eq!(track(switch(red), ColorScheme::Dark), "#d0bcff");
    let both = json!({ "primary": { "light": "#c00000", "dark": "#ff8080" } });
    assert_eq!(track(switch(both), ColorScheme::Dark), "#ff8080");
    let other = json!({ "tertiary": { "light": "#c00000" } });
    assert_eq!(track(switch(other), ColorScheme::Light), "#6750a4");
}

/// The disabled handle is `onSurface` at 38 percent laid over `surface`.
#[test]
fn the_shades_of_a_color_follow_the_theme() {
    let slider = json!({ "kind": "slider", "look": "flutter", "state": ["disabled"], "numbers": { "value": 0.25 },
        "colors": { "onSurface": { "light": "#000000" }, "surface": { "light": "#ffffff" } } });
    let model = themed(slider, ColorScheme::Light).expect("the slider is drawn");
    assert_eq!(paint(part(root(&model), "handle")), "#9e9e9e");
}

#[test]
fn the_controls_inside_a_control_have_its_colors() {
    let look = json!({ "schemaVersion": 1, "look": "test", "sources": { "own": "this test" },
        "colors": { "ink": { "light": "#000000", "source": "own" } },
        "controls": {
            "dot": { "source": "own", "root": { "parts": [{ "name": "fill", "style": { "background": "$ink/0.5" } }] } },
            "pair": { "source": "own", "root": { "parts": [{ "name": "inner", "use": { "kind": "dot" } }] } } } });
    let looks = Looks::parse(&[&look.to_string()]).expect("a look");
    let pair =
        json!({ "kind": "pair", "look": "test", "colors": { "ink": { "light": "#c00000" } } });
    let mut model = model(pair, &[], json!([]));
    expand_with(&mut model, &looks, ColorScheme::Light).expect("the look is read");
    assert_eq!(paint(part(root(&model), "fill")), "#c0000080");
}

#[test]
fn a_color_that_the_look_does_not_have_is_an_error() {
    let wrong = switch(json!({ "primry": { "light": "#c00000" } }));
    let reason = themed(wrong, ColorScheme::Light).expect_err("the name is wrong");
    assert_eq!(reason, "The look flutter has no color primry");
}

#[test]
fn a_color_of_the_theme_is_a_name_with_a_color() {
    let wrong = [
        json!({ "Primary": { "light": "#c00000" } }),
        json!({ "primary": {} }),
        json!({ "primary": { "light": "red" } }),
        json!({ "primary": { "dark": "#c0000" } }),
    ];
    for colors in wrong {
        let mut model = model(switch(json!({})), &[], json!([]));
        let Node::Element(root) = &mut model.components[0].root else {
            panic!("the root is an element");
        };
        let control = root.control.as_mut().expect("a control");
        control.colors = serde_json::from_value(colors.clone()).expect("the shape is right");
        assert!(validate(&model).is_err(), "{colors}");
    }
}

#[test]
fn flutter_button_roles_match_the_official_control_in_each_scheme() {
    let recorded: Value = serde_json::from_str(include_str!(
        "../../../../../rules/controls/measured/flutter.v1.json"
    ))
    .expect("Flutter control measurements");
    for (scheme, name) in [(ColorScheme::Light, "light"), (ColorScheme::Dark, "dark")] {
        for suffix in ["", "-disabled", "-pressed", "-hovered", "-focused"] {
            let case = &recorded["cases"][format!("button-material3{suffix}")];
            let measured = &case["scenes"][name]["measured"]["style"];
            let control = json!({"kind":"button", "look":"flutter", "state":case["states"]});
            let model = themed(control, scheme).expect("the button is drawn");
            let button = root(&model);
            assert_eq!(
                button.control.as_ref().and_then(|c| c.open.as_deref()),
                Some([].as_slice())
            );
            assert_eq!(paint(button), measured["background"]);
            assert_eq!(
                value(button, P::FontSize),
                &V::Length {
                    value: measured["text"]["fontSize"]
                        .as_f64()
                        .expect("button label size"),
                    unit: LengthUnit::Sp
                }
            );
        }
    }
}

#[test]
fn removing_a_flutter_role_reveals_only_the_missing_measurement() {
    let base = include_str!("../../../../../rules/controls/material3.v1.json");
    let flutter = include_str!("../../../../../rules/controls/flutter.v1.json");
    for (field, role, kind) in [
        ("colors", "primary", "color"),
        ("text", "labelLarge", "text style"),
    ] {
        let mut look: Value = serde_json::from_str(flutter).expect("Flutter look");
        let entry = look[field]
            .as_object_mut()
            .expect("roles")
            .remove(role)
            .expect("measured role");
        assert_eq!(entry["source"], "flutterTheme");
        let looks = Looks::parse(&[base, &look.to_string()]).expect("one inherited role");
        let mut button = model(
            json!({"kind":"button","look":"flutter"}),
            &["content"],
            json!([]),
        );
        expand_with(&mut button, &looks, ColorScheme::Light).expect("the button is drawn");
        let control = root(&button).control.as_ref().expect("button");
        let expected = format!(
            "The {kind} {role} comes from the material3 look; it is not measured for flutter"
        );
        assert_eq!(control.open.as_deref(), Some([expected].as_slice()));
    }
}
