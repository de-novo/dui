//! Component instances, branches, lists and outlets.

use super::support::{
    component, element, expand, find_element, location, model, registry_class, root_component,
    slot, slot_expr, style_declaration, text,
};
use dui_core::source_model as sm;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

#[test]
fn incomplete_table_facade_does_not_invent_missing_runtime_state() {
    let table_initial = json!({"kind":"object","properties":{
        "$duiTable":{"kind":"literal","value":1},
        "data":{"kind":"slot","slot":"root.data"},
        "columns":{"kind":"literal","value":[]},
        "state":{"kind":"object","properties":{
            "pagination":{"kind":"object","properties":{
                "pageIndex":{"kind":"literal","value":0},
                "pageSize":{"kind":"literal","value":10}
            }}
        }}
    }});
    let mut table_slot = slot("root", "table", "external");
    table_slot["initial"] = table_initial;
    let mut root_element = element("root@0", "button", vec![]);
    root_element["props"] = json!({
        "data-next-disabled":{"kind":"unary","operator":"!","value":{"kind":"slot","slot":"root.table","path":["canNextPage"]}}
    });
    let root = component(
        "root",
        root_element,
        vec![slot("root", "data", "prop"), table_slot],
    );
    let source = model(vec![root]);

    let expanded = expand(&source, BTreeMap::new()).expect("expansion");
    let sm::Node::Element(root) = &root_component(&expanded.model).root else {
        panic!("root must be an element")
    };
    assert_ne!(
        root.props.get("data-next-disabled"),
        Some(&sm::Expr::Literal { value: true.into() }),
        "an unproven table must not make a missing facade member undefined: {:#?}",
        root.props.get("data-next-disabled")
    );

    let rows = Value::Array((0..11).map(|_| json!({})).collect());
    let expanded =
        expand(&source, BTreeMap::from([("root.data".to_owned(), rows)])).expect("expansion");
    let sm::Node::Element(root) = &root_component(&expanded.model).root else {
        panic!("root must be an element")
    };
    assert_eq!(
        root.props.get("data-next-disabled"),
        Some(&sm::Expr::Literal {
            value: false.into()
        }),
        "a proven second page must still evaluate through the table runtime: {:#?}",
        root.props.get("data-next-disabled")
    );
}

#[test]
fn a_page_size_below_one_row_shows_every_row_like_a_page_size_of_zero() {
    let shown = |page_size: f64| {
        let mut table_slot = slot("root", "table", "external");
        table_slot["initial"] = json!({"kind":"object","properties":{
            "$duiTable":{"kind":"literal","value":1},
            "data":{"kind":"slot","slot":"root.data"},
            "columns":{"kind":"literal","value":[]},
            "state":{"kind":"object","properties":{
                "pagination":{"kind":"object","properties":{
                    "pageSize":{"kind":"literal","value":page_size}
                }}
            }}
        }});
        let count = json!({"kind":"slot","slot":"root.table","path":["rowModel","rows","length"]});
        let source = model(vec![component(
            "root",
            element("root@0", "div", vec![text("root@1", vec![count])]),
            vec![slot("root", "data", "prop"), table_slot],
        )]);
        let rows = Value::Array((0..3).map(|_| json!({})).collect());
        let expanded =
            expand(&source, BTreeMap::from([("root.data".to_owned(), rows)])).expect("expansion");
        let sm::Node::Element(root) = &root_component(&expanded.model).root else {
            panic!("root must be an element")
        };
        let [sm::Node::Text(text)] = root.children.as_slice() else {
            panic!("the row count must stay a text")
        };
        text.parts.clone()
    };
    assert_eq!(shown(0.5), shown(0.0));
    assert_eq!(shown(2.0), vec![sm::Expr::Literal { value: json!("2") }]);
}

