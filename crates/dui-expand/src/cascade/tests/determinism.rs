//! Indexes, caches and identities agree with an exhaustive evaluation.

use super::support::{animation_table, expansion_model, location, measured_tree};
use crate::cascade::animation_override::animation_override_evidence_uncached;
use crate::cascade::cache::{
    CANDIDATE_CONTENT_IDS, CONTEXT_INTERNS, ELEMENT_STATE_ROWS, RULE_IDS_CACHE, RULE_STATE_CACHE,
    SELECTOR_NODE_INTERNS, SIGNATURE_INTERNS, STATE_REASONS, TABLE_CONTENT_IDS,
};
use crate::cascade::custom_properties::clear_custom_value_cache;
use crate::cascade::element_ctx::ElementCascadeCtx;
use crate::cascade::element_tree::{ElementTree, MAX_SELECTOR_DEPTH, SubjectIndex};
use crate::cascade::evidence::{AnimationLookup, ClassEvidence, Tri};
use crate::cascade::identity::{cascade_table_identity, rule_selector_identity, shared_reasons};
use crate::cascade::rule_state::{class_only_subject, rule_state, rule_state_uncached};
use crate::cascade::selectors::matching::match_complex;
use crate::cascade::selectors::state::{
    autofocus_presence, focusable_state, subtree_autofocus_state,
};
use crate::cascade::source_index::{index_source_nodes, source_element_key};
use crate::cascade::subject_index::{rightmost_positive_definitely_no, subject_mismatch};
use crate::options::Viewport;
use dui_core::source_model as sm;
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

#[test]
fn focus_evidence_matches_preorder_scan_at_every_remaining_depth() {
    fn scan(tree: &ElementTree, index: usize, depth: usize) -> Tri {
        if depth > MAX_SELECTOR_DEPTH {
            return Tri::Maybe;
        }
        let candidate = |i| autofocus_presence(tree.element(i)).and(focusable_state(tree, i));
        let mut state = candidate(index);
        if state != Tri::No {
            for earlier in 0..index {
                match candidate(earlier) {
                    Tri::Yes => {
                        state = Tri::No;
                        break;
                    }
                    Tri::Maybe => state = Tri::Maybe,
                    Tri::No => {}
                }
            }
        }
        let node = tree.element(index);
        for child in &node.children {
            state = state.or(scan(tree, *child, depth + 1));
        }
        if state != Tri::Yes && node.children_unknown {
            Tri::Maybe
        } else {
            state
        }
    }
    // Every permutation of absent, uncertain and present on four buttons,
    // including a blocked control, a sibling and a nested candidate.
    for pattern in 0..81_usize {
        let mut tree = measured_tree(1);
        let template = tree.elements[0].clone();
        for i in 1..=4 {
            let mut child = template.clone();
            child.tag = "button".into();
            child.attrs.clear();
            let parent = usize::from(i == 2 || i == 3);
            child.parent = Some(parent);
            match (pattern / 3_usize.pow(i - 1)) % 3 {
                1 => {
                    child.unknown_attrs.insert("autofocus".into());
                }
                2 => {
                    child.attrs.insert("autofocus".into(), String::new());
                }
                _ => {}
            }
            if i == 2 {
                child.attrs.insert("disabled".into(), String::new());
            }
            child.children_unknown = i == 3 && pattern % 2 == 1;
            let index = tree.elements.len();
            tree.elements[parent].children.push(index);
            tree.elements.push(child);
        }
        assert!(tree.autofocus.get().is_none());
        for depth in (0..=MAX_SELECTOR_DEPTH + 1).rev() {
            for index in 0..tree.elements.len() {
                let expected = scan(&tree, index, depth);
                for _ in 0..2 {
                    assert_eq!(
                        subtree_autofocus_state(&tree, index, depth),
                        expected,
                        "pattern={pattern}, index={index}, depth={depth}"
                    );
                }
            }
        }
    }
}

