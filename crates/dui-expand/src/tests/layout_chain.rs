//! Layout chains around a screen.

use super::support::{component, element, find_element, location, model, text};
use crate::expand_model;
use crate::options::{ExpandOptions, InputValues};
use serde_json::json;

#[test]
fn screen_layout_chain_composes_layouts_wrappers_and_validates() {
    let outlet_el = json!({
        "kind": "element",
        "id": "root-layout@outlet",
        "tag": "RouteSlot",
        "role": "routeOutlet",
        "roleProvenance": {
            "origin": "syntax",
            "rule": "neutral-router-outlet",
            "module": "neutral-router",
            "symbol": "RouteSlot"
        },
        "module": "neutral-router",
        "location": location(),
    });
    let root_layout = component(
        "src/layouts/RootLayout.tsx#RootLayout",
        element(
            "root-layout@0",
            "div",
            vec![
                element(
                    "root-layout@header",
                    "header",
                    vec![text(
                        "root-layout@title",
                        vec![json!({"kind":"literal","value":"App"})],
                    )],
                ),
                outlet_el,
            ],
        ),
        vec![],
    );
    let guard = component(
        "src/components/Guard.tsx#Guard",
        json!({
            "kind": "branch",
            "id": "guard@branch",
            "on": {"kind": "slot", "slot": "src/components/Guard.tsx#Guard.signedIn"},
            "arms": [
                {
                    "when": {"truthy": false},
                    "children": [element("guard@denied", "aside", vec![text("guard@denied-text", vec![json!({"kind":"literal","value":"Denied"})])])]
                },
                {
                    "when": "otherwise",
                    "children": [element(
                        "guard@wrap",
                        "article",
                        vec![json!({
                            "kind": "outlet",
                            "id": "guard@children",
                            "slot": "src/components/Guard.tsx#Guard.children",
                            "location": location(),
                        })],
                    )]
                }
            ],
            "location": location(),
        }),
        vec![
            json!({
                "id": "src/components/Guard.tsx#Guard.children",
                "name": "children",
                "kind": "prop",
                "type": {"kind": "node"},
                "origin": "syntax",
                "location": location(),
            }),
            json!({
                "id": "src/components/Guard.tsx#Guard.signedIn",
                "name": "signedIn",
                "kind": "local",
                "type": {"kind": "boolean"},
                "initial": {"kind": "literal", "value": true},
                "origin": "syntax",
                "location": location(),
            }),
        ],
    );
    let nested_layout = component(
        "src/layouts/NestedLayout.tsx#NestedLayout",
        element(
            "nested@0",
            "main",
            vec![
                element(
                    "nested@nav",
                    "nav",
                    vec![text(
                        "nested@nav-text",
                        vec![json!({"kind":"literal","value":"Sub"})],
                    )],
                ),
                json!({
                    "kind": "element",
                    "id": "nested@outlet",
                    "tag": "ChildView",
                    "role": "routeOutlet",
                    "roleProvenance": {
                        "origin": "compiler",
                        "rule": "neutral-router-outlet",
                        "module": "neutral-router",
                        "symbol": "ChildView"
                    },
                    "module": "neutral-router",
                    "location": location(),
                }),
            ],
        ),
        vec![],
    );
    let leaf = component(
        "src/pages/ReportPage.tsx#ReportPage",
        element(
            "leaf@0",
            "section",
            vec![element(
                "leaf@h1",
                "h1",
                vec![text(
                    "leaf@title",
                    vec![json!({"kind":"literal","value":"Analytics"})],
                )],
            )],
        ),
        vec![],
    );
    let mut source = model(vec![root_layout, guard, nested_layout, leaf]);
    source.screens = serde_json::from_value(json!([{
        "id": "route:/workspace/reports/analytics",
        "name": "ReportPage",
        "route": "/workspace/reports/analytics",
        "component": "src/pages/ReportPage.tsx#ReportPage",
        "layoutChain": [
            "src/layouts/RootLayout.tsx#RootLayout",
            "src/components/Guard.tsx#Guard",
            "src/layouts/NestedLayout.tsx#NestedLayout",
            "src/components/Guard.tsx#Guard"
        ],
        "origin": "syntax",
        "location": location(),
    }]))
    .expect("screen");

    let expanded = expand_model(
        &source,
        &ExpandOptions {
            component: "src/pages/ReportPage.tsx#ReportPage".into(),
            values: InputValues::default(),
            viewport: None,
            root_font_size: None,
            settled_execution: false,
            proven_container_inline_sizes: Default::default(),
        },
    )
    .expect("layout chain expansion must succeed and validate");

    assert!(dui_core::source_model::validate(&expanded.model).is_ok());
    assert_eq!(expanded.model.components.len(), 1);
    assert_eq!(expanded.model.screens.len(), 1);
    assert!(expanded.model.screens[0].layout_chain.is_empty());
    assert_eq!(expanded.report.placeholders, 0);

    let root = &expanded.model.components[0].root;
    assert!(
        find_element(root, "header").is_some(),
        "RootLayout header missing"
    );
    assert!(
        find_element(root, "main").is_some(),
        "NestedLayout main missing"
    );
    assert!(
        find_element(root, "nav").is_some(),
        "NestedLayout nav missing"
    );
    assert!(
        find_element(root, "section").is_some(),
        "Leaf section missing"
    );
    assert!(find_element(root, "h1").is_some(), "Leaf heading missing");
    assert!(
        find_element(root, "RouteSlot").is_none() && find_element(root, "ChildView").is_none(),
        "marked routeOutlet elements must be replaced during composition"
    );
}