#[test]
fn unproven_element_props_remain_attribute_evidence() {
    let mut root_element = element("root@0", "button", vec![]);
    root_element["props"] = json!({
        "disabled":{"kind":"unary","operator":"!","value":{"kind":"slot","slot":"root.enabled"}}
    });
    let root = component(
        "root",
        root_element,
        vec![slot("root", "enabled", "external")],
    );
    let source = model(vec![root]);
    let expanded = expand(&source, BTreeMap::new()).expect("expansion");
    let sm::Node::Element(root) = &root_component(&expanded.model).root else {
        panic!("root must be an element")
    };
    assert!(
        matches!(root.props.get("disabled"), Some(sm::Expr::Opaque { .. })),
        "an unproven DOM prop must remain explicit attribute evidence: {:#?}",
        root.props.get("disabled")
    );
}

#[test]
fn instance_props_bind_into_the_inlined_element_tree() {
    let child = component(
        "child",
        element(
            "child@0",
            "section",
            vec![text("child@1", vec![slot_expr("child", "message")])],
        ),
        vec![slot("child", "message", "prop")],
    );
    let instance = json!({
        "kind":"instance",
        "id":"root@instance",
        "component":"child",
        "props":{"message":slot_expr("root","message")},
        "location":location(),
    });
    let root = component(
        "root",
        element("root@0", "div", vec![instance]),
        vec![slot("root", "message", "external")],
    );
    let source = model(vec![child, root]);
    let expanded = expand(
        &source,
        BTreeMap::from([("root.message".to_owned(), json!("hello"))]),
    )
    .expect("expansion");
    let sm::Node::Element(root) = &root_component(&expanded.model).root else {
        panic!("root must be an element")
    };
    let [sm::Node::Element(child)] = root.children.as_slice() else {
        panic!("instance must become one element")
    };
    assert_eq!(child.tag, "section");
    let [sm::Node::Text(text)] = child.children.as_slice() else {
        panic!("child text must survive")
    };
    assert_eq!(
        text.parts,
        vec![sm::Expr::Literal {
            value: json!("hello")
        }]
    );
}

#[test]
fn unproven_delegated_class_stays_an_unresolved_marker() {
    let rendered_link = json!({
        "kind":"element",
        "id":"caller@link",
        "tag":"Link",
        "module":"@tanstack/react-router",
        "props":{"to":{"kind":"literal","value":"/orgs/new"}},
        "children":[text("caller@label",vec![json!({"kind":"literal","value":"label"})])],
        "location":location(),
    });
    let create = json!({
        "kind":"createElement",
        "id":"child@rendered",
        "tag":slot_expr("child","render"),
        "renderDelegate":true,
        "props":{
            "className":{
                "kind":"opaque",
                "text":"buttonClass(className)",
                "reads":[slot_expr("child","className")]
            }
        },
        "location":location(),
    });
    let child = component(
        "child",
        create,
        vec![
            slot("child", "render", "prop"),
            slot("child", "className", "prop"),
        ],
    );
    let instance = json!({
        "kind":"instance",
        "id":"root@button",
        "component":"child",
        "props":{
            "render":{"kind":"nodeValue","node":rendered_link},
            "className":{"kind":"literal","value":"mt-2 w-fit"}
        },
        "location":location(),
    });
    let root = component("root", element("root@0", "div", vec![instance]), vec![]);
    let source = model(vec![child, root]);
    let expanded = expand(&source, BTreeMap::new()).expect("expansion");
    let sm::Node::Element(root) = &root_component(&expanded.model).root else {
        panic!("root must be an element")
    };
    let [sm::Node::Element(link)] = root.children.as_slice() else {
        panic!("delegated render must produce one element")
    };
    assert_eq!(link.tag, "Link");
    assert!(
        link.unresolved_style.iter().any(|unresolved| {
            unresolved.syntax == sm::StyleSyntax::Class
                && unresolved.text == "useRender delegated className"
        }),
        "unproven delegated class evidence must stay explicit: {link:#?}"
    );
}

#[test]
fn unknown_branch_conditions_stay_explicit_placeholders() {
    let branch = json!({
        "kind":"branch",
        "id":"root@branch",
        "on":slot_expr("root","missing"),
        "arms":[
            {"when":{"truthy":true},"children":[element("root@yes","div",Vec::new())]},
            {"when":"otherwise","children":[element("root@no","div",Vec::new())]}
        ],
        "location":location(),
    });
    let root = component("root", branch, vec![]);
    let source = model(vec![root]);
    let expanded = expand(&source, BTreeMap::new()).expect("expansion");
    assert!(matches!(
        root_component(&expanded.model).root,
        sm::Node::Placeholder(_)
    ));
    assert_eq!(expanded.report.placeholders, 1);
}