#[test]
fn focus_evidence_bounds_wide_tree_work_and_preserves_unknown_depth() {
    let mut tree = measured_tree(1);
    let mut child = tree.elements[0].clone();
    child.parent = Some(0);
    tree.elements[0].children = (1..=16_384).collect();
    tree.elements.resize(16_385, child);
    assert_eq!(subtree_autofocus_state(&tree, 0, 0), Tri::No);
    assert_eq!(
        subtree_autofocus_state(&tree, 0, MAX_SELECTOR_DEPTH),
        Tri::Maybe
    );
    let evidence = tree.autofocus.get().expect("focus index");
    assert!(
        evidence[1..]
            .iter()
            .all(|e| e.subtree[1].get() == Some(&Tri::No))
    );
    assert_eq!(subtree_autofocus_state(&tree, 0, 0), Tri::No);
}

#[test]
fn open_class_rows_preserve_rule_state_reasons_and_environment() {
    let sheet = dui_css::StylesheetFile::parse(
        "sheet.css",
        r#"
            .item.extra { width: 2px }
            @media (min-width: 700px) { .item { color: red } }
            span.item { width: 3px }
            .item:not(.other) { width: 5px }
            .parent > .item { width: 7px }
            .item[data-open] { width: 9px }
            @container (width > 3px) { .item { width: 11px } }
        "#
        .into(),
    )
    .expect("sheet");
    let table = dui_css::parse_file(&sheet).model;
    let index = SubjectIndex::new(&table);
    assert_eq!(
        table
            .rules
            .iter()
            .filter(|rule| class_only_subject(rule))
            .count(),
        2
    );
    let mut tree = measured_tree(12345);
    let mut peer = tree.elements[0].clone();
    peer.tag = "span".into();
    peer.attrs.clear();
    tree.elements.push(peer);
    for node in &mut tree.elements {
        node.classes = ClassEvidence::PartiallyKnown(BTreeSet::new());
    }
    tree.subject_index = Some(SubjectIndex::new(&table));
    clear_custom_value_cache(tree.table_identity, false, None);
    for open in [true, false] {
        for node in &mut tree.elements {
            node.attrs_open = open;
        }
        let first = index
            .shared_open_row(ElementCascadeCtx {
                table: &table,
                tree: &tree,
                element: 0,
                viewport: None,
                color_scheme: None,
            })
            .expect("first");
        let second = index
            .shared_open_row(ElementCascadeCtx {
                table: &table,
                tree: &tree,
                element: 1,
                viewport: None,
                color_scheme: None,
            })
            .expect("second");
        assert!(std::ptr::eq(first, second));
        for (i, rule) in table.rules.iter().enumerate() {
            let Some((state, reasons)) = &second.states[i] else {
                continue;
            };
            let expected = rule_state_uncached(
                rule,
                i,
                ElementCascadeCtx {
                    table: &table,
                    tree: &tree,
                    element: 1,
                    viewport: None,
                    color_scheme: None,
                },
            );
            assert_eq!(
                rule_state(
                    rule,
                    i,
                    ElementCascadeCtx {
                        table: &table,
                        tree: &tree,
                        element: 1,
                        viewport: None,
                        color_scheme: None
                    }
                ),
                expected
            );
            assert!(RULE_STATE_CACHE.with(|cache| cache.borrow().is_empty()));
            assert_eq!((*state, reasons.as_ref()), (expected.0, &expected.1));
            assert_eq!(reasons.iter().any(|r| r.contains("attributes")), open);
        }
        assert!(
            index
                .shared_open_row(ElementCascadeCtx {
                    table: &table,
                    tree: &tree,
                    element: 0,
                    viewport: None,
                    color_scheme: Some(sm::ColorScheme::Dark)
                })
                .is_none()
        );
        let narrow = Viewport {
            width: 390.,
            height: Some(844.),
            initial_font_size: 16.,
            color_scheme: None,
            media: Default::default(),
        };
        assert!(
            index
                .shared_open_row(ElementCascadeCtx {
                    table: &table,
                    tree: &tree,
                    element: 0,
                    viewport: Some(narrow),
                    color_scheme: None
                })
                .is_none()
        );
    }
    for classes in [
        ClassEvidence::Closed(BTreeSet::new()),
        ClassEvidence::PartiallyKnown(BTreeSet::from(["item".into()])),
        ClassEvidence::Finite {
            yes: BTreeSet::new(),
            maybe: BTreeSet::from(["extra".into()]),
        },
    ] {
        tree.elements[0].classes = classes;
        assert!(
            index
                .shared_open_row(ElementCascadeCtx {
                    table: &table,
                    tree: &tree,
                    element: 0,
                    viewport: None,
                    color_scheme: None
                })
                .is_none()
        );
    }
}

