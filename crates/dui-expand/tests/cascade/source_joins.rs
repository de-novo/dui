//! Built-sheet witnesses for the post-cascade inputs in expand-support-facts.
use crate::support::cases::expand_stylesheet;
use dui_core::source_model::{Element, StyleProperty as P, StyleSyntax, StyleValue as V};

fn winner(element: &Element, property: P) -> &V {
    let mut entries = element.style.iter().filter(|d| d.property == property);
    let entry = entries
        .next()
        .unwrap_or_else(|| panic!("no {property:?} for {}", element.id));
    assert!(entries.next().is_none());
    assert_eq!(entry.from.syntax, StyleSyntax::Stylesheet);
    assert_eq!(entry.from.location.file, "styles/app.css");
    assert!(!matches!(entry.value, V::Unresolved { .. }));
    &entry.value
}

#[test]
fn split_owners_follow_the_winning_compiled_longhand() {
    for (name, value) in [
        ("overflow-clip-margin", "content-box 4px"),
        ("perspective-origin", "12px 28px"),
        ("-webkit-perspective-origin", "21px 35px"),
        ("text-decoration-inset", "3px 12%"),
        ("initial-letter", "3.5 2"),
        ("font-size-adjust", "cap-height 0.8"),
        ("text-fit", "per-line shrink 80%"),
        ("text-fit", "grow 150%"),
        ("offset-path", "path('M0 0 L20 20')"),
        ("offset-rotate", "reverse 20deg"),
        ("offset-anchor", "10% 35%"),
        ("offset-position", "5px 6px"),
    ] {
        let elements = expand_stylesheet(
            &format!(".a {{ {name}: {value}; }} .bad {{ {name}: invalid-input; }}"),
            &["a", "bad", "absent"],
        );
        let canonical = dui_css::legacy::canonical_property_name(name);
        let values = dui_css::simple::split(canonical, value)
            .or_else(|| dui_css::motion::split(canonical, value))
            .expect("fixture splits");
        for (property, expected) in values {
            assert_eq!(winner(&elements[0], property), &expected, "{name}: {value}");
            for element in &elements[1..] {
                let supplied = element
                    .style
                    .iter()
                    .any(|d| d.property == property && !matches!(d.value, V::Unresolved { .. }));
                assert!(
                    !supplied,
                    "{name} unexpectedly supplies {property:?} on {}",
                    element.id
                );
            }
        }
    }
}

#[test]
fn offset_shorthand_supplies_every_explicit_motion_input() {
    let elements = expand_stylesheet(
        ".a { offset: 5px 6px path('M0 0 L20 20') 30% reverse 20deg / 10% 35%; }",
        &["a"],
    );
    for (name, raw) in [
        ("offset-path", "path('M0 0 L20 20')"),
        ("offset-rotate", "reverse 20deg"),
        ("offset-anchor", "10% 35%"),
        ("offset-position", "5px 6px"),
    ] {
        for (property, value) in dui_css::motion::split(name, raw).expect("motion witness") {
            assert_eq!(winner(&elements[0], property), &value);
        }
    }
}

#[test]
fn caps_require_a_keyword_origin_even_when_features_request_the_same_glyph() {
    let elements = expand_stylesheet(
        r#".caps { font-variant-caps: small-caps; }
           .caps { font-variant-caps: petite-caps; }
           .variant { font-variant: small-caps; }
           .font { font: small-caps 18px serif; }
           .feature { font-feature-settings: "smcp" 1; }
           .bad { font-variant-caps: invalid-caps; }
           .axes { font-optical-sizing: none; }"#,
        &[
            "caps", "variant", "font", "feature", "bad", "axes", "absent",
        ],
    );
    for (i, keyword) in ["petite-caps", "small-caps", "small-caps"]
        .into_iter()
        .enumerate()
    {
        assert_eq!(
            winner(&elements[i], P::FontVariantCaps),
            &V::Keyword {
                value: keyword.to_owned()
            }
        );
    }
    assert!(matches!(
        winner(&elements[3], P::FontFeatures),
        V::FontFeatures { .. }
    ));
    for el in &elements[3..] {
        assert!(
            !el.style
                .iter()
                .any(|d| matches!(d.property, P::FontVariantCaps | P::FontOpticalSize))
        );
    }
}
