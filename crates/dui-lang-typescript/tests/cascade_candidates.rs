//! Additive built-CSS cascade table and unresolved-declaration references.
use dui_core::source_model::{self as m, Node, StyleProperty as P, StyleValue as V};
use dui_lang_typescript::extract_with_css;
use std::fs;
use std::path::Path;

fn write(root: &Path, path: &str, text: &str) {
    let file = root.join(path);
    fs::create_dir_all(file.parent().expect("parent")).expect("mkdir");
    fs::write(file, text).expect(path);
}

fn fixture_source(root: &Path, tsx: &str, css: &str) -> m::SourceModel {
    write(root, "src/App.tsx", tsx);
    write(root, "built.css", css);
    extract_with_css(root, Path::new("src/App.tsx"), Some(Path::new("built.css"))).expect("extract")
}

fn fixture(root: &Path, css: &str) -> m::SourceModel {
    fixture_source(
        root,
        "export default function Screen() { return <div className=\"card\" />; }\n",
        css,
    )
}

fn screen_root(model: &m::SourceModel) -> &m::Element {
    let screen = model
        .components
        .iter()
        .find(|component| component.name == "Screen")
        .expect("screen");
    let Node::Element(root) = &screen.root else {
        panic!("element root")
    };
    root
}

fn cascade_references<'a>(node: &'a m::Node, out: &mut Vec<&'a m::BuiltCssCascadeReference>) {
    let mut children: &'a [m::Node] = &[];
    match node {
        m::Node::Fragment(fragment) => children = &fragment.children,
        m::Node::Element(element) => {
            out.extend(
                element
                    .style
                    .iter()
                    .filter_map(|declaration| declaration.cascade.as_ref()),
            );
            children = &element.children;
        }
        m::Node::Layer(layer) => {
            out.extend(
                layer
                    .style
                    .iter()
                    .filter_map(|declaration| declaration.cascade.as_ref()),
            );
            children = &layer.children;
        }
        m::Node::Instance(instance) => children = &instance.children,
        m::Node::Branch(branch) => {
            for arm in &branch.arms {
                for child in &arm.children {
                    cascade_references(child, out);
                }
            }
        }
        m::Node::List(list) => children = &list.children,
        m::Node::RenderFunction(function) => children = &function.children,
        m::Node::CreateElement(create) => children = &create.children,
        m::Node::Text(_) | m::Node::Outlet(_) | m::Node::Invoke(_) | m::Node::Placeholder(_) => {}
    }
    for child in children {
        cascade_references(child, out);
    }
}

fn candidate_rule_ids<'a>(
    table: &'a m::BuiltCssCascade,
    reference: &m::BuiltCssCascadeReference,
) -> &'a [String] {
    &table
        .candidate_sets
        .iter()
        .find(|set| set.id == reference.candidate_set_id)
        .unwrap_or_else(|| panic!("missing candidate set {}", reference.candidate_set_id))
        .rule_ids
}

#[test]
fn unresolved_cascade_references_sound_candidate_rule_ids_once() {
    let model = fixture(
        tempfile::tempdir().expect("temp").path(),
        ".card { color: red; }\n.shell .card { color: blue; }\n",
    );
    let root = screen_root(&model);
    let declaration = root
        .style
        .iter()
        .find(|declaration| declaration.property == P::Color)
        .expect("color");
    let V::Unresolved { reason, .. } = &declaration.value else {
        panic!("unresolved cascade: {declaration:?}")
    };
    assert_eq!(reason, "Cannot prove the winning built CSS cascade");
    let reference = declaration.cascade.as_ref().expect("cascade reference");
    assert_eq!(reference.css_property, "color");
    let table = model.built_css_cascade.as_ref().expect("cascade table");
    assert_eq!(table.version, 1);
    assert_eq!(table.rules.len(), 2, "{table:#?}");
    let candidate_ids = candidate_rule_ids(table, reference);
    assert_eq!(candidate_ids.len(), 2);
    for id in candidate_ids {
        assert!(
            table.rules.iter().any(|rule| &rule.id == id),
            "missing {id}"
        );
    }
    assert!(
        reference
            .incompleteness
            .contains(&m::BuiltCssCascadeIncompleteness::OuterAncestor)
    );
    // The challenger `.shell .card` could match through outer ancestry. Soundness means it is present.
    let ids: Vec<_> = candidate_ids
        .iter()
        .map(|id| {
            table
                .rules
                .iter()
                .find(|rule| &rule.id == id)
                .expect("rule")
                .selector
                .as_str()
        })
        .collect();
    assert!(ids.contains(&".shell .card"), "{ids:?}");
}