#[test]
fn indexed_subjects_and_ancestor_filters_preserve_exhaustive_rule_states() {
    let mut table = animation_table();
    let example = table.rules[0].clone();
    table.rules = [
        ".absent",
        ".hit",
        "div",
        "div.hit.extra",
        ".maybe",
        ".hit.maybe",
        ".ancestor > .hit",
        ".ancestor .hit",
        "section .hit",
        "[data-open] > div",
        ":where(.absent, .ancestor) > :is(.hit, .maybe)",
        ":not(.absent)",
        ":has(.hit)",
        "div ~ .hit",
        ".absent + .hit",
        "div::before",
        "*",
        "#unknown .hit",
        ".absent :is(.maybe, .hit)",
        ".ancestor > div > .hit",
    ]
    .into_iter()
    .enumerate()
    .map(|(i, selector)| {
        let mut rule = example.clone();
        rule.id = format!("r{i}");
        rule.selector = selector.into();
        rule.selector_ast = dui_css::parse_selector(selector).0;
        rule
    })
    .collect();
    let index = SubjectIndex::new(&table);
    for open in [false, true] {
        for classes in [
            ClassEvidence::Closed(BTreeSet::new()),
            ClassEvidence::Closed(BTreeSet::from(["hit".into()])),
            ClassEvidence::Finite {
                yes: BTreeSet::from(["hit".into()]),
                maybe: BTreeSet::from(["maybe".into(), "hit".into()]),
            },
            ClassEvidence::PartiallyKnown(BTreeSet::new()),
        ] {
            let mut tree = measured_tree(1);
            let mut parent = tree.elements[0].clone();
            parent.classes = if open {
                ClassEvidence::PartiallyKnown(BTreeSet::new())
            } else {
                ClassEvidence::Closed(BTreeSet::new())
            };
            parent.opaque_component = open;
            parent.attrs_open = open;
            parent.parent = Some(0);
            parent.children = vec![2];
            let mut leaf = tree.elements[0].clone();
            leaf.classes = classes;
            leaf.parent = Some(1);
            leaf.positional_unknown = open;
            tree.elements[0].classes = ClassEvidence::Closed(BTreeSet::from(["ancestor".into()]));
            tree.elements[0].children = vec![1];
            tree.elements.extend([parent, leaf]);
            for element in 0..3 {
                let evaluate = |i: usize| {
                    let state = rule_state_uncached(
                        &table.rules[i],
                        i,
                        ElementCascadeCtx {
                            table: &table,
                            tree: &tree,
                            element,
                            viewport: None,
                            color_scheme: None,
                        },
                    );
                    (state.0 != Tri::No).then_some((i, state))
                };
                let full: Vec<_> = (0..table.rules.len()).filter_map(evaluate).collect();
                let candidates = index
                    .candidates(tree.element(element))
                    .unwrap_or_else(|| (0..table.rules.len()).collect());
                let filtered: Vec<_> = candidates
                    .into_iter()
                    .filter(|i| !rightmost_positive_definitely_no(&table.rules[*i], &tree, element))
                    .filter_map(evaluate)
                    .collect();
                assert_eq!(filtered, full, "element {element}, open {open}");
            }
        }
    }
}

