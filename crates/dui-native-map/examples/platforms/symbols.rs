//! The effects of symbols, against what UIKit shows of the whole symbol or of each of its layers:
//! scripts/platforms/uikit-motion.mjs records these in fixtures/native-motion/uikit-symbols.json.
use super::symbol_looks::{Began, symbol_differences};
use super::*;

fn gaps() -> &'static V {
    &read("rules/input/motion.v1.json")["gaps"]
}
fn rows() -> &'static V {
    &read("fixtures/native-motion/uikit-symbols.json")["rows"]
}
fn from() -> V {
    json!({"syntax": "call", "text": "sample", "location": {"file": "a", "line": 1, "column": 1, "start": 0, "end": 6}})
}
fn convert(fact: impl Js) -> V {
    let fact = json!(fact);
    convert_motion(
        json!([with(
            json!({"from": from(), "platform": "iOS", "motion": "symbol"}),
            fact.clone()
        )]),
        json!({"target": "symbol"}),
    )
}
#[test]
fn symbols_look_as_uikit_shows_them() {
    for row in list(rows()) {
        let made3 = convert(&row["facts"][0]);
        check(&made3["unresolved"], &json!([]), word(&row["name"]));
        check(
            &json!(symbol_differences(
                row,
                &made3["animations"],
                &Began::of(row),
                None
            )),
            &json!([]),
            word(&row["name"]),
        );
    }
}

fn reason_for(fact: impl Js) -> V {
    let made4 = convert(&fact);
    same!(made4["animations"], []);
    made4["unresolved"][0]["reason"].clone()
}
#[test]
fn what_only_the_symbol_or_the_application_knows_is_a_gap() {
    same!(
        reason_for(json!({"effect": "wiggle"})),
        format!("{}: wiggle", say(&gaps()["symbolWay"]))
    );
    same!(
        reason_for(json!({"effect": "variableColor"})),
        format!("{}: variableColor", say(&gaps()["symbolLayers"]))
    );
    same!(
        reason_for(json!({"effect": "variableColor.iterative", "layers": ["a", "b"]})),
        gaps()["symbolCount"]
    );
    same!(
        reason_for(json!({"effect": "rotate.byLayer", "layers": ["a", "b"]})),
        format!("{}: rotate", say(&gaps()["symbolGroups"]))
    );
    same!(
        reason_for(json!({"effect": "drawOn"})),
        format!("{}: drawOn", say(&gaps()["symbolDraw"]))
    );
    same!(
        reason_for(json!({"effect": "replace.magic"})),
        format!("{}: magic", say(&gaps()["symbolMagic"]))
    );
}

#[test]
fn a_symbol_comes_and_goes_with_the_automatic_effect() {
    for row5 in list(&json!([["enter", "appear"], ["exit", "disappear"]])) {
        let made6 = convert(json!({"effect": "automatic", "phase": row5[0]}));
        same!(made6["animations"][0]["trigger"], {"kind": "presence", "phase": row5[0]});
        same!(
            made6["animations"][0]["tracks"],
            convert(json!({"effect": row5[1]}))["animations"][0]["tracks"]
        );
    }
}

#[test]
fn a_symbol_whose_effect_ends_runs_its_round_to_the_end() {
    same!(convert(json!({"effect": "pulse", "removed": true})), {"animations": [], "parts": [], "unresolved": []});
}