#[test]
fn impossible_subject_class_is_filtered_but_possible_contextual_rule_is_kept() {
    let model = fixture(
        tempfile::tempdir().expect("temp").path(),
        ".other { color: black; }\n.card { color: red; }\n.shell .card { color: blue; }\n",
    );
    let root = screen_root(&model);
    let declaration = root
        .style
        .iter()
        .find(|declaration| declaration.property == P::Color)
        .expect("color");
    let reference = declaration.cascade.as_ref().expect("cascade reference");
    let table = model.built_css_cascade.as_ref().expect("table");
    let selectors: Vec<_> = candidate_rule_ids(table, reference)
        .iter()
        .map(|id| {
            table
                .rules
                .iter()
                .find(|rule| &rule.id == id)
                .expect("rule")
                .selector
                .as_str()
        })
        .collect();
    assert!(
        !selectors.contains(&".other"),
        "impossible own-compound class leaked: {selectors:?}"
    );
    assert!(
        selectors.contains(&".shell .card"),
        "possible outer-ancestor challenger missing: {selectors:?}"
    );
}

#[test]
fn identical_candidate_sets_are_interned_with_deterministic_ids() {
    let tsx = "export default function Screen() { return <div><div className=\"card\" /><span className=\"card\" /></div>; }\n";
    let css = ".card { color: red; }\n.shell .card { color: blue; }\n";
    let first = fixture_source(tempfile::tempdir().expect("temp").path(), tsx, css);
    let second = fixture_source(tempfile::tempdir().expect("temp").path(), tsx, css);
    let first_table = first.built_css_cascade.as_ref().expect("table");
    let second_table = second.built_css_cascade.as_ref().expect("table");
    assert_eq!(first_table.candidate_sets, second_table.candidate_sets);
    assert_eq!(
        first_table.candidate_sets.len(),
        1,
        "identical ordered sets were not interned: {:#?}",
        first_table.candidate_sets
    );
    let component = first
        .components
        .iter()
        .find(|component| component.name == "Screen")
        .expect("screen");
    let mut references = Vec::new();
    cascade_references(&component.root, &mut references);
    assert_eq!(references.len(), 2, "{references:#?}");
    assert!(
        references
            .iter()
            .all(|reference| reference.candidate_set_id == "c000001"),
        "candidate set ids are not stable first-use ids: {references:#?}"
    );
    assert_eq!(
        candidate_rule_ids(first_table, references[0]),
        first_table.candidate_sets[0].rule_ids.as_slice()
    );
    assert!(
        first_table.candidate_sets[0]
            .rule_ids
            .iter()
            .map(|id| {
                first_table
                    .rules
                    .iter()
                    .find(|rule| &rule.id == id)
                    .expect("rule")
                    .selector
                    .as_str()
            })
            .any(|selector| selector == ".shell .card"),
        "sound contextual challenger missing: {:#?}",
        first_table.candidate_sets[0]
    );
}

#[test]
fn media_and_shorthand_metadata_are_additive_and_valid() {
    let model = fixture(
        tempfile::tempdir().expect("temp").path(),
        "@media (min-width: 700px) and (prefers-color-scheme: dark) { .card { border: 1px solid var(--line); } }\n.shell .card { border-width: 2px; }\n",
    );
    let table = model.built_css_cascade.as_ref().expect("table");
    let media_rule = table
        .rules
        .iter()
        .find(|rule| rule.selector == ".card")
        .expect("media rule");
    assert_eq!(media_rule.when.len(), 1);
    assert_eq!(
        media_rule.when[0].min_width.as_ref().expect("min").value,
        700.
    );
    assert_eq!(media_rule.when[0].color_scheme, Some(m::ColorScheme::Dark));
    let border = &media_rule.declarations[0];
    assert_eq!(border.css_property, "border");
    assert!(
        border
            .longhands
            .iter()
            .any(|longhand| longhand.css_property == "border-top-width")
    );
    assert!(border.longhands.iter().all(
        |longhand| matches!(&longhand.value, V::Unresolved { reason, .. } if reason == "CSS custom property substitution is required before shorthand decomposition")
    ));
    assert!(model.built_css_cascade.is_some());
}

