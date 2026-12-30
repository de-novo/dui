//! Exercise the public compiled-sheet path. Every pair is different from the
//! omitted case and from each other at each listed destination. These are
//! contribution checks, independent of visual fidelity or full value coverage.
use super::support::{
    cases::expand,
    model::{close_static_document, element, model},
    values::target,
};
use dui_core::source_model as sm;
use serde::Deserialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

const FILE: &str = "styles/compiled.css";
const PREFIX: &str = ".other{opacity:0.11;}.probe{";
const PAIRS: &str = include_str!("../../../../fixtures/compiled-styles/inputs.jsonl");

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Pair {
    input: String,
    values: [String; 2],
    properties: Vec<sm::StyleProperty>,
    #[serde(default)]
    context: String,
    #[serde(default)]
    svg: bool,
    // Composite values such as background layers keep the source of the
    // image declaration, even when only a component of the layer changes.
    #[serde(default)]
    composite: bool,
}

fn read(context: &str, svg: bool, assignment: Option<(&str, &str)>) -> sm::Element {
    let mut css = format!("{PREFIX}{context}");
    let start = css.len();
    if let Some((name, raw)) = assignment {
        css.push_str(&format!("{name}:{raw};"));
    }
    css.push('}');
    let file = dui_css::StylesheetFile::parse(FILE, css.clone()).expect("compiled CSS");
    let sheet = dui_css::parse_file(&file).model;
    if let Some((name, _)) = assignment {
        let mut declarations = sheet
            .rules
            .iter()
            .flat_map(|rule| &rule.declarations)
            .filter(|decl| decl.from.location.start as usize >= start);
        let decl = declarations
            .next()
            .unwrap_or_else(|| panic!("missing {css}"));
        assert!(declarations.next().is_none(), "{css}");
        assert_eq!(
            decl.css_property,
            dui_css::legacy::canonical_property_name(name),
            "{css}"
        );
        check_span(&css, &decl.from, start, css.len() - 1);
    }
    let (outer, tag) = if svg {
        ("svg", "rect")
    } else {
        ("main", "div")
    };
    let node = element("probe@0", tag, "probe", vec![], vec![]);
    let root = element("root@0", outer, "host", vec![node], vec![]);
    let mut source = model(root, vec![], vec![]);
    source.extractor.name = "dui-lang-html".into();
    source.files.push(sm::SourceFile {
        path: FILE.into(),
        language: sm::Language::Css,
        sha256: format!("{:x}", Sha256::digest(css.as_bytes())),
        imports: vec![],
    });
    source.built_css_cascade = Some(sheet);
    close_static_document(&mut source);
    target(&expand(&source, Some(800.0)).model)
}

fn check_span(css: &str, source: &sm::StyleSource, start: usize, end: usize) {
    assert_eq!(source.syntax, sm::StyleSyntax::Stylesheet, "{css}");
    assert_eq!(source.location.file, FILE, "{css}");
    assert_eq!(source.location.start as usize, start, "{css}");
    assert_eq!(source.location.end as usize, end, "{css}");
    assert_eq!(source.text, css[start..end], "{css}");
}

fn resolved(value: &Value) -> bool {
    match value {
        Value::Array(items) => items.iter().all(resolved),
        Value::Object(obj) => {
            !matches!(value["kind"].as_str(), Some("raw" | "unresolved"))
                && obj.values().all(resolved)
        }
        Value::Bool(_) | Value::Number(_) | Value::String(_) | Value::Null => true,
    }
}

fn winner(node: &sm::Element, property: sm::StyleProperty) -> Option<&sm::StyleDeclaration> {
    node.style.iter().rev().find(|s| s.property == property)
}