#[test]
fn positive_lists_require_every_alternative_to_be_impossible() {
    let mut tree = measured_tree(1);
    for (source, reject) in [
        (":is(.outer .missing, span)", true),
        (":where([hidden], :is(.missing, #other))", true),
        (":is(.absent, div)", false),
        (":is(.missing, [data-dui-measurement])", false),
        (":is(.absent, *)", false),
        (":not(.missing)", false),
        (":has(.missing)", false),
        (":where(:not(.missing), .absent)", false),
        (":is(.missing):where(div)", true),
    ] {
        let (ast, _, _) = dui_css::parse_selector(source);
        assert!(!ast.parse_error, "{source}");
        assert_eq!(subject_mismatch(&ast, &tree, 0, 1), reject, "{source}");
    }
    tree.elements[0].classes = ClassEvidence::PartiallyKnown(BTreeSet::new());
    tree.elements[0].attrs_open = true;
    tree.elements[0].opaque_component = true;
    for source in [
        ":is(.unknown)",
        ":where([hidden])",
        ":is(span)",
        ":is(#unknown)",
    ] {
        let (ast, _, _) = dui_css::parse_selector(source);
        assert!(!subject_mismatch(&ast, &tree, 0, 1), "{source}");
    }
}

#[test]
fn pruning_agrees_with_full_matching_across_depth_and_class_evidence() {
    let mut sources: Vec<String> = [
        ":is(.a .missing, .candidate)",
        ":where(.ancestor > .absent, #target)",
        ":is(:where(div), [hidden])",
        ":not(:is(.absent))",
        ":has(.absent)",
        ":is(div, .absent):where(.missing)",
        ":is(.other, :where(.candidate))",
    ]
    .into_iter()
    .map(String::from)
    .collect();
    let mut nested = ".absent".to_owned();
    for _ in 0..10 {
        nested = format!(":where({nested})");
        sources.push(nested.clone());
    }
    for classes in [
        ClassEvidence::Closed(BTreeSet::new()),
        ClassEvidence::Closed(BTreeSet::from(["candidate".into()])),
        ClassEvidence::PartiallyKnown(BTreeSet::new()),
        ClassEvidence::Finite {
            yes: BTreeSet::new(),
            maybe: BTreeSet::from(["candidate".into()]),
        },
    ] {
        let mut tree = measured_tree(1);
        tree.elements[0].classes = classes;
        for (index, source) in sources.iter().enumerate() {
            let (ast, _, _) = dui_css::parse_selector(source);
            let full = match_complex(&ast, rule_selector_identity(1, index), &tree, 0, 0);
            if subject_mismatch(&ast, &tree, 0, 1) {
                assert_eq!(full, Tri::No, "{source}");
            }
        }
    }
}

#[test]
fn attribute_open_animation_evidence_is_repeatable_across_allocations() {
    let table = animation_table();
    let tree = measured_tree(cascade_table_identity(&table).0);
    let mut outcomes = Vec::new();
    for round in 0..32usize {
        let noise = (0..24usize)
            .map(|index| vec![round as u8; 32 + index * 17])
            .collect::<Vec<_>>();
        drop(noise);
        drop(table.clone());
        let evidence = animation_override_evidence_uncached(
            ElementCascadeCtx {
                table: &table,
                tree: &tree,
                element: 0,
                viewport: None,
                color_scheme: None,
            },
            AnimationLookup::Property {
                settled_execution: true,
            },
        );
        outcomes.push(format!("{evidence:?}"));
    }
    assert!(
        outcomes.windows(2).all(|pair| pair[0] == pair[1]),
        "attribute-open decisions differ across repeated allocations: {outcomes:?}"
    );
    assert!(
        outcomes[0].contains("opacity"),
        "the enumerable keyframes property must remain precise: {}",
        outcomes[0]
    );
}

#[test]
fn source_index_borrows_nested_nodes_and_omits_ambiguous_locations() {
    let mut model = expansion_model(0);
    let mut child = model.components[0].root.clone();
    let sm::Node::Element(nested) = &mut child else {
        panic!("expected a child element");
    };
    nested.tag = "span".into();
    nested.id = "nested".into();
    let child_key = source_element_key(nested);
    let sm::Node::Element(root) = &mut model.components[0].root else {
        panic!("expected a root element");
    };
    let root_key = source_element_key(root);
    root.children.push(child);
    let index = index_source_nodes(&model);
    let source = &model.components[0].root;
    assert!(std::ptr::eq(index[&root_key], source));
    assert!(std::ptr::eq(index[&child_key], source.children()[0]));

    let mut other = model.components[0].clone();
    other.id = "other".into();
    other.root = source.children()[0].clone();
    model.components.push(other);
    let index = index_source_nodes(&model);
    assert!(index.contains_key(&root_key));
    assert!(!index.contains_key(&child_key));
}