#[test]
fn lists_unroll_with_their_item_scope() {
    let list = json!({
        "kind":"list",
        "id":"root@list",
        "source":slot_expr("root","items"),
        "item":"item",
        "itemType":{"kind":"unknown"},
        "children":[text("root@item",vec![json!({"kind":"item","list":"root@list"})])],
        "location":location(),
    });
    let root = component(
        "root",
        element("root@0", "div", vec![list]),
        vec![slot("root", "items", "external")],
    );
    let source = model(vec![root]);
    let expanded = expand(
        &source,
        BTreeMap::from([("root.items".to_owned(), json!(["a", "b"]))]),
    )
    .expect("expansion");
    let sm::Node::Element(root) = &root_component(&expanded.model).root else {
        panic!("root must be an element")
    };
    let values: Vec<_> = root
        .children
        .iter()
        .filter_map(|node| match node {
            sm::Node::Text(text) => match text.parts.as_slice() {
                [sm::Expr::Literal { value }] => Some(value.clone()),
                _ => None,
            },
            _ => None,
        })
        .collect();
    assert_eq!(values, vec![json!("a"), json!("b")]);
}

#[test]
fn nested_edge_targets_expand_in_their_source_scope() {
    let list = json!({
        "kind":"list",
        "id":"child@0.1",
        "source":{"kind":"literal","value":[{"href":"/first"}]},
        "item":"item",
        "itemType":{"kind":"unknown"},
        "children":[element("child@0.1.0", "a", vec![])],
        "location":location(),
    });
    let child = component(
        "child",
        element(
            "child@0",
            "div",
            vec![element("child@0.0", "a", vec![]), list],
        ),
        vec![slot("child", "href", "prop")],
    );
    let instance = json!({
        "kind":"instance",
        "id":"root@0.0",
        "component":"child",
        "props":{"href":{"kind":"literal","value":"/docs"}},
        "location":location(),
    });
    let root = component("root", element("root@0", "div", vec![instance]), vec![]);
    let mut source = model(vec![child, root]);
    let location = || sm::Location {
        file: "src/test.tsx".into(),
        line: 1,
        column: 1,
        start: 0,
        end: 1,
    };
    source.edges = vec![
        sm::Edge {
            id: "child@0.0:link".into(),
            from: "child@0.0".into(),
            kind: sm::EdgeKind::Link,
            to: sm::EdgeTarget::Opaque {
                expr: sm::Expr::Slot {
                    slot: "child.href".into(),
                    path: vec![],
                },
            },
            address: None,
            origin: sm::Origin::Syntax,
            location: location(),
        },
        sm::Edge {
            id: "child@0.1.0:link".into(),
            from: "child@0.1.0".into(),
            kind: sm::EdgeKind::Link,
            to: sm::EdgeTarget::Opaque {
                expr: sm::Expr::Item {
                    list: "child@0.1".into(),
                    path: vec!["href".into()],
                },
            },
            address: None,
            origin: sm::Origin::Syntax,
            location: location(),
        },
    ];
    sm::validate(&source).expect("source model");

    let expanded = expand(&source, BTreeMap::new()).expect("expansion");
    let targets: Vec<_> = expanded
        .model
        .edges
        .iter()
        .map(|edge| match &edge.to {
            sm::EdgeTarget::Opaque {
                expr: sm::Expr::Literal { value },
            } => value.clone(),
            other => panic!("edge target must be expanded literally: {other:?}"),
        })
        .collect();
    assert_eq!(targets, vec![json!("/docs"), json!("/first")]);
}

