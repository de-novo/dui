//! CSS properties whose model style is retired. A page that sets one keeps its components and
//! every other style. Only a value that asks for something is reported.
use dui_core::source_model::{self as m, StyleProperty as P};
use dui_css::retired::RETIRED_CSS;
use dui_expand::{ExpandOptions, InputValues, MediaEnvironment, Viewport, expand_model};
use dui_lang_typescript::extract_with_css;
use std::{collections::BTreeMap, fs, path::Path};

#[derive(serde::Deserialize)]
struct Sample {
    property: String,
    value: String,
}

/// A value other than the initial one for each property.
fn samples() -> Vec<Sample> {
    include_str!("../../../fixtures/compiled-styles/retired.jsonl")
        .lines()
        .map(|line| serde_json::from_str(line).expect("sample"))
        .collect()
}

/// The element `.a` of the page and its child, as `dui map` and an expansion give them.
fn page(css: &str, inline: &str) -> [m::Element; 2] {
    page_with_child(css, inline, "")
}

fn page_with_child(css: &str, inline: &str, child: &str) -> [m::Element; 2] {
    let dir = tempfile::tempdir().expect("temp");
    let write = |name: &str, text: &str| fs::write(dir.path().join(name), text).expect("write");
    write(
        "App.tsx",
        &format!(
            "export default function App() {{ return <main><div className=\"a\" style={{{{ {inline} }}}}><p className=\"b\" style={{{{ {child} }}}}>x</p></div></main>; }}\n"
        ),
    );
    write("app.css", &format!(".a{{width:120px;color:#112233}}{css}"));
    let model = extract_with_css(dir.path(), Path::new("App.tsx"), Some(Path::new("app.css")))
        .expect("extract");
    assert!(
        model
            .diagnostics
            .iter()
            .all(|found| found.code != "invalid-component-model"),
        "{css} {inline}: {:?}",
        model.diagnostics
    );
    let viewport = Viewport {
        width: 1440.0,
        height: Some(920.0),
        initial_font_size: 16.0,
        color_scheme: None,
        media: MediaEnvironment::default(),
    };
    let options = ExpandOptions {
        component: model.components[0].id.clone(),
        values: InputValues::default(),
        viewport: Some(viewport),
        root_font_size: None,
        settled_execution: false,
        proven_container_inline_sizes: BTreeMap::new(),
    };
    let expanded = expand_model(&model, &options).expect("expand");
    let child = |node: &m::Node| match node {
        m::Node::Element(element) => match &element.children[0] {
            m::Node::Element(child) => child.clone(),
            other => panic!("{css} {inline}: not an element: {other:?}"),
        },
        other => panic!("{css} {inline}: the component is lost: {other:?}"),
    };
    let first = child(&expanded.model.components[0].root);
    let second = child(&m::Node::Element(first.clone()));
    [first, second]
}

/// The properties an element reports.
fn reported(element: &m::Element) -> Vec<&str> {
    let unmodeled = element.unmodeled_style.iter();
    let mut names: Vec<&str> = unmodeled.map(|entry| entry.css_property.as_str()).collect();
    let unresolved = element.unresolved_style.iter();
    names.extend(unresolved.map(|entry| entry.css_property.as_deref().unwrap_or("?")));
    names.sort_unstable();
    names.dedup();
    names
}

fn styles(element: &m::Element) -> Vec<(P, &m::StyleValue)> {
    element
        .style
        .iter()
        .map(|style| (style.property, &style.value))
        .collect()
}

fn camel(property: &str) -> String {
    let mut words = property.split('-');
    let first = words.next().unwrap_or_default().to_owned();
    words.fold(first, |name, word| {
        name + &word[..1].to_uppercase() + &word[1..]
    })
}

#[test]
fn every_retired_property_has_a_sample() {
    let mut listed: Vec<&str> = RETIRED_CSS.iter().map(|(name, _)| *name).collect();
    listed.sort_unstable();
    listed.dedup();
    let samples = samples();
    let named: Vec<&str> = samples.iter().map(|s| s.property.as_str()).collect();
    assert_eq!(named, listed);
}

