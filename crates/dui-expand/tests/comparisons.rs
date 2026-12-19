use dui_core::source_model as sm;
use dui_expand::{ExpandOptions, InputValues, expand_model};
use serde_json::{Value, json};

const APP: &str = "src/App.tsx#App";
const CHILD: &str = "src/App.tsx#Child";

fn loc() -> Value {
    json!({"file":"src/App.tsx","line":1,"column":1,"start":0,"end":1})
}
fn slot(name: &str, optional: bool) -> Value {
    json!({"id":format!("{CHILD}.{name}"),"name":name,"kind":"prop","type":{"kind":"node"},"optional":optional,"origin":"syntax","location":loc()})
}
fn text(id: &str, value: &str) -> Value {
    json!({"kind":"text","id":id,"parts":[{"kind":"literal","value":value}],"location":loc()})
}
fn branch(on: Value, yes: Value) -> Value {
    json!({"kind":"branch","id":"b","on":on,"arms":[{"when":{"truthy":true},"children":[yes]},{"when":"otherwise","children":[{"kind":"text","id":"no","parts":[{"kind":"literal","value":"no"}],"location":loc()}]}],"location":loc()})
}
fn component(id: &str, root: Value, slots: Vec<Value>) -> Value {
    json!({"id":id,"name":id.rsplit('#').next().unwrap(),"location":loc(),"slots":slots,"root":root})
}
fn model(app_root: Value, child_root: Value, child_slots: Vec<Value>) -> sm::SourceModel {
    serde_json::from_value(json!({
        "schemaVersion":1,
        "extractor":{"name":"test","version":"0"},
        "files":[{"path":"src/App.tsx","language":"typescript","sha256":"0000000000000000000000000000000000000000000000000000000000000000","imports":[]}],
        "components":[component(APP, app_root, vec![]), component(CHILD, child_root, child_slots)]
    })).expect("valid model")
}
fn instance(props: Value, prop_sources: Vec<Value>) -> Value {
    json!({"kind":"instance","id":"i","component":CHILD,"props":props,"propSources":prop_sources,"children":[],"location":loc()})
}
fn expand(model: &sm::SourceModel) -> dui_expand::ExpandedModel {
    expand_model(
        model,
        &ExpandOptions {
            component: APP.into(),
            values: InputValues::default(),
            viewport: None,
            root_font_size: None,
            settled_execution: false,
            proven_container_inline_sizes: Default::default(),
        },
    )
    .expect("expand")
}
fn cmp_slot(slot_name: &str, op: &str, right: Value) -> Value {
    json!({"kind":"binary","operator":op,"left":{"kind":"slot","slot":format!("{CHILD}.{slot_name}")},"right":right})
}
fn cmp(op: &str, right: Value) -> Value {
    cmp_slot("x", op, right)
}
fn expanded_json(model: &dui_expand::ExpandedModel) -> String {
    serde_json::to_string(&model.model.components[0].root).expect("json")
}
fn node_value() -> Value {
    json!({"kind":"nodeValue","node":{"kind":"element","id":"n","tag":"span","location":loc()}})
}
fn case_model(x: Option<Value>, optional: bool, on: Value) -> sm::SourceModel {
    let props = x.map(|x| json!({"x":x})).unwrap_or_else(|| json!({}));
    model(
        instance(props, vec![]),
        branch(on, text("t", "yes")),
        vec![slot("x", optional)],
    )
}

#[test]
fn node_values_omitted_props_null_and_unknowns_compare_exactly() {
    let undefined = json!({"kind":"undefined"});
    let null = json!({"kind":"literal","value":null});
    for (op, right, expected) in [
        ("!==", undefined.clone(), true),
        ("===", undefined.clone(), false),
        ("!=", null.clone(), true),
        ("==", null.clone(), false),
        ("!==", null.clone(), true),
        ("===", null.clone(), false),
    ] {
        let expanded = expand(&case_model(Some(node_value()), true, cmp(op, right)));
        assert_eq!(expanded.report.placeholders, 0, "{op} node");
        assert_eq!(
            expanded_json(&expanded).contains("\"yes\""),
            expected,
            "{op} node"
        );
    }
    for (op, right, expected) in [
        ("!==", undefined.clone(), false),
        ("===", undefined.clone(), true),
        ("!=", null.clone(), false),
        ("==", null.clone(), true),
    ] {
        let expanded = expand(&case_model(None, true, cmp(op, right)));
        assert_eq!(expanded.report.placeholders, 0, "{op} omitted");
        assert_eq!(
            expanded_json(&expanded).contains("\"yes\""),
            expected,
            "{op} omitted"
        );
    }
    let unknown = expand(&case_model(None, false, cmp("!==", undefined)));
    assert_eq!(unknown.report.placeholders, 1, "unknown stays unresolved");
}

