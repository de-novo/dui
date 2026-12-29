use dui_native_map::{
    FactValue as F,
    content::{argument, constructors},
};
use serde_json::json;

#[test]
fn every_named_constructor_has_a_class() {
    let rules: F = serde_json::from_str(include_str!("../../../rules/controls/bindings.v1.json"))
        .expect("controls");
    for (platform, table) in rules.at("platforms").pairs() {
        let made = constructors(table);
        assert_eq!(made.len(), table.at("constructors").pairs().len());
        for (key, c) in made {
            assert!(table.at("classes").has(c.class), "{platform}/{key}");
        }
    }
}

#[test]
fn a_null_argument_overrides_a_general_rule() {
    let found = argument(&F::object([("exact", F::Null), ("any", F::Bool(true))]));
    assert_eq!(found.to_json(), json!({"exact":true,"rule":null}));
}