#[test]
fn an_edge_keeps_its_element_when_source_ids_look_like_expanded_ids() {
    let link = "dui-expand/root/0";
    let mut source = model(vec![component(
        "root",
        element("dui-expand/root/1", "div", vec![element(link, "a", vec![])]),
        vec![],
    )]);
    source.edges = vec![sm::Edge {
        id: "link".into(),
        from: link.into(),
        kind: sm::EdgeKind::Link,
        to: sm::EdgeTarget::Route {
            route: "/docs".into(),
        },
        address: None,
        origin: sm::Origin::Syntax,
        location: sm::Location {
            file: "src/test.tsx".into(),
            line: 1,
            column: 1,
            start: 0,
            end: 1,
        },
    }];
    let expanded = expand(&source, BTreeMap::new()).expect("expansion");
    let anchor = find_element(&root_component(&expanded.model).root, "a").expect("anchor");
    assert_eq!(expanded.model.edges[0].from, anchor.id);
}

#[test]
fn instance_children_fill_an_outlet_in_their_lexical_scope() {
    let outlet = json!({
        "kind":"outlet",
        "id":"child@outlet",
        "slot":"child.children",
        "location":location(),
    });
    let child = component("child", element("child@0", "section", vec![outlet]), {
        let mut children_slot = slot("child", "children", "prop");
        children_slot["type"] = json!({"kind":"node"});
        vec![children_slot]
    });
    let instance = json!({
        "kind":"instance",
        "id":"root@instance",
        "component":"child",
        "children":[element("root@child","span",vec![
            text("root@text",vec![slot_expr("root","message")])
        ])],
        "location":location(),
    });
    let root = component(
        "root",
        element("root@0", "div", vec![instance]),
        vec![slot("root", "message", "external")],
    );
    let source = model(vec![child, root]);
    let expanded = expand(
        &source,
        BTreeMap::from([("root.message".to_owned(), json!("scoped"))]),
    )
    .expect("expansion");
    let sm::Node::Element(root) = &root_component(&expanded.model).root else {
        panic!("root must be an element")
    };
    let [sm::Node::Element(section)] = root.children.as_slice() else {
        panic!("instance must become a section")
    };
    let [sm::Node::Element(span)] = section.children.as_slice() else {
        panic!("outlet must contain the passed span")
    };
    assert_eq!(span.tag, "span");
    let [sm::Node::Text(text)] = span.children.as_slice() else {
        panic!("outlet text must survive")
    };
    assert_eq!(
        text.parts,
        vec![sm::Expr::Literal {
            value: json!("scoped")
        }]
    );
}

#[test]
fn node_value_props_keep_a_nonempty_lexical_stack_for_closed_instances() {
    let tones = json!({"kind":"object","properties":{
        "calm":{"kind":"literal","value":"text-green-500"},
        "alert":{"kind":"literal","value":"text-blue-500"},
    }});
    let class_name = registry_class(
        "cn",
        vec![
            json!({"kind":"literal","value":"inline-flex"}),
            json!({"kind":"index","object":tones,"key":slot_expr("leaf","tone")}),
            json!({"kind":"binary","operator":"&&","left":{"kind":"literal","value":false},"right":{"kind":"literal","value":"pulse"}}),
            slot_expr("leaf", "className"),
        ],
        Value::Null,
    );
    let mut leaf_element = element("leaf@0", "span", vec![]);
    leaf_element["props"] = json!({"className":class_name});
    let leaf = component(
        "leaf",
        leaf_element,
        vec![
            slot("leaf", "className", "prop"),
            slot("leaf", "tone", "prop"),
        ],
    );
    let outlet = json!({
        "kind":"outlet",
        "id":"wrapper@outlet",
        "slot":"wrapper.content",
        "location":location(),
    });
    let wrapper = component("wrapper", element("wrapper@0", "section", vec![outlet]), {
        let mut content_slot = slot("wrapper", "content", "prop");
        content_slot["type"] = json!({"kind":"node"});
        vec![content_slot]
    });
    let leaf_instance = json!({
        "kind":"instance",
        "id":"root@leaf",
        "component":"leaf",
        "props":{"tone":{"kind":"literal","value":"alert"}},
        "location":location(),
    });
    let instance = json!({
        "kind":"instance",
        "id":"root@wrapper",
        "component":"wrapper",
        "props":{"content":{"kind":"nodeValue","node":leaf_instance}},
        "location":location(),
    });
    let root = component("root", element("root@0", "div", vec![instance]), vec![]);
    let source = model(vec![leaf, wrapper, root]);
    let expanded = expand(&source, BTreeMap::new()).expect("expansion");
    let sm::Node::Element(root) = &root_component(&expanded.model).root else {
        panic!("root must be an element")
    };
    let [sm::Node::Element(wrapper)] = root.children.as_slice() else {
        panic!("wrapper instance must become one element")
    };
    let [sm::Node::Element(leaf)] = wrapper.children.as_slice() else {
        panic!("outlet must contain the leaf")
    };
    let evidence = leaf.class_evidence.as_ref().expect("class evidence");
    assert!(evidence.closed, "{evidence:#?}");
    for name in ["inline-flex", "text-blue-500"] {
        assert!(
            evidence
                .classes
                .iter()
                .any(|class| class.name == name
                    && class.presence == sm::ElementClassPresence::Present),
            "{name} must be proven present: {evidence:#?}"
        );
    }
    assert!(
        !evidence.classes.iter().any(|class| class.name == "pulse"),
        "the proven-false && input contributes no pulse class: {evidence:#?}"
    );
}

