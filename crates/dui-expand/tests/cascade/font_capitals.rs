//! The built sheet supplies a caps request independently of individual feature tags.
use crate::support::cases::expand_stylesheet;
use dui_core::source_model::{Element, StyleProperty as P, StyleSyntax, StyleValue as V};

fn winner(element: &Element, property: P) -> &V {
    let mut matches = element.style.iter().filter(|d| d.property == property);
    let declaration = matches
        .next()
        .unwrap_or_else(|| panic!("missing {property:?} in {}", element.id));
    assert!(matches.next().is_none());
    assert_eq!(declaration.from.syntax, StyleSyntax::Stylesheet);
    assert_eq!(declaration.from.location.file, "styles/app.css");
    &declaration.value
}

fn feature(element: &Element, tag: &str, expected: u32) {
    let V::FontFeatures { settings } = winner(element, P::FontFeatures) else {
        panic!("missing feature union")
    };
    let matching: Vec<_> = settings
        .iter()
        .filter(|s| s.tag == tag)
        .map(|s| s.value)
        .collect();
    assert_eq!(matching, [expected], "{tag}");
}

fn keyword(element: &Element, property: P, expected: &str) {
    assert_eq!(
        winner(element, property),
        &V::Keyword {
            value: expected.into()
        }
    );
}

#[test]
fn caps_and_synthesis_have_independent_compiled_winners() {
    for (caps, tags) in [
        ("small-caps", &["smcp"][..]),
        ("all-small-caps", &["smcp", "c2sc"]),
        ("petite-caps", &["pcap"]),
        ("all-petite-caps", &["pcap", "c2pc"]),
        ("unicase", &["unic"]),
        ("titling-caps", &["titl"]),
    ] {
        let stylesheet = format!(
            ".a {{ font-variant-caps: normal; font-synthesis-small-caps: auto; }}
             .a {{ font-variant-caps: {caps}; font-synthesis-small-caps: none;
                   font-synthesis-weight: none; font-synthesis-style: none; }}"
        );
        let elements = expand_stylesheet(&stylesheet, &["a"]);
        let el = &elements[0];
        keyword(el, P::FontVariantCaps, caps);
        for tag in tags {
            feature(el, tag, 1)
        }
        for property in [
            P::FontSynthesisSmallCaps,
            P::FontSynthesisWeight,
            P::FontSynthesisStyle,
        ] {
            keyword(el, property, "none");
        }
    }
}

#[test]
fn position_features_and_explicit_overrides_survive_composition() {
    let elements = expand_stylesheet(
        r#"
        .sub { font-variant-position:sub; }
        .super { font-variant-position:super; }
        .off { font-variant-caps:small-caps; font-feature-settings:"smcp" 0; }
        .feature { font-feature-settings:"smcp" 1; }
        .bad { font-variant-caps:unknown; }"#,
        &["sub", "super", "off", "feature", "bad", "absent"],
    );
    feature(&elements[0], "subs", 1);
    feature(&elements[1], "sups", 1);
    keyword(&elements[2], P::FontVariantCaps, "small-caps");
    feature(&elements[2], "smcp", 0);
    feature(&elements[3], "smcp", 1);
    for el in &elements[3..] {
        assert!(
            !el.style
                .iter()
                .any(|d| d.property == P::FontVariantCaps
                    && d.from.syntax == StyleSyntax::Stylesheet)
        );
    }
}

#[test]
fn palette_selection_is_independent_of_the_caps_request() {
    let elements = expand_stylesheet(
        ".a {font-palette: normal; font-variant-caps: small-caps;}
         .a {font-palette: dark;} .b {font-palette: light;} .c {font-palette: normal;}",
        &["a", "b", "c"],
    );
    for (element, palette) in elements.iter().zip(["dark", "light", "normal"]) {
        keyword(element, P::FontPalette, palette);
    }
    keyword(&elements[0], P::FontVariantCaps, "small-caps");
    feature(&elements[0], "smcp", 1);
}
