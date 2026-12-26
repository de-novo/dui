//! Text declarations from compiled sheets, including the origin after substitution.
use crate::support::cases::expand_stylesheet;
use dui_core::source_model::{Element, StyleProperty as P, StyleSyntax, StyleValue as V};

fn expect(element: &Element, property: P, expected: &str) {
    let mut declarations = element.style.iter().filter(|d| d.property == property);
    let winner = declarations.next().expect("typed declaration");
    assert!(declarations.next().is_none());
    assert_eq!(winner.from.location.file, "styles/app.css");
    assert_eq!(winner.from.syntax, StyleSyntax::Stylesheet);
    assert_eq!(
        winner.value,
        V::Keyword {
            value: expected.into()
        },
        "{property:?} in {}",
        element.id
    );
}

#[test]
fn limits_keep_their_positions_and_do_not_override_the_hyphen_or_language() {
    for (input, expected) in [
        ("+015", "15"),
        ("000015", "15"),
        ("AUTO 06", "auto 6"),
        ("auto +6 auto", "auto 6 auto"),
        ("auto 6 02", "auto 6 2"),
        ("calc(12 + 3)", "15"),
        ("var(--parts)", "auto 6 2"),
    ] {
        let sheet = format!(
            r#".a {{ --parts: auto +6 02; hyphens:auto; -webkit-locale:"en";
            hyphenate-limit-chars:40; hyphenate-character:"=" }}
            .a {{ hyphenate-limit-chars:{input} }}"#
        );
        let elements = expand_stylesheet(&sheet, &["a"]);
        let element = &elements[0];
        expect(element, P::HyphenationLimits, expected);
        expect(element, P::Hyphenation, "auto");
        expect(element, P::HyphenationCharacter, r#""=""#);
        expect(element, P::ContentLanguage, r#""en""#);
    }
}

#[test]
fn a_spacing_winner_is_independent_of_automatic_script_spacing() {
    for trim in ["space-all", "normal", "space-first", "trim-start"] {
        let sheet = format!(
            ".a {{ text-spacing-trim:space-all; text-autospace:normal; --trim:{trim} }}
            .a {{ text-spacing-trim:var(--trim); word-spacing:normal }}"
        );
        let elements = expand_stylesheet(&sheet, &["a"]);
        expect(&elements[0], P::TextSpacingTrim, trim);
        expect(&elements[0], P::TextAutospace, "normal");
        expect(&elements[0], P::WordSpacing, "normal");
    }
}

#[test]
fn shorthand_component_order_and_independent_mode_and_style_winners() {
    for (input, expected) in [
        ("wrap collapse", "normal"),
        ("preserve wrap", "pre-wrap"),
        ("preserve nowrap", "pre"),
        ("wrap preserve-breaks", "pre-line"),
        ("wrap break-spaces", "break-spaces"),
        ("collapse nowrap", "nowrap"),
        ("var(--pair)", "pre-wrap"),
    ] {
        let sheet = format!(
            ".a {{ --pair:preserve wrap; white-space:nowrap; text-wrap-style:balance }}
            .a {{ white-space:{input} }}"
        );
        let elements = expand_stylesheet(&sheet, &["a"]);
        expect(&elements[0], P::WhiteSpace, expected);
        expect(&elements[0], P::LineBreakStrategy, "balance");
    }
}

#[test]
fn later_wrap_shorthand_preserves_the_collapse_component() {
    let elements = expand_stylesheet(
        ".a {white-space:preserve nowrap; text-wrap:balance}
        .b {white-space:wrap preserve; text-wrap-mode:nowrap}
        .c {white-space:preserve nowrap; text-wrap:wrap pretty}",
        &["a", "b", "c"],
    );
    for (index, space) in ["pre-wrap", "pre", "pre-wrap"].iter().enumerate() {
        expect(&elements[index], P::WhiteSpace, space);
    }
    expect(&elements[0], P::LineBreakStrategy, "balance");
    expect(&elements[2], P::LineBreakStrategy, "pretty");
}

/// The capture replay consumes the actual winning declarations, with origins,
/// from this test. Each case starts with a fresh compiled stylesheet.
#[test]
fn typography_picture_winners() {
    let mut pictures = std::collections::BTreeMap::new();
    for row in include_str!("typography.tsv")
        .lines()
        .filter(|r| !r.starts_with('#'))
    {
        let fields: Vec<_> = row.split('\t').collect();
        let [id, lang, width, _, context, property, before, winner, wrong] = fields.as_slice()
        else {
            panic!("invalid typography row {row}");
        };
        let font = if *lang == "ja" {
            "font-size:24px;line-height:32px;font-family:'Hiragino Sans'"
        } else {
            "font-size:20px;line-height:24px;font-family:Arial"
        };
        let common = format!(
            ".target {{ width:{width}px; {font}; -webkit-locale:\"{lang}\"; {context}; {property}:{before} }}"
        );
        for (phase, value) in [
            ("before", None),
            ("after", Some(winner)),
            ("wrong", Some(wrong)),
        ] {
            let mut css = common.clone();
            if let Some(word) = value {
                css.push_str(&format!(" .target {{ {property}:{word} }}"));
            }
            let elements = expand_stylesheet(&css, &["target"]);
            // The fixture already supplies its own user-agent defaults.
            // Keep every compiled-sheet declaration, including wrong values.
            let style: Vec<_> = elements[0]
                .style
                .iter()
                .filter(|d| d.from.syntax != StyleSyntax::UserAgent)
                .collect();
            assert!(
                style
                    .iter()
                    .all(|d| d.from.syntax == StyleSyntax::Stylesheet
                        && !matches!(d.value, V::Unresolved { .. })),
                "{id} {phase} {style:?}"
            );
            assert!(style.iter().any(|d| d.property == P::Width));
            assert!(
                style.iter().any(|d| d.from.text.contains(*property)),
                "missing {property} in {id} {phase}: {style:?}"
            );
            assert!(
                pictures
                    .insert(
                        format!("{id}-{phase}"),
                        serde_json::json!({"css":css,"style":style})
                    )
                    .is_none()
            );
        }
    }
    println!(
        "typography-pictures {}",
        serde_json::to_string(&pictures).expect("pictures")
    );
}