#[test]
fn content_language_changes_invalidate_nested_rule_matches_across_expansions() {
    let mut model = expansion_model(0);
    let table = model.built_css_cascade.as_mut().expect("cascade");
    let mut rule = table.rules[0].clone();
    rule.id = "translated".to_owned();
    rule.selector = ".card:where(:lang(ko))".to_owned();
    rule.selector_ast = dui_css::parse_selector(&rule.selector).0;
    rule.source_order += 1;
    let from = rule.declarations[0].from.clone();
    rule.declarations = vec![dui_css::expand_declaration("width", "21px", false, from)];
    table.candidate_sets[0].rule_ids.push(rule.id.clone());
    table.rules.push(rule);
    for (lang, expected) in [("ko-KR", 21.0), ("en", 1.0), ("ko", 21.0)] {
        let sm::Node::Element(node) = &mut model.components[0].root else {
            panic!("root")
        };
        node.props.insert(
            "lang".into(),
            serde_json::from_value(json!({"kind":"literal","value":lang})).expect("lang"),
        );
        let result = crate::expand_model(
            &model,
            &crate::options::ExpandOptions {
                component: "root".into(),
                values: crate::options::InputValues::default(),
                viewport: None,
                root_font_size: None,
                settled_execution: false,
                proven_container_inline_sizes: Default::default(),
            },
        )
        .expect("expand");
        let sm::Node::Element(node) = &result.model.components[0].root else {
            panic!("root")
        };
        assert!(
            node.style
                .iter()
                .any(|decl| decl.property == sm::StyleProperty::Width
                    && matches!(decl.value,sm::StyleValue::Length{value,..} if value==expected)),
            "{lang} {:?}",
            node.style
        );
    }
}

#[test]
fn equal_reasons_share_storage_only_within_a_pass() {
    let first = shared_reasons(vec!["a".into(), "b".into()]);
    let same = shared_reasons(vec!["a".into(), "b".into()]);
    let reversed = shared_reasons(vec!["b".into(), "a".into()]);
    assert!(Rc::ptr_eq(&first, &same));
    assert_ne!(first, reversed);
    clear_custom_value_cache(0, true, Some(0));
    let later = shared_reasons(vec!["a".into(), "b".into()]);
    assert_eq!(first, later);
    assert!(!Rc::ptr_eq(&first, &later));
}

#[test]
fn identity_interns_reset_without_reusing_ids() {
    let mut table_ids = BTreeSet::new();
    let mut candidate_ids = BTreeSet::new();
    let mut selector_ids = BTreeSet::new();
    let mut expected_shape = None;
    for round in 0..16 {
        let model = expansion_model(round);
        crate::expand_model(
            &model,
            &crate::options::ExpandOptions {
                component: "root".into(),
                values: crate::options::InputValues::default(),
                viewport: None,
                root_font_size: None,
                settled_execution: false,
                proven_container_inline_sizes: Default::default(),
            },
        )
        .expect("expansion");
        let shape = (
            TABLE_CONTENT_IDS.with(|cache| cache.borrow().len()),
            CANDIDATE_CONTENT_IDS.with(|cache| cache.borrow().len()),
            SELECTOR_NODE_INTERNS.with(|cache| cache.borrow().len()),
            SIGNATURE_INTERNS.with(|cache| cache.borrow().len()),
            CONTEXT_INTERNS.with(|cache| cache.borrow().len()),
            ELEMENT_STATE_ROWS.with(|cache| cache.borrow().len()),
        );
        assert!(STATE_REASONS.with(|cache| cache.borrow().is_empty()));
        assert_eq!(shape.0, 1, "only the current table may remain interned");
        if let Some(expected) = expected_shape {
            assert_eq!(shape, expected, "interner shape grows across expansions");
        } else {
            expected_shape = Some(shape);
        }
        TABLE_CONTENT_IDS.with(|cache| {
            for id in cache.borrow().values() {
                assert!(table_ids.insert(*id), "table id {id} was reused");
            }
        });
        CANDIDATE_CONTENT_IDS.with(|cache| {
            for ids in cache.borrow().values() {
                assert!(
                    candidate_ids.insert(ids.identity),
                    "candidate id {} was reused",
                    ids.identity
                );
            }
        });
        SELECTOR_NODE_INTERNS.with(|cache| {
            for id in cache.borrow().values() {
                assert!(selector_ids.insert(*id), "selector id {id} was reused");
            }
        });
    }
}