#[test]
fn open_class_input_keeps_preflight_rows_as_instance_candidates() {
    let model = fixture_source(
        tempfile::tempdir().expect("temp").path(),
        "export default function Screen(props: { className?: string }) { return <button className={props.className} />; }\n",
        "button { border: 0 solid; font: inherit; padding: 0; }\n.border { border-width: 1px; }\n.text-sm { font-size: 14px; }\n.font-medium { font-weight: 500; }\n.leading-5 { line-height: 20px; }\n.px-4 { padding-inline-start: 1rem; padding-inline-end: 1rem; }\n",
    );
    let root = screen_root(&model);
    for property in [
        P::BorderWidth,
        P::FontSize,
        P::FontWeight,
        P::LineHeight,
        P::PaddingStart,
        P::PaddingEnd,
    ] {
        let declaration = root
            .style
            .iter()
            .find(|declaration| declaration.property == property)
            .unwrap_or_else(|| panic!("missing {property:?}"));
        let V::Unresolved { reason, .. } = &declaration.value else {
            panic!("{property:?} was decided at definition time: {declaration:?}")
        };
        assert_eq!(reason, "Cannot prove the winning built CSS cascade");
        assert!(
            declaration.cascade.is_some(),
            "{property:?} lost its candidate reference"
        );
    }
}

#[test]
fn physical_inline_padding_is_not_copied_to_a_logical_side_at_definition_time() {
    let model = fixture(
        tempfile::tempdir().expect("temp").path(),
        ".card { padding-right: 2rem; }\n",
    );
    let root = screen_root(&model);
    for property in [P::PaddingStart, P::PaddingEnd] {
        if let Some(declaration) = root
            .style
            .iter()
            .find(|declaration| declaration.property == property)
        {
            let V::Unresolved { reason, .. } = &declaration.value else {
                panic!("{property:?} was decided at definition time: {declaration:?}")
            };
            assert_eq!(reason, "Cannot prove the winning built CSS cascade");
            assert!(declaration.cascade.is_some());
        }
    }
}

#[test]
fn pseudo_element_rules_are_not_element_property_candidates() {
    let model = fixture(
        tempfile::tempdir().expect("temp").path(),
        ".card { color: red; }\n.card::before { color: blue; }\n.shell .card { color: green; }\n",
    );
    let root = screen_root(&model);
    let declaration = root
        .style
        .iter()
        .find(|declaration| declaration.property == P::Color)
        .expect("color");
    let reference = declaration.cascade.as_ref().expect("cascade reference");
    let table = model.built_css_cascade.as_ref().expect("table");
    let selectors: Vec<_> = candidate_rule_ids(table, reference)
        .iter()
        .map(|id| {
            table
                .rules
                .iter()
                .find(|rule| &rule.id == id)
                .expect("rule")
                .selector
                .as_str()
        })
        .collect();
    assert!(selectors.contains(&".card"), "{selectors:?}");
    assert!(selectors.contains(&".shell .card"), "{selectors:?}");
    assert!(
        !selectors.contains(&".card::before"),
        "a pseudo-element subject must not block the originating element proof: {selectors:?}"
    );
}

#[test]
fn supports_queries_use_the_versioned_chromium_baseline() {
    let model = fixture(
        tempfile::tempdir().expect("temp").path(),
        concat!(
            "@supports (display: grid) { .card { color: red; } }\n",
            "@supports (margin-trim: inline) { .card { color: blue; } }\n",
            "@supports (unlisted-feature: yes) { .card { color: green; } }\n",
        ),
    );
    let table = model.built_css_cascade.as_ref().expect("table");
    let selectors: Vec<_> = table
        .rules
        .iter()
        .map(|rule| rule.selector.as_str())
        .collect();
    assert_eq!(selectors, vec![".card", ".card"]);
    assert!(
        table.rules[0].match_limits.is_empty(),
        "proven-true support is ordinary cascade evidence: {table:#?}"
    );
    assert!(
        table.rules[1]
            .match_limits
            .iter()
            .any(|limit| limit == "@supports"),
        "unlisted support facts stay explicitly unknown: {table:#?}"
    );
    let baseline = table.support_baseline.as_ref().expect("support baseline");
    assert_eq!(baseline.engine, m::BuiltCssSupportEngine::Chromium);
    assert!(!baseline.data_version.is_empty());
}

