use dui_core::source_model as sm;
use dui_expand::{ExpandOptions, InputValues, expand_model};
use serde_json::{Value, json};

const ZERO: &str = "0000000000000000000000000000000000000000000000000000000000000000";

fn location() -> Value {
    json!({"file":"src/test.tsx","line":1,"column":1,"start":0,"end":1})
}

fn element(id: &str, tag: &str, children: Vec<Value>) -> Value {
    json!({
        "kind":"element","id":id,"tag":tag,
        "props":{},"style":[],"children":children,"location":location(),
    })
}

fn external(id: &str, tag: &str, children: Vec<Value>) -> Value {
    let mut node = element(id, tag, children);
    node["module"] = json!("boundary-package");
    node
}

fn chain_with_wrapper(include_intrinsic_wrapper: bool, effectful: bool) -> Value {
    chain_with_options(include_intrinsic_wrapper, effectful, false)
}

fn chain_with_options(
    include_intrinsic_wrapper: bool,
    effectful: bool,
    sibling_inside_boundary: bool,
) -> Value {
    let main = element(
        "main",
        "main",
        vec![json!({
            "kind":"text","id":"text","parts":[{"kind":"literal","value":"Details"}],
            "location":location(),
        })],
    );
    let div = element("div", "div", vec![main]);
    let mut gamma_children = vec![div];
    if sibling_inside_boundary {
        gamma_children.push(element("auxiliary", "span", vec![]));
    }
    let gamma = external("gamma", "Gamma", gamma_children);
    let beta = external("beta", "Beta", vec![gamma]);
    let mut alpha = external("alpha", "Alpha", vec![beta]);
    if effectful {
        alpha["props"]["data-effect"] = json!({"kind":"literal","value":"effect"});
    }
    let mut body_children = vec![alpha];
    if include_intrinsic_wrapper {
        body_children = vec![element("aside", "aside", body_children)];
    }
    let body = element("body", "body", body_children);
    element("html", "html", vec![body])
}

fn proof() -> Value {
    json!({
        "identity":"build-element-mapping",
        "app":".",
        "route":"/",
        "initialState":"default",
        "output":"dist/index.html",
        "documentSha256":ZERO,
        "build":{
            "idSha256":ZERO,
            "mappingSha256":ZERO,
            "inputs":[{"path":"src/test.tsx","sha256":ZERO}],
        },
        "parent":{"element":"body","document":"/html[1]/body[1]"},
        "child":{"element":"div","document":"/html[1]/body[1]/div[1]"},
        "sourceInstancePath":["html","body","alpha","beta","gamma","div"],
        "documentPath":["/html[1]/body[1]","/html[1]/body[1]/div[1]"],
    })
}

fn component(id: &str, root: Value) -> Value {
    json!({"id":id,"name":id,"location":location(),"root":root})
}

fn model(components: Vec<Value>, component: &str, proofs: Vec<Value>) -> sm::SourceModel {
    serde_json::from_value(json!({
        "schemaVersion":1,"extractor":{"name":"test","version":"0"},
        "files":[{"path":"src/test.tsx","language":"typescript","sha256":ZERO}],
        "screens":[{
            "id":"route:/","name":"root","route":"/","component":component,
            "origin":"syntax","location":location(),
        }],
        "components":components,
        "documentAncestry":proofs,
    }))
    .expect("test model")
}

fn single_component_model() -> sm::SourceModel {
    model(
        vec![component("root", chain_with_wrapper(false, false))],
        "root",
        vec![proof()],
    )
}

fn expand(
    source: &sm::SourceModel,
    state: Option<&str>,
    settled: bool,
) -> dui_expand::ExpandedModel {
    let mut values = InputValues::default();
    values.state = state.map(str::to_owned);
    expand_model(
        source,
        &ExpandOptions {
            component: "root".into(),
            values,
            viewport: None,
            root_font_size: None,
            settled_execution: settled,
            proven_container_inline_sizes: Default::default(),
        },
    )
    .expect("expansion")
}

fn elements<'a>(node: &'a sm::Node, out: &mut Vec<&'a sm::Element>) {
    if let sm::Node::Element(element) = node {
        out.push(element);
    }
    for child in node.children() {
        elements(child, out);
    }
}

fn all_elements(model: &sm::SourceModel) -> Vec<&sm::Element> {
    let mut out = Vec::new();
    elements(&model.components[0].root, &mut out);
    out
}

fn tags(model: &sm::SourceModel) -> Vec<&str> {
    all_elements(model)
        .into_iter()
        .map(|element| element.tag.as_str())
        .collect()
}

#[test]
fn proven_direct_edge_omits_only_inert_external_boundaries() {
    let source = single_component_model();
    let expanded = expand(&source, Some("default"), false);
    assert_eq!(expanded.report.document_ancestry_proofs_applied, 1);
    assert_eq!(tags(&expanded.model), ["html", "body", "div", "main"]);
    let div = all_elements(&expanded.model)
        .into_iter()
        .find(|element| element.tag == "div")
        .expect("div endpoint");
    assert_eq!(
        div.omitted_component_ancestors
            .iter()
            .map(|ancestor| ancestor.id.as_str())
            .collect::<Vec<_>>(),
        ["alpha", "beta", "gamma"]
    );
    assert!(
        div.omitted_component_ancestors
            .iter()
            .all(|ancestor| ancestor.module.as_deref() == Some("boundary-package")),
        "omitted boundaries keep source component identity: {:?}",
        div.omitted_component_ancestors
    );
}

