use dui_native_map::{
    FactValue as F,
    content::{argument, constructors, language, localize},
    flutter::resolve,
};
use serde_json::{Value as V, json};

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

#[test]
fn a_locale_keeps_the_script_when_the_region_is_unavailable() {
    let patch = language(&json!({
        "rule":{"locale":"locale","supported":"languages","delegates":"delegates"},
        "args":{"locale":"zh-Hant-HK","languages":["zh_Hans_HK","zh_Hant_TW"],"delegates":["GlobalMaterialLocalizations.delegate",{"type":"Unresolved"}]}
    }));
    assert_eq!(
        patch["environment"],
        json!({"locale":"zh_Hant_TW","isGlobal":true})
    );
    assert_eq!(patch["take"], json!(["locale", "languages"]));
}

#[test]
fn an_app_label_does_not_claim_a_language() {
    let say = |state: V| {
        localize(&json!({"action":"say","state":state,"label":"material.cancelButtonLabel"}))
            .expect("label")
    };
    let own = say(json!({"words":{"material.cancelButtonLabel":"Back"}}));
    assert_eq!(own["result"]["word"], "Back");
    assert!(own["language"].is_null());
    let de = say(json!({"locale":"de_AT"}));
    assert_eq!(de["result"]["word"], "Abbrechen");
    assert_eq!(de["language"], json!({"language":"de-AT","source":"state"}));
    assert_eq!(say(json!({}))["language"]["source"], "default");
}

#[test]
fn plural_forms_use_the_platform_category_and_language_fallback() {
    let label = |form: &str| {
        localize(&json!({"action":"count","label":"cupertino.timerPickerHourLabel","form":form}))
            .expect("hour")
    };
    assert_eq!(label("one")["result"], "hour");
    assert_eq!(label("many")["result"], "hours");
}

#[test]
fn callback_results_distinguish_null_from_unseen_code() {
    let read = |v: V| {
        let scope = serde_json::from_value(json!({
            "rule":{"by":"callback","gives":"outline"},"ids":[0],"around":[],
            "facts":[{"path":"widget.clipper","value":v}]
        }))
        .expect("clipper");
        resolve(&scope).map(|c| json!(c)["gives"].clone())
    };
    assert!(read(json!("code")).is_err());
    assert_eq!(read(V::Null).expect("no callback"), json!([]));
    assert_eq!(
        read(json!({"result":null})).expect("no clip"),
        json!([{"path":"outline","value":null}])
    );
}