#[test]
fn screen_layout_chain_missing_outlet_degrades_to_unresolved() {
    let button = component(
        "src/components/ActionButton.tsx#ActionButton",
        json!({
            "kind": "branch",
            "id": "btn@branch",
            "on": {"kind": "slot", "slot": "src/components/ActionButton.tsx#ActionButton.disabled"},
            "arms": [
                {
                    "when": {"truthy": true},
                    "children": [element("btn@disabled", "span", vec![])]
                },
                {
                    "when": "otherwise",
                    "children": [element(
                        "btn@el",
                        "button",
                        vec![json!({
                            "kind": "outlet",
                            "id": "btn@children",
                            "slot": "src/components/ActionButton.tsx#ActionButton.children",
                            "location": location(),
                        })],
                    )]
                }
            ],
            "location": location(),
        }),
        vec![
            json!({
                "id": "src/components/ActionButton.tsx#ActionButton.children",
                "name": "children",
                "kind": "prop",
                "type": {"kind": "node"},
                "origin": "syntax",
                "location": location(),
            }),
            json!({
                "id": "src/components/ActionButton.tsx#ActionButton.disabled",
                "name": "disabled",
                "kind": "prop",
                "type": {"kind": "boolean"},
                "initial": {"kind": "literal", "value": true},
                "origin": "syntax",
                "location": location(),
            }),
        ],
    );
    let broken_layout = component(
        "src/layouts/BrokenLayout.tsx#BrokenLayout",
        element(
            "broken@0",
            "div",
            vec![
                element("broken@header", "header", vec![]),
                json!({
                    "kind": "instance",
                    "id": "broken@btn",
                    "component": "src/components/ActionButton.tsx#ActionButton",
                    "props": {"disabled": {"kind": "literal", "value": true}},
                    "children": [text("broken@btn-label", vec![json!({"kind":"literal","value":"Save"})])],
                    "location": location(),
                }),
            ],
        ),
        vec![],
    );
    let leaf = component(
        "src/pages/DetailPage.tsx#DetailPage",
        element("detail@0", "section", vec![]),
        vec![],
    );
    let mut source = model(vec![button, broken_layout, leaf]);
    source.screens = serde_json::from_value(json!([{
        "id": "route:/detail",
        "name": "DetailPage",
        "route": "/detail",
        "component": "src/pages/DetailPage.tsx#DetailPage",
        "layoutChain": ["src/layouts/BrokenLayout.tsx#BrokenLayout"],
        "origin": "syntax",
        "location": location(),
    }]))
    .expect("screen");

    let expanded = expand_model(
        &source,
        &ExpandOptions {
            component: "src/pages/DetailPage.tsx#DetailPage".into(),
            values: InputValues::default(),
            viewport: None,
            root_font_size: None,
            settled_execution: false,
            proven_container_inline_sizes: Default::default(),
        },
    )
    .expect("missing outlet must degrade to unresolved and validate");

    assert!(dui_core::source_model::validate(&expanded.model).is_ok());
    assert_eq!(expanded.report.placeholders, 1);
    assert!(
        expanded
            .report
            .placeholders_by_reason
            .keys()
            .any(|reason| reason.contains("missing route outlet")),
        "expected missing route outlet placeholder, got {:?}",
        expanded.report.placeholders_by_reason
    );
    let root = &expanded.model.components[0].root;
    assert!(
        find_element(root, "section").is_none(),
        "leaf must not be guessed into an unrelated position when outlet is missing"
    );
}