#[test]
fn unknown_conditional_spread_keeps_keys_outside_its_arms_independent() {
    let outside = json!({"kind":"object","properties":{"outside":{"kind":"literal","value":true}}});
    let spread = json!({"kind":"conditional","condition":{"kind":"opaque","text":"cond"},"consequent":{"kind":"object","properties":{"inside":{"kind":"literal","value":true}}},"alternate":{"kind":"object","properties":{}}});
    let outside_branch = branch(
        cmp_slot("outside", "!==", json!({"kind":"undefined"})),
        text("outside", "outside"),
    );
    let mut inside_branch = branch(
        json!({"kind":"binary","operator":"!==","left":{"kind":"slot","slot":format!("{CHILD}.inside")},"right":{"kind":"undefined"}}),
        text("inside", "inside"),
    );
    inside_branch["id"] = json!("inside-branch");
    let child_root = json!({"kind":"fragment","id":"f","children":[outside_branch,inside_branch],"location":loc()});
    let slots = vec![slot("outside", true), slot("inside", true)];
    let model = model(
        instance(json!({}), vec![outside, spread]),
        child_root,
        slots,
    );
    let expanded = expand(&model);
    assert_eq!(
        expanded.report.placeholders, 1,
        "only the key inside the uncertain arm is unresolved: {:#?}",
        expanded.report.placeholders_by_reason
    );
    let serialized = expanded_json(&expanded);
    assert!(serialized.contains("outside"), "{serialized}");
    assert!(
        !serialized.contains("\"inside\":"),
        "the uncertain arm key must not become object data: {serialized}"
    );
}

fn rest_slot() -> Value {
    json!({"id":format!("{CHILD}....rest"),"name":"...rest","kind":"prop","type":{"kind":"unknown"},"optional":true,"origin":"syntax","location":loc()})
}

fn rest_spread_case(slots: Vec<Value>, class_first: bool) -> sm::SourceModel {
    let rest = json!({"kind":"slot","slot":format!("{CHILD}....rest"),"path":[]});
    let explicit =
        json!({"kind":"object","properties":{"className":{"kind":"literal","value":"internal"}}});
    let prop_sources = if class_first {
        vec![explicit, rest]
    } else {
        vec![rest, explicit]
    };
    let child_root = json!({
        "kind":"element","id":"button@0","tag":"button","props":{},"propSources":prop_sources,
        "style":[],"children":[],"location":loc(),
    });
    let open_input = json!({"kind":"opaque","text":"input props","reads":[]});
    model(instance(json!({}), vec![open_input]), child_root, slots)
}

fn expanded_child(model: &sm::SourceModel) -> sm::Element {
    let expanded = expand(model);
    let sm::Node::Element(child) = &expanded.model.components[0].root else {
        panic!("child root: {:#?}", expanded.model.components[0].root)
    };
    child.clone()
}

#[test]
fn object_rest_spread_excludes_destructured_class_name_in_key_order() {
    let slots = vec![slot("className", true), rest_slot()];
    let child = expanded_child(&rest_spread_case(slots, true));
    let evidence = child.class_evidence.expect("class evidence");
    assert!(
        evidence.closed,
        "the rest object cannot carry className, so a preceding explicit class stays closed: {evidence:#?}"
    );
    assert!(
        evidence
            .classes
            .iter()
            .any(|fact| fact.name == "internal"
                && fact.presence == sm::ElementClassPresence::Present),
        "{evidence:#?}"
    );
}

#[test]
fn unconstrained_object_spread_still_opens_the_class_set() {
    let child = expanded_child(&rest_spread_case(vec![rest_slot()], true));
    let evidence = child.class_evidence.expect("class evidence");
    assert!(
        !evidence.closed,
        "without a className binding the open rest object may override className: {evidence:#?}"
    );
}

#[test]
fn later_explicit_class_key_closes_an_earlier_open_spread() {
    let child = expanded_child(&rest_spread_case(vec![rest_slot()], false));
    let evidence = child.class_evidence.expect("class evidence");
    assert!(
        evidence.closed,
        "JavaScript object key order lets the later explicit key override the spread: {evidence:#?}"
    );
}
