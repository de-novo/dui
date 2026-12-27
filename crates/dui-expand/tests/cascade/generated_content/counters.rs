//! Counter effects are ordinary generated text, never extra source children.
use super::{expand, generated_box_text, generated_icon, generated_source, sm, target};
use crate::support::model::{close_static_document, element, nested_target};

const COMPILED: &str = include_str!("../../../../../fixtures/css-counters/compiled.css");
const CONTROL: &str = include_str!("../../../../../fixtures/css-counters/control.css");

fn side(host: &sm::Element, before: bool) -> Option<String> {
    let boxes = host.generated_boxes.as_ref()?;
    let node = if before { &boxes.before } else { &boxes.after };
    let sm::Node::Element(element) = node.as_ref()? else {
        return None;
    };
    Some(generated_box_text(element))
}

fn pair(css: &str, before: &str, after: &str) {
    let host = generated_icon(css, 390.);
    assert!(host.children.is_empty());
    assert_eq!(side(&host, true).as_deref(), Some(before), "{css}");
    assert_eq!(side(&host, false).as_deref(), Some(after), "{css}");
}

fn unresolved(host: &sm::Element, pseudo: &str) {
    assert!(side(host, pseudo == "::before").is_none());
    assert!(
        host.unresolved_style
            .iter()
            .any(|issue| issue.css_property.as_deref() == Some("content")
                && issue.reason.starts_with(pseudo)),
        "{:?}",
        host.unresolved_style
    );
}

#[test]
fn compiled_pair_matches_literal_control_and_each_winner_matters() {
    for css in [COMPILED, CONTROL] {
        pair(css, "11/3 ", " 11.3/3");
    }
    for (omit, before, after) in [
        ("counter-reset: part 7 item -2;", "4/3 ", " 4.3/3"),
        ("counter-increment: part 2;", "7/3 ", " 7.3/3"),
        ("counter-increment: inherit;", "9/3 ", " 9.3/3"),
        ("counter-set: item 4;", "11/-3 ", " 11.3/-3"),
        ("counter-increment: item -1;", "11/4 ", " 11.3/4"),
        ("counter-reset: part 2;", "11/3 ", " 12/3"),
        ("counter-increment: part;", "11/3 ", " 11.2/3"),
    ] {
        assert_eq!(COMPILED.matches(omit).count(), 1);
        pair(&COMPILED.replace(omit, ""), before, after);
    }
}

#[test]
fn counter_effects_keep_compiled_sources_without_a_second_layout_penalty() {
    let expanded = expand(&generated_source(COMPILED), Some(1440.));
    for (path, names) in [
        (&[][..], ["counter-reset", "counter-increment"]),
        (&[0][..], ["counter-increment", "counter-set"]),
    ] {
        let node = nested_target(&expanded.model, path);
        for name in names {
            let entry = node
                .unmodeled_style
                .iter()
                .find(|entry| entry.css_property == name)
                .expect("the source of the consumed counter");
            assert_eq!(entry.location.file, "styles/compiled.css");
            assert!(!entry.affects_layout && !entry.affects_paint, "{entry:?}");
            assert!(
                !node
                    .unresolved_style
                    .iter()
                    .any(|issue| issue.css_property.as_deref() == Some(name))
            );
        }
    }
    let glyph = target(&expanded.model);
    let boxes = glyph.generated_boxes.expect("generated pair");
    for node in [boxes.before, boxes.after] {
        let Some(sm::Node::Element(boxed)) = node else {
            panic!("missing generated box")
        };
        assert_eq!(boxed.location.file, "styles/compiled.css");
        assert!(!boxed.unresolved_style.iter().any(|issue| {
            issue.reason.starts_with("unmodeled property counter-")
                || issue.reason == "unmodeled property content"
        }));
    }
}

#[test]
fn names_are_case_sensitive_and_reads_can_come_from_a_custom_property() {
    pair(
        r#".panel{counter-reset: Part -3 part 10 transparent 6}
         .glyph{counter-increment: Part 2 Part -1 transparent; --label: COUNTER(Part)}
         .glyph::before{content: var(--label) "/" counter(part)}
         .glyph::after{content:counter(transparent)}"#,
        "-2/10",
        "7",
    );
    let uppercase = generated_icon(
        ".glyph{counter-reset: A 6}.glyph::before{content:COUNTER(A)}",
        390.,
    );
    assert_eq!(side(&uppercase, true).as_deref(), Some("6"));
}

#[test]
fn inherit_copies_computed_operations_even_from_a_boxless_parent() {
    pair(
        r#".panel{--step:3;counter-reset:x 2;counter-increment:x var(--step);counter-set:y -7}
        .glyph{--step:50;counter-reset:inherit;counter-increment:inherit;counter-set:inherit}
        .glyph::before{content:counters(x,".") "/" counter(y);counter-increment:y}
        .glyph::after{counter-set:inherit;content:counter(y)}"#,
        "5.5/-6",
        "-7",
    );
    pair(
        r#".panel{display:contents;counter-increment:x 5}
        .glyph{counter-increment:inherit}.glyph::before{content:counter(x)}
        .glyph::after{counter-increment:inherit;content:counter(x)}"#,
        "5",
        "10",
    );
}