#[test]
fn screen_layout_chain_guard_short_circuit_renders_guard_without_missing_outlet() {
    let guard = component(
        "src/components/AuthGuard.tsx#AuthGuard",
        json!({
            "kind": "branch",
            "id": "auth@branch",
            "on": {"kind": "slot", "slot": "src/components/AuthGuard.tsx#AuthGuard.signedIn"},
            "arms": [
                {
                    "when": {"truthy": false},
                    "children": [element("auth@blocked", "aside", vec![text("auth@txt", vec![json!({"kind":"literal","value":"Restricted"})])])]
                },
                {
                    "when": "otherwise",
                    "children": [element(
                        "auth@pass",
                        "div",
                        vec![json!({
                            "kind": "outlet",
                            "id": "auth@children",
                            "slot": "src/components/AuthGuard.tsx#AuthGuard.children",
                            "location": location(),
                        })],
                    )]
                }
            ],
            "location": location(),
        }),
        vec![
            json!({
                "id": "src/components/AuthGuard.tsx#AuthGuard.children",
                "name": "children",
                "kind": "prop",
                "type": {"kind": "node"},
                "origin": "syntax",
                "location": location(),
            }),
            json!({
                "id": "src/components/AuthGuard.tsx#AuthGuard.signedIn",
                "name": "signedIn",
                "kind": "local",
                "type": {"kind": "boolean"},
                "initial": {"kind": "literal", "value": false},
                "origin": "syntax",
                "location": location(),
            }),
        ],
    );
    let leaf = component(
        "src/pages/PrivatePage.tsx#PrivatePage",
        element("priv@0", "section", vec![]),
        vec![],
    );
    let mut source = model(vec![guard, leaf]);
    source.screens = serde_json::from_value(json!([{
        "id": "route:/private",
        "name": "PrivatePage",
        "route": "/private",
        "component": "src/pages/PrivatePage.tsx#PrivatePage",
        "layoutChain": ["src/components/AuthGuard.tsx#AuthGuard"],
        "origin": "syntax",
        "location": location(),
    }]))
    .expect("screen");

    let expanded = expand_model(
        &source,
        &ExpandOptions {
            component: "src/pages/PrivatePage.tsx#PrivatePage".into(),
            values: InputValues::default(),
            viewport: None,
            root_font_size: None,
            settled_execution: false,
            proven_container_inline_sizes: Default::default(),
        },
    )
    .expect("guard short-circuit must succeed");

    assert!(dui_core::source_model::validate(&expanded.model).is_ok());
    assert_eq!(expanded.report.placeholders, 0);
    let root = &expanded.model.components[0].root;
    assert!(find_element(root, "aside").is_some());
    assert!(find_element(root, "section").is_none());
}

#[test]
fn screen_layout_chain_unmarked_outlet_name_is_not_composed() {
    let layout = component(
        "src/layouts/UnmarkedLayout.tsx#UnmarkedLayout",
        element(
            "unmarked@0",
            "div",
            vec![
                element("unmarked@header", "header", vec![]),
                json!({
                    "kind": "element",
                    "id": "unmarked@outlet",
                    "tag": "Outlet",
                    "module": "react-router",
                    "location": location(),
                }),
            ],
        ),
        vec![],
    );
    let leaf = component(
        "src/pages/LeafPage.tsx#LeafPage",
        element("leaf@0", "section", vec![]),
        vec![],
    );
    let mut source = model(vec![layout, leaf]);
    source.screens = serde_json::from_value(json!([{
        "id": "route:/unmarked",
        "name": "LeafPage",
        "route": "/unmarked",
        "component": "src/pages/LeafPage.tsx#LeafPage",
        "layoutChain": ["src/layouts/UnmarkedLayout.tsx#UnmarkedLayout"],
        "origin": "syntax",
        "location": location(),
    }]))
    .expect("screen");

    let expanded = expand_model(
        &source,
        &ExpandOptions {
            component: "src/pages/LeafPage.tsx#LeafPage".into(),
            values: InputValues::default(),
            viewport: None,
            root_font_size: None,
            settled_execution: false,
            proven_container_inline_sizes: Default::default(),
        },
    )
    .expect("unmarked layout must degrade cleanly and validate");

    assert!(dui_core::source_model::validate(&expanded.model).is_ok());
    assert_eq!(expanded.report.placeholders, 1);
    assert!(
        expanded
            .report
            .placeholders_by_reason
            .keys()
            .any(|reason| reason.contains("missing route outlet")),
        "expected missing route outlet placeholder, got {:?}",
        expanded.report.placeholders_by_reason
    );
    let root = &expanded.model.components[0].root;
    assert!(
        find_element(root, "Outlet").is_some(),
        "unmarked element named Outlet must stay a normal element"
    );
    assert!(
        find_element(root, "section").is_none(),
        "leaf must not be composed into an unmarked element"
    );
}
