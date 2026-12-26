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
