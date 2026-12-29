//! Controls of the named constructors of a class.
use super::*;

#[test]
fn a_named_constructor_makes_the_control_of_its_class() {
    let shown = |kind: &str, given: V| {
        let root = json!({"platform":"flutter","type":kind,"arguments":given,
            "location":{"file":"app","line":1,"column":1}});
        tree(root, returns("convert", json!({})))
    };
    let rows = run(vec![
        shown("material.FilledButton.tonal", json!({"child":"Go"})),
        shown("material.FilledButton", json!({"child":"Go"})),
        shown("material.ElevatedButton.icon", json!({"label":"Go"})),
        shown("material.FloatingActionButton.large", json!({"child":"+"})),
        shown(
            "cupertino.CupertinoButton.filled",
            json!({"child":"Go","sizeStyle":"CupertinoButtonSize.small"}),
        ),
        call(
            "controls.bindingFor",
            json!(["flutter", "material.TabBar.secondary"]),
        ),
    ]);
    let control = |at: usize| &value(&rows[at])["control"];
    assert_eq!(
        control(0),
        &merged(control(1).clone(), json!({"variant":"tonal"}))
    );
    assert_eq!(control(2)["variant"], "elevated");
    assert_eq!(control(3)["size"], "large");
    assert_eq!(control(4)["size"], "small");
    // A constructor that no rule knows stays open.
    assert_eq!(value(&rows[5]), &undefined());
}

#[test]
fn every_named_constructor_belongs_to_a_class_of_the_table() {
    let rules: V = serde_json::from_str(include_str!(
        "../../../../../../../rules/controls/bindings.v1.json"
    ))
    .expect("control rules");
    let mut checked = 0;
    for (platform, table) in rules["platforms"].as_object().expect("platforms") {
        let Some(constructors) = table.get("constructors") else {
            continue;
        };
        for name in constructors.as_object().expect("constructors").keys() {
            let (class, _) = name.rsplit_once('.').expect("a class and a constructor");
            assert!(table["classes"][class].is_object(), "{platform} {name}");
            checked += 1;
        }
    }
    assert!(checked > 0);
}