#[test]
fn missing_route_state_and_settled_scope_leave_boundaries_conservative() {
    let source = single_component_model();
    for (state, settled, reason) in [
        (None, false, "state-mismatch"),
        (Some("other"), false, "state-mismatch"),
        (Some("default"), true, "settled-execution"),
    ] {
        let expanded = expand(&source, state, settled);
        assert_eq!(expanded.report.document_ancestry_proofs_applied, 0);
        assert_eq!(
            expanded.report.document_ancestry_proofs_rejected[reason], 1,
            "{reason} must be explicit"
        );
        assert!(tags(&expanded.model).contains(&"Alpha"));
    }

    let mut values = InputValues::default();
    values.state = Some("default".into());
    values.slots.insert("unrelated".into(), json!(true));
    let expanded = expand_model(
        &source,
        &ExpandOptions {
            component: "root".into(),
            values,
            viewport: None,
            root_font_size: None,
            settled_execution: false,
            proven_container_inline_sizes: Default::default(),
        },
    )
    .expect("expansion with a state value");
    assert_eq!(expanded.report.document_ancestry_proofs_applied, 0);
    assert_eq!(
        expanded.report.document_ancestry_proofs_rejected["state-values-unproven"], 1,
        "even an unrelated unbound state value is outside the narrow v1 proof"
    );
    assert!(tags(&expanded.model).contains(&"Alpha"));

    let mut stale_source = single_component_model();
    stale_source.files[0].sha256 = "1".repeat(64);
    let expanded = expand(&stale_source, Some("default"), false);
    assert_eq!(expanded.report.document_ancestry_proofs_applied, 0);
    assert_eq!(
        expanded.report.document_ancestry_proofs_rejected["stale-build-input"], 1,
        "a changed extraction input digest must invalidate the proof inside expansion too"
    );
    assert!(tags(&expanded.model).contains(&"Alpha"));

    let mut wrong_route = proof();
    wrong_route["route"] = json!("/other");
    let source = model(
        vec![component("root", chain_with_wrapper(false, false))],
        "root",
        vec![wrong_route],
    );
    let expanded = expand(&source, Some("default"), false);
    assert_eq!(expanded.report.document_ancestry_proofs_applied, 0);
    assert!(
        expanded.report.document_ancestry_proofs_rejected.is_empty(),
        "a proof for another route is outside scope rather than evidence for this one"
    );
    assert!(tags(&expanded.model).contains(&"Alpha"));
}

#[test]
fn duplicate_endpoint_occurrences_keep_the_boundary_unverified() {
    let layout = component("layout", chain_with_wrapper(false, false));
    let first = json!({
        "kind":"instance","id":"first","component":"layout","props":{},"children":[],
        "location":location(),
    });
    let second = json!({
        "kind":"instance","id":"second","component":"layout","props":{},"children":[],
        "location":location(),
    });
    let screen = component("root", element("section", "section", vec![first, second]));
    let source = model(vec![layout, screen], "root", vec![proof()]);
    let expanded = expand(&source, Some("default"), false);
    assert_eq!(expanded.report.document_ancestry_proofs_applied, 0);
    assert_eq!(
        expanded.report.document_ancestry_proofs_rejected["ambiguous-endpoint-occurrence"],
        1
    );
    assert_eq!(
        tags(&expanded.model)
            .into_iter()
            .filter(|tag| *tag == "Alpha")
            .count(),
        2
    );
}

#[test]
fn navigation_on_an_intermediate_boundary_cannot_be_omitted() {
    let mut source = single_component_model();
    source.edges.push(sm::Edge {
        id: "edge-alpha".into(),
        from: "alpha".into(),
        kind: sm::EdgeKind::Link,
        to: sm::EdgeTarget::Route {
            route: "/other".into(),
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
    });
    let expanded = expand(&source, Some("default"), false);
    assert_eq!(expanded.report.document_ancestry_proofs_applied, 0);
    assert_eq!(
        expanded.report.document_ancestry_proofs_rejected["effectful-external-boundary"], 1,
        "navigation semantics on an intermediate boundary must stay conservative"
    );
    assert!(tags(&expanded.model).contains(&"Alpha"));
}

#[test]
fn intrinsic_or_effectful_intervening_nodes_cannot_be_omitted() {
    for (effectful, reason) in [
        (false, "source-path-mismatch"),
        (true, "effectful-external-boundary"),
    ] {
        let source = model(
            vec![component("root", chain_with_wrapper(!effectful, effectful))],
            "root",
            vec![proof()],
        );
        let expanded = expand(&source, Some("default"), false);
        assert_eq!(expanded.report.document_ancestry_proofs_applied, 0);
        assert_eq!(
            expanded.report.document_ancestry_proofs_rejected[reason], 1,
            "{reason} must keep the boundary conservative"
        );
        assert!(tags(&expanded.model).contains(&"Alpha"));
    }

    let source = model(
        vec![component("root", chain_with_options(false, false, true))],
        "root",
        vec![proof()],
    );
    let expanded = expand(&source, Some("default"), false);
    assert_eq!(expanded.report.document_ancestry_proofs_applied, 0);
    assert_eq!(
        expanded.report.document_ancestry_proofs_rejected["effectful-external-boundary"], 1,
        "an unproven sibling inside the external boundary must not be re-parented by the proof"
    );
    assert!(tags(&expanded.model).contains(&"Alpha"));
    assert!(tags(&expanded.model).contains(&"span"));
}