#[test]
fn recursive_instances_are_bounded_and_repeated_instances_get_unique_ids() {
    let recursive_instance = json!({
        "kind":"instance",
        "id":"child@again",
        "component":"child",
        "location":location(),
    });
    let child = component(
        "child",
        element("child@0", "div", vec![recursive_instance]),
        vec![],
    );
    let first = json!({
        "kind":"instance",
        "id":"root@first",
        "component":"child",
        "location":location(),
    });
    let second = json!({
        "kind":"instance",
        "id":"root@second",
        "component":"child",
        "location":location(),
    });
    let root = component(
        "root",
        element("root@0", "div", vec![first, second]),
        vec![],
    );
    let source = model(vec![child, root]);
    let expanded = expand(&source, BTreeMap::new()).expect("expansion validates");
    let mut ids = BTreeSet::new();
    fn collect(node: &sm::Node, ids: &mut BTreeSet<String>) {
        assert!(
            ids.insert(node.id().to_owned()),
            "duplicate id {}",
            node.id()
        );
        for child in node.children() {
            collect(child, ids);
        }
    }
    collect(&root_component(&expanded.model).root, &mut ids);
    assert!(expanded.report.placeholders >= 2);
}

#[test]
fn conditional_spreads_keep_only_values_proven_equal_in_every_arm() {
    let spread = json!({
        "kind":"conditional",
        "condition":slot_expr("root","flag"),
        "consequent":{"kind":"object","properties":{"message":{"kind":"literal","value":"same"}}},
        "alternate":{"kind":"object","properties":{"message":{"kind":"literal","value":"same"}}}
    });
    let child = component(
        "child",
        element(
            "child@0",
            "section",
            vec![text("child@1", vec![slot_expr("child", "message")])],
        ),
        vec![slot("child", "message", "prop")],
    );
    let instance = json!({
        "kind":"instance",
        "id":"root@instance",
        "component":"child",
        "propSources":[spread],
        "location":location(),
    });
    let root = component(
        "root",
        element("root@0", "div", vec![instance]),
        vec![slot("root", "flag", "external")],
    );
    let source = model(vec![child, root]);
    let expanded = expand(&source, BTreeMap::new()).expect("expansion");
    let sm::Node::Element(root) = &root_component(&expanded.model).root else {
        panic!("root must be an element")
    };
    let [sm::Node::Element(child)] = root.children.as_slice() else {
        panic!("instance must become one element")
    };
    assert!(
        child
            .children
            .iter()
            .any(|node| matches!(node, sm::Node::Text(_))),
        "the value common to both arms must remain usable"
    );
}

