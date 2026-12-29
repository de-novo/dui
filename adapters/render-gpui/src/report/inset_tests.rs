use super::*;
use crate::test_support::env;
use dui_core::source_model::{LengthExpressionNode as Expr, LengthUnit, StyleProperty as P};
use serde_json::json;
use std::sync::Arc;

fn expression() -> Expr {
    Expr::Dimension {
        value: 25.0,
        unit: LengthUnit::Percent,
    }
}

fn tree() -> dui_layout::BoxTree {
    serde_json::from_value(json!({
        "component":"case","viewport":{"width":env().width,"height":env().height},
        "root":{"id":"target","kind":"element","x":10,"y":20,"width":40,"height":32}
    }))
    .expect("layout")
}

fn unresolved(
    property: &str,
    expr: Value,
    tree: &dui_layout::BoxTree,
    proof: &dui_layout::ResolvedInsets,
) -> bool {
    let node = json!({"id":"target","kind":"element","tag":"div","style":[
        {"property":property,"value":{"kind":"lengthExpression","expression":expr}}
    ]});
    let mut report = RenderReport::default();
    let env = env();
    let insets = resolved_insets(Some((tree, proof)), &env);
    finish(collect_report_node(
        false,
        &node,
        &BTreeMap::new(),
        &BTreeMap::new(),
        &env,
        &mut report,
        &insets,
    ));
    report
        .unresolved
        .iter()
        .any(|item| item.property == property)
}

#[test]
fn resolved_insets_require_the_same_box_axis_viewport_and_expression() {
    let mut tree = tree();
    let proof = BTreeMap::from([(
        "target".to_owned(),
        Arc::new(BTreeMap::from([(P::Right, expression())])),
    )]);
    let stated = json!(expression());
    let check = |tree: &dui_layout::BoxTree| unresolved("right", stated.clone(), tree, &proof);
    assert!(!check(&tree));
    assert!(unresolved("right", stated.clone(), &tree, &BTreeMap::new()));
    assert!(unresolved("left", stated.clone(), &tree, &proof));
    assert!(unresolved("width", stated.clone(), &tree, &proof));
    assert!(!unresolved(
        "borderTopLeftRadius",
        stated.clone(),
        &tree,
        &proof
    ));
    for wrong in [
        json!({"kind":"dimension","unit":"percent","value":27}),
        json!({"kind":"dimension","unit":"bogus","value":25}),
        json!({"kind":"dimension","unit":"percent","value":"NaN"}),
        json!({"kind":"dimension","unit":"dp","value":1e300}),
        json!({"kind":"sum","terms":"broken"}),
        Value::Null,
    ] {
        assert!(unresolved("right", wrong.clone(), &tree, &proof), "{wrong}");
    }
    tree.viewport.width += 1.0;
    assert!(check(&tree));
    tree.viewport.width -= 1.0;
    tree.root.id = "another".into();
    assert!(check(&tree));
    tree.root.id = "target".into();
    tree.root.height = f64::NAN;
    assert!(check(&tree));
}