#[test]
fn media_is_certain_branch_survives_an_unknown_has_branch() {
    let model = fixture_source(
        tempfile::tempdir().expect("temp").path(),
        concat!(
            "function Child() { return <span className=\"b\" />; }\n",
            "export default function Screen() { return <main className=\"a\"><Child /></main>; }\n",
        ),
        "@media (width<=768px) { :is(.a,.a:has(.b)) { flex-direction: column; } }\n",
    );
    let root = screen_root(&model);
    let declarations: Vec<_> = root
        .style
        .iter()
        .filter(|declaration| declaration.property == P::Direction)
        .collect();
    assert!(
        declarations.iter().any(|declaration| {
            declaration
                .when
                .as_ref()
                .and_then(|when| when.max_width.as_ref())
                .is_some_and(|width| width.value == 768.)
        }),
        "the certain `.a` branch must keep the viewport-dependent rule attached: {declarations:#?}"
    );
}

#[test]
fn standalone_unknown_has_selector_remains_a_candidate() {
    let model = fixture_source(
        tempfile::tempdir().expect("temp").path(),
        concat!(
            "function Child() { return <span className=\"b\" />; }\n",
            "export default function Screen() { return <main className=\"a\"><Child /></main>; }\n",
        ),
        "@media (width<=768px) { .a:has(.b) { flex-direction: column; } }\n",
    );
    let root = screen_root(&model);
    let declaration = root
        .style
        .iter()
        .find(|declaration| declaration.property == P::Direction)
        .expect("direction declaration");
    let reference = declaration
        .cascade
        .as_ref()
        .expect("unknown :has() must keep cascade candidates");
    let table = model.built_css_cascade.as_ref().expect("table");
    let selectors: Vec<_> = candidate_rule_ids(table, reference)
        .iter()
        .map(|id| {
            table
                .rules
                .iter()
                .find(|rule| &rule.id == id)
                .expect("rule")
                .selector
                .as_str()
        })
        .collect();
    assert!(
        selectors.contains(&".a:has(.b)"),
        "an unknown descendant branch may over-include, never drop: {selectors:?}"
    );
}

#[test]
fn where_not_and_nested_selector_lists_keep_the_certain_subject() {
    let model = fixture(
        tempfile::tempdir().expect("temp").path(),
        concat!(
            "@media (width<=768px) {\n",
            "  :where(.card,.card:has(.inside)) { flex-direction: column; }\n",
            "}\n",
            ".card:not(.missing,.other:has(.inside)) { row-gap: 1px; }\n",
        ),
    );
    let root = screen_root(&model);
    assert!(
        root.style
            .iter()
            .any(|declaration| declaration.property == P::Direction),
        ":where() branches must use the same certain-match semantics as :is(): {:#?}",
        root.style
    );
    assert!(
        root.style
            .iter()
            .any(|declaration| declaration.property == P::RowGap),
        "a selector-list argument to :not() must not drop a certain non-match: {:#?}",
        root.style
    );
}

#[test]
fn is_and_where_use_selectors_level_4_specificity() {
    let model = fixture_source(
        tempfile::tempdir().expect("temp").path(),
        "export default function Screen() { return <div id=\"hero\" className=\"card\" />; }\n",
        concat!(
            ":is(#hero,.card) { color: #ff0000; }\n",
            ".card { color: #0000ff; }\n",
            ":where(#hero,.card) { row-gap: 1px; }\n",
            ".card { row-gap: 2px; }\n",
        ),
    );
    let root = screen_root(&model);
    let color = root
        .style
        .iter()
        .find(|declaration| declaration.property == P::Color)
        .expect("color");
    assert!(
        matches!(&color.value, V::Color { value, .. } if value == "#ff0000"),
        ":is() must use its most specific argument: {color:#?}"
    );
    let row_gap = root
        .style
        .iter()
        .find(|declaration| declaration.property == P::RowGap)
        .expect("row gap");
    assert!(
        matches!(&row_gap.value, V::Length { value, .. } if *value == 2.),
        ":where() must contribute zero specificity: {row_gap:#?}"
    );
}