#[test]
fn placeholder_reasons_carry_the_unproven_source_expression_across_props() {
    let child = component(
        "child",
        text("child@0", vec![slot_expr("child", "value")]),
        vec![slot("child", "value", "prop")],
    );
    let mut remote = slot("root", "remote", "external");
    remote["source"] = json!("useRender({ defaultTagName: \"button\" })");
    let instance = json!({
        "kind":"instance",
        "id":"root@instance",
        "component":"child",
        "props":{"value":slot_expr("root","remote")},
        "location":location(),
    });
    let root = component(
        "root",
        element("root@0", "div", vec![instance]),
        vec![remote],
    );
    let source = model(vec![child, root]);
    let expanded = expand(&source, BTreeMap::new()).expect("expansion");
    let sm::Node::Element(root) = &root_component(&expanded.model).root else {
        panic!("root must be an element")
    };
    let [sm::Node::Placeholder(placeholder)] = root.children.as_slice() else {
        panic!("the unproven value must stay a placeholder")
    };
    assert!(placeholder.reason.contains("value - unproven"));
    assert!(placeholder.reason.contains("external value remote"));
    assert!(
        placeholder
            .reason
            .contains("useRender({ defaultTagName: \"button\" })")
    );
    assert_eq!(
        expanded
            .report
            .placeholders_by_reason
            .get(&placeholder.reason),
        Some(&1)
    );
}

#[test]
fn known_branch_conditions_select_the_proven_arm() {
    let branch = json!({
        "kind":"branch",
        "id":"root@branch",
        "on":slot_expr("root","enabled"),
        "arms":[
            {"when":{"truthy":true},"children":[element("root@yes","strong",Vec::new())]},
            {"when":"otherwise","children":[element("root@no","em",Vec::new())]}
        ],
        "location":location(),
    });
    let root = component("root", branch, vec![slot("root", "enabled", "external")]);
    let source = model(vec![root]);
    let expanded = expand(
        &source,
        BTreeMap::from([("root.enabled".to_owned(), json!(true))]),
    )
    .expect("expansion");
    let sm::Node::Element(root) = &root_component(&expanded.model).root else {
        panic!("the proven branch arm must become an element")
    };
    assert_eq!(root.tag, "strong");
    assert_eq!(expanded.report.expanded_branches, 1);
}

#[test]
fn unresolved_values_keep_their_envelope_but_never_their_refinement() {
    let mut target = element("root@0", "div", Vec::new());
    target["style"] = json!([
        style_declaration(
            "width",
            json!({
                "kind":"unresolved",
                "text":"var(--width)",
                "reason":"Cannot prove the winning built CSS cascade",
                "refinement":{"kind":"length","value":173,"unit":"px"},
            }),
        ),
        style_declaration(
            "height",
            json!({
                "kind":"unresolved",
                "text":"var(--height)",
                "reason":"Unsupported value",
            }),
        ),
    ]);
    target["unresolvedStyle"] = json!([{
        "syntax":"stylesheet",
        "text":"@container (width > 10px)",
        "reason":"Unsupported at-rule",
        "location":location(),
    }]);
    let root = component("root", target, vec![]);
    let source = model(vec![root]);
    let expanded = expand(&source, BTreeMap::new()).expect("expansion");
    let sm::Node::Element(root) = &root_component(&expanded.model).root else {
        panic!("root must stay an element")
    };
    assert_eq!(root.style.len(), 2);
    for declaration in &root.style {
        let sm::StyleValue::Unresolved {
            text,
            reason,
            refinement,
        } = &declaration.value
        else {
            panic!("unresolved declarations must keep the unresolved envelope")
        };
        assert!(refinement.is_none(), "{text} must not carry a refinement");
        assert!(!reason.is_empty());
    }
    assert_eq!(expanded.report.refinement_values_removed, 1);
    assert_eq!(
        expanded
            .report
            .unresolved_declarations_by_reason
            .get("Cannot prove the winning built CSS cascade"),
        Some(&1)
    );
    assert_eq!(
        expanded
            .report
            .unresolved_declarations_by_reason
            .get("Unsupported value"),
        Some(&1)
    );
    assert_eq!(
        expanded
            .report
            .unresolved_style_entries_by_reason
            .get("Unsupported at-rule"),
        Some(&1)
    );
    fn key_occurrences(value: &Value, key: &str) -> usize {
        match value {
            Value::Object(fields) => fields
                .iter()
                .map(|(name, value)| usize::from(name == key) + key_occurrences(value, key))
                .sum(),
            Value::Array(items) => items.iter().map(|item| key_occurrences(item, key)).sum(),
            _ => 0,
        }
    }
    let serialized = serde_json::to_value(&expanded.model).expect("model serializes");
    assert_eq!(key_occurrences(&serialized, "refinement"), 0);
}