#[test]
fn a_real_value_costs_the_page_only_that_property() {
    let plain = page("", "");
    for Sample { property, value } in samples() {
        let css = format!(".a{{{property}:{value}}}");
        let inline = format!("{}: \"{value}\"", camel(&property));
        for [a, b] in [page(&css, ""), page("", &inline)] {
            assert_eq!(styles(&a), styles(&plain[0]), "{css}");
            assert_eq!(styles(&b), styles(&plain[1]), "{css}");
            assert_eq!(reported(&a), [property.as_str()], "{css}");
            assert_eq!(reported(&b), [""; 0], "{css}");
        }
        // An inline initial value wins over the sheet.
        let [a, _] = page(&css, &format!("{}: \"initial\"", camel(&property)));
        assert_eq!(reported(&a), [""; 0], "{css}");
    }
}

#[test]
fn an_initial_value_costs_the_page_nothing() {
    let plain = page("", "");
    for (property, _) in RETIRED_CSS {
        let initial = dui_css::property_values::initial_value_text(property).expect("recorded");
        for value in [initial, "initial", "unset", "revert", "inherit"] {
            // Style sheets of real packages set such a value on every element.
            let everywhere = format!("*{{{property}:{value}}}");
            let inline = format!("{}: \"{value}\"", camel(property));
            for [a, b] in [page(&everywhere, ""), page("", &inline)] {
                assert_eq!(styles(&a), styles(&plain[0]), "{everywhere}");
                assert_eq!(styles(&b), styles(&plain[1]), "{everywhere}");
                assert_eq!(reported(&a), [""; 0], "{everywhere}");
                assert_eq!(reported(&b), [""; 0], "{everywhere}");
            }
        }
    }
}

#[test]
fn a_value_taken_from_the_parent_is_reported_once_it_asks_for_something() {
    for Sample { property, value } in samples() {
        let css = format!(".a{{{property}:{value}}}.b{{{property}:inherit}}");
        let [a, b] = page(&css, "");
        assert_eq!(reported(&a), [property.as_str()], "{css}");
        // An inherited property is reported where it is set.
        let inherited = dui_css::property_values::inherited(&property) == Some(true);
        let expected: &[&str] = if inherited { &[] } else { &[&property] };
        assert_eq!(reported(&b), expected, "{css}");
    }
}

#[test]
fn a_condition_that_does_not_hold_reports_nothing() {
    for Sample { property, value } in samples() {
        let rule = format!(".a{{{property}:{value}}}");
        for css in [
            format!("@media print{{{rule}}}"),
            format!("@supports (display:unlisted) and (not (display:block)){{{rule}}}"),
        ] {
            let [a, _] = page(&css, "");
            assert_eq!(reported(&a), [""; 0], "{css}");
        }
    }
}

#[test]
fn shorthand_resets_do_not_report_retired_properties() {
    for element in page("*{font:16px/1.5 serif}", "") {
        assert!(!reported(&element).contains(&"font-size-adjust"));
    }
    for (name, value, property) in [
        ("font", "bold 16px Arial", "font-size-adjust"),
        (
            "font-synthesis",
            "style small-caps",
            "font-synthesis-small-caps",
        ),
    ] {
        for raw in [value, "initial", "inherit", "unset", "revert"] {
            let [a, _] = page(&format!(".a{{{name}:{raw}}}"), "");
            assert!(!reported(&a).contains(&property), "{name}: {raw}");
        }
    }
    for [a, _] in [
        page(".a{font-synthesis:none}", ""),
        page("", "fontSynthesis: \"none\""),
    ] {
        assert_keyword(&a, P::FontSynthesisSmallCaps, "none");
        assert!(!reported(&a).contains(&"font-synthesis-small-caps"));
    }
}

fn value(element: &m::Element, property: P) -> Option<&m::StyleValue> {
    element
        .style
        .iter()
        .find(|s| s.property == property)
        .map(|s| &s.value)
}