#[test]
fn dropped_tokens_and_computed_invalid_winners_are_distinct() {
    for (winner, expected) in [
        ("x 2px", "9"),
        ("x none", "9"),
        ("default", "9"),
        ("none", "4"),
        ("initial", "4"),
        ("unset", "4"),
        ("var(--missing)", "4"),
        ("var(--bad)", "4"),
        ("var(--missing, x -2)", "2"),
    ] {
        let css = format!(
            ".panel{{counter-reset:x 4}} .glyph{{counter-increment:x 5;--bad:x 2px}}
            .glyph{{counter-increment:{winner}}}.glyph::before{{content:counter(x)}}"
        );
        assert_eq!(
            side(&generated_icon(&css, 390.), true).as_deref(),
            Some(expected),
            "{css}"
        );
    }
}

#[test]
fn displaced_scopes_stop_at_the_parent_and_hidden_boxes_never_change_values() {
    let mut source = generated_source(
        r#"
        .panel{counter-reset:x 1}
        .scope{counter-reset:x 8}
        .nested{counter-reset:x 4}
        .nested::before{counter-increment:x -1;content:counters(x,".")}
        .scope::before, .scope::after, .reader::before{content:counters(x,".")}
        .hidden{display:none;counter-increment:x 100}
        .next{counter-reset:x -2 x 6}
        .next::before{content:none;counter-set:x 99}
        .next::after{content:counters(x,".")}"#,
    );
    close_static_document(&mut source);
    let leaf = element("nested", "span", "nested", vec![], vec![]);
    let sm::Node::Element(root) = &mut source.components[0].root else {
        panic!("panel")
    };
    root.children = serde_json::from_value(serde_json::json!([
        element("scope", "div", "scope", vec![leaf], vec![]),
        element("hidden", "div", "hidden", vec![], vec![]),
        element("reader", "div", "reader", vec![], vec![]),
        element("next", "div", "next", vec![], vec![]),
    ]))
    .expect("concrete siblings");
    let model = expand(&source, Some(390.)).model;
    // ::before precedes the reset on the first real child.
    assert_eq!(
        side(&nested_target(&model, &[0]), true).as_deref(),
        Some("1.8")
    );
    assert_eq!(
        side(&nested_target(&model, &[0, 0]), true).as_deref(),
        Some("1.8.3")
    );
    // ::after is the last child, a following sibling of .nested (CSS Pseudo 4 §4.1).
    assert_eq!(
        side(&nested_target(&model, &[0]), false).as_deref(),
        Some("1.8.3")
    );
    // Outside .scope, the inner reset expires. A hidden increment
    // would be observable here, before .next creates its own counter.
    assert_eq!(
        side(&nested_target(&model, &[2]), true).as_deref(),
        Some("1.8")
    );
    assert_eq!(
        side(&nested_target(&model, &[3]), false).as_deref(),
        Some("1.6")
    );
}

#[test]
fn reversed_start_is_local_and_an_explicit_set_can_restore_a_known_value() {
    pair(".glyph{counter-reset:reversed(x) 9}.glyph::before{counter-increment:x -2;content:counter(x)}
        .glyph::after{content:counter(x)}", "7", "7");
    let host = generated_icon(
        ".glyph{counter-reset:reversed(x) y 6}
        .glyph::before{content:counter(x)}.glyph::after{content:counter(y)}",
        390.,
    );
    unresolved(&host, "::before");
    assert_eq!(side(&host, false).as_deref(), Some("6"));
    let set = generated_icon(
        ".glyph{counter-reset:reversed(x);counter-set:x 0}.glyph::before{content:counter(x)}",
        390.,
    );
    assert_eq!(side(&set, true).as_deref(), Some("0"));
}

#[test]
fn uncertain_winners_and_optional_pseudo_elements_cannot_supply_definite_numbers() {
    for css in [
        ".glyph{counter-increment:x 2}@media(min-width:800px){.glyph{counter-increment:x 3}}",
        ".glyph::before{counter-increment:x;content:'a'}@media(min-width:800px){.glyph::before{content:none}}",
    ] {
        let source = generated_source(&format!("{css}.glyph::after{{content:counter(x)}}"));
        unresolved(&target(&expand(&source, None).model), "::after");
        let narrow = target(&expand(&source, Some(390.)).model);
        let wide = target(&expand(&source, Some(1440.)).model);
        assert_ne!(side(&narrow, false), side(&wide, false));
    }
}

#[test]
fn a_read_only_accounts_for_the_counter_instances_that_it_uses() {
    for (read, hidden, consumed) in [
        ("counter(x)", "", false),
        ("counters(x, '.')", "", true),
        ("counters(x, '.')", "display:none;", false),
    ] {
        let css = format!(
            ".panel{{counter-reset:x 12}} .glyph{{counter-reset:x 7}}
             .glyph::before{{{hidden}content:{read}}}"
        );
        let model = expand(&generated_source(&css), Some(390.)).model;
        let panel = nested_target(&model, &[]);
        let reset = panel
            .unmodeled_style
            .iter()
            .find(|entry| entry.css_property == "counter-reset")
            .expect("the outer reset keeps its source");
        assert_eq!(
            reset.affects_layout || reset.affects_paint,
            !consumed,
            "{css}"
        );
    }
}