fn observe(
    pair: &Pair,
    raw: &str,
    node: &sm::Element,
    base: &sm::Element,
    property: sm::StyleProperty,
) -> Value {
    let css = format!("{PREFIX}{}{}:{raw};}}", pair.context, pair.input);
    let actual = winner(node, property).unwrap_or_else(|| panic!("{css} did not set {property:?}"));
    let omitted = winner(base, property);
    let start = PREFIX.len() + pair.context.len();
    if pair.composite {
        let source = &actual.from;
        assert_eq!(
            Some(source),
            omitted.map(|d| &d.from),
            "composite origin changed in {css}"
        );
        let (a, b) = (source.location.start as usize, source.location.end as usize);
        assert!(
            PREFIX.len() <= a && a < b && b <= start,
            "not from the companion in {css}"
        );
        check_span(&css, source, a, b);
    } else {
        check_span(&css, &actual.from, start, css.len() - 1);
    }
    let value = serde_json::to_value(&actual.value).expect("model value");
    assert!(
        resolved(&value),
        "{property:?} is unresolved in {css}: {value}"
    );
    assert_ne!(
        omitted.map(|d| &d.value),
        Some(&actual.value),
        "{property:?} coincides with omission in {css}"
    );
    value
}

#[test]
fn compiled_values_reach_their_own_model_destinations() {
    let mut controls = BTreeMap::new();
    let mut routes = BTreeSet::new();
    let mut spellings = BTreeSet::new();
    for line in PAIRS.lines() {
        let pair: Pair = serde_json::from_str(line).unwrap_or_else(|err| panic!("{err} in {line}"));
        assert_ne!(pair.values[0], pair.values[1], "{line}");
        assert!(!pair.properties.is_empty(), "{line}");
        let control = controls
            .entry((pair.svg, pair.context.clone()))
            .or_insert_with(|| read(&pair.context, pair.svg, None));
        let [first, second] = pair
            .values
            .each_ref()
            .map(|v| read(&pair.context, pair.svg, Some((&pair.input, v))));
        for &property in &pair.properties {
            assert!(
                routes.insert((pair.input.clone(), property)),
                "duplicate target for {line}"
            );
            let a = observe(&pair, &pair.values[0], &first, control, property);
            let b = observe(&pair, &pair.values[1], &second, control, property);
            assert_ne!(a, b, "{property:?} did not change for {line}");
        }
        spellings.insert(pair.input);
    }
    assert_eq!(spellings.len(), 591);
    assert_eq!(routes.len(), 796);
}

#[test]
fn legacy_grid_gaps_compete_at_the_same_axis_and_keep_the_authored_spelling() {
    use sm::StyleProperty::{ColumnGap, RowGap};
    for (css, row, column) in [
        (
            "gap:1px 2px;grid-row-gap:4px;grid-column-gap:8px;",
            ("grid-row-gap:4px;", 4.0),
            ("grid-column-gap:8px;", 8.0),
        ),
        (
            "grid-row-gap:4px!important;grid-column-gap:8px;gap:12px;",
            ("grid-row-gap:4px!important;", 4.0),
            ("gap:12px;", 12.0),
        ),
        (
            "grid-gap:1px 2px;column-gap:7px;grid-row-gap:-1px;",
            ("grid-gap:1px 2px;", 1.0),
            ("column-gap:7px;", 7.0),
        ),
        (
            "--size:11px;grid-row-gap:var(--size);grid-column-gap:var(--none, 3px);",
            ("grid-row-gap:var(--size);", 11.0),
            ("grid-column-gap:var(--none, 3px);", 3.0),
        ),
    ] {
        let target = read(css, false, None);
        for (axis, (name, px)) in [(RowGap, row), (ColumnGap, column)] {
            let value =
                winner(&target, axis).unwrap_or_else(|| panic!("{axis:?} missing for {css}"));
            assert_eq!(value.from.text, name, "{css}");
            assert_eq!(
                value.value,
                sm::StyleValue::Length {
                    value: px,
                    unit: sm::LengthUnit::Px
                },
                "{css}"
            );
        }
    }
}