fn assert_keyword(element: &m::Element, property: P, expected: &str) {
    assert_eq!(
        value(element, property),
        Some(&m::StyleValue::Keyword {
            value: expected.into()
        }),
        "{property:?}"
    );
}

#[test]
fn size_adjust_resets_or_inherits_both_components() {
    for (property, normal) in [("font", "16px Arial"), ("font-size-adjust", "none")] {
        for raw in [normal, "initial", "inherit", "unset", "revert"] {
            let before = ".a{font-size-adjust:cap-height 0.8}.b{font-size-adjust:ch-width 0.4}";
            let sheet = format!("{before}.b{{{property}:{raw}}}");
            let inline = format!("{}: \"{raw}\"", camel(property));
            for [a, b] in [page(&sheet, ""), page_with_child(before, "", &inline)] {
                assert!(!reported(&a).contains(&"font-size-adjust"));
                assert!(
                    !reported(&b).contains(&"font-size-adjust"),
                    "{property}: {raw}"
                );
                assert_eq!(
                    value(&a, P::FontSizeAdjust),
                    Some(&m::StyleValue::Number { value: 0.8 })
                );
                assert_keyword(&a, P::FontSizeAdjustMetric, "cap-height");
                if matches!(raw, "inherit" | "unset" | "revert") {
                    for p in [P::FontSizeAdjust, P::FontSizeAdjustMetric] {
                        assert_eq!(value(&b, p), None, "{property}: {raw} {p:?}");
                    }
                } else {
                    assert_keyword(&b, P::FontSizeAdjust, "none");
                    assert_keyword(&b, P::FontSizeAdjustMetric, "ex-height");
                }
            }
        }
    }
}

#[test]
fn synthesis_shorthand_sets_the_small_caps_switch() {
    for (raw, expected) in [
        ("none", "none"),
        ("style small-caps", "auto"),
        ("initial", "auto"),
        ("inherit", "none"),
        ("unset", "none"),
    ] {
        let before = ".a{font-synthesis-small-caps:none}.b{font-synthesis-small-caps:auto}";
        let sheet = format!("{before}.b{{font-synthesis:{raw}}}");
        let inline = format!("fontSynthesis: \"{raw}\"");
        for [a, b] in [page(&sheet, ""), page_with_child(before, "", &inline)] {
            assert_keyword(&a, P::FontSynthesisSmallCaps, "none");
            assert!(!reported(&b).contains(&"font-synthesis-small-caps"));
            assert_keyword(&b, P::FontSynthesisSmallCaps, expected);
        }
    }
}

#[test]
fn layer_rollback_is_not_an_origin_reset() {
    // The ordinary longhand has no proven user-agent value.
    for [a, _] in [
        page(".a{font-synthesis:revert}", ""),
        page("", r#"fontSynthesis: "revert""#),
    ] {
        assert!(
            matches!(value(&a,P::FontSynthesisSmallCaps), Some(m::StyleValue::Unresolved{reason,..}) if reason.contains("user-agent"))
        );
    }
    for &(name, _) in dui_css::simple::SPLIT_CSS {
        assert!(!dui_css::simple::keeps_the_parents_value(
            name,
            "revert-layer"
        ));
        assert_eq!(
            dui_css::simple::keeps_the_parents_value(name, "revert"),
            name == "font-size-adjust"
        );
    }
    let [a, _] = page(".a{font-size-adjust:revert-layer}", "");
    assert!(
        a.unmodeled_style
            .iter()
            .any(|entry| entry.css_property == "font-size-adjust")
    );
    assert!(
        a.unresolved_style
            .iter()
            .any(
                |issue| issue.css_property.as_deref() == Some("font-size-adjust")
                    && issue.reason == "unmodeled property font-size-adjust"
            )
    );
    assert_eq!(value(&a, P::FontSizeAdjust), None);
    assert_eq!(value(&a, P::FontSizeAdjustMetric), None);
}