/// A site has one set of sheets and many screens, so a rule list is made once.
#[test]
fn screens_with_the_same_sheets_share_the_rule_lists() {
    let lists = |model: &sm::SourceModel| {
        crate::expand_model(
            model,
            &crate::options::ExpandOptions {
                component: "root".into(),
                values: crate::options::InputValues::default(),
                viewport: None,
                root_font_size: None,
                settled_execution: false,
                proven_container_inline_sizes: Default::default(),
            },
        )
        .expect("expansion");
        let lists = RULE_IDS_CACHE.with(|cache| cache.borrow().clone());
        let lists = lists.into_iter().flat_map(|(question, lists)| {
            let lists = lists.into_iter();
            lists.map(move |(property, list)| ((question, property), list))
        });
        lists.collect::<BTreeMap<_, _>>()
    };
    let model = expansion_model(1);
    let mut other_screen = model.clone();
    let sm::Node::Element(root) = &mut other_screen.components[0].root else {
        panic!("root")
    };
    root.tag = "section".into();
    let (first, second) = (lists(&model), lists(&other_screen));
    assert!(!first.is_empty());
    for (key, list) in &first {
        assert!(Rc::ptr_eq(list, &second[key]), "{key:?} was made again");
    }
    let other_sheets = lists(&expansion_model(2));
    assert!(other_sheets.keys().all(|key| !first.contains_key(key)));
}

/// A save of a text leaves the elements as they are, so the rules that match them stay known.
#[test]
fn the_matched_rules_stay_for_the_same_elements_only() {
    let page = |class: &str, title: &str| {
        let mut model = expansion_model(1);
        let sm::Node::Element(root) = &mut model.components[0].root else {
            panic!("root")
        };
        let class = json!({"className":{"kind":"literal","value":class}});
        root.props = serde_json::from_value(class).expect("class");
        let text = json!({"kind":"text","id":"t","parts":[{"kind":"literal","value":title}],"location":location()});
        root.children = vec![serde_json::from_value(text).expect("text")];
        model
    };
    let rules = |model: &sm::SourceModel| {
        crate::expand_model(
            model,
            &crate::options::ExpandOptions {
                component: "root".into(),
                values: crate::options::InputValues::default(),
                viewport: None,
                root_font_size: None,
                settled_execution: false,
                proven_container_inline_sizes: Default::default(),
            },
        )
        .expect("expansion");
        ELEMENT_STATE_ROWS.with(|cache| cache.borrow().values().cloned().collect::<Vec<_>>())
    };
    let first = rules(&page("card", "Before"));
    assert!(!first.is_empty());
    let kept = |other: &[_]| {
        assert_eq!(other.len(), first.len());
        first
            .iter()
            .zip(other)
            .all(|(row, other)| Rc::ptr_eq(row, other))
    };
    let other_text = rules(&page("card", "After"));
    assert!(kept(&other_text), "the rules were matched again");
    let other_element = rules(&page("plain", "After"));
    assert!(!kept(&other_element));
}

#[test]
fn an_evaluation_numbers_its_environments() {
    let tree = measured_tree(0);
    let viewport = |width| {
        Some(Viewport {
            width,
            height: None,
            initial_font_size: 16.0,
            color_scheme: None,
            media: Default::default(),
        })
    };
    let numbers = [
        (viewport(1280.0), None),
        (viewport(1280.0), Some(sm::ColorScheme::Dark)),
        (viewport(390.0), None),
        (None, None),
        (viewport(1280.0), None),
    ]
    .map(|environment| tree.environment_number(environment));
    assert_eq!(numbers, [0, 1, 2, 3, 0]);
}
