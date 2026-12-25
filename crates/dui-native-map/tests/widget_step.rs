use dui_native_map::{
    FactValue as F,
    content::{Catalog, compile},
};
use serde_json::{Value, json};

fn fact(value: Value) -> F {
    serde_json::from_value(value).expect("widget input")
}

fn step(catalog: &Catalog, input: Value) -> Value {
    serde_json::to_value(catalog.step(&fact(input))).expect("tool reply")
}

#[test]
fn inherited_time_reaches_both_argument_plans_in_one_step() {
    let android = serde_json::from_str(include_str!(
        "../../../rules/input/content/android-parts.v1.json"
    ))
    .expect("Android device rules");
    let catalog = compile(&[android]).expect("content rules");
    let mut input = json!({
        "platform":"android","outer":{"locale":"de_DE"},
        "view":{"platform":"android","type":"android.widget.TextClock",
                "arguments":{"time":0,"is24HourFormat":true}}
    });
    let pending = step(&catalog, input.clone());
    let key = pending["requests"][0].as_str().expect("clock format");
    let query: Value = serde_json::from_str(key).expect("locale query");
    assert_eq!(query[1], "de-DE");
    input["answers"] = json!({key:{"text":"00:00"}});
    let reply = step(&catalog, input);
    assert_eq!(reply["environment"]["locale"], "de_DE");
    assert_eq!(
        reply["ready"][0]["node"]["arguments"],
        json!({"text":"00:00"})
    );
    assert!(reply["ready"][2].get("class").is_some());
    assert!(reply["ready"][2].get("shared").is_some());
}

#[test]
fn table_and_word_callbacks_see_the_placed_widget() {
    let rules = fact(json!({"platforms":{"android":{
        "types":{"Table":{"$rows":{}}},
        "words":{"arguments":{"Label":{"text":"today"}}}
    }}}));
    let catalog = compile(&[rules]).expect("content rules");
    for class in ["Table", "Label"] {
        let view = json!({"platform":"android","type":class,"arguments":{"title":"Team"}});
        let reply = step(
            &catalog,
            json!({"platform":"android","view":view,"outer":{"locale":"en"}}),
        );
        assert_eq!(reply["parts"]["type"], class);
        assert_eq!(reply["parts"]["environment"], json!({"locale":"en"}));
        assert_eq!(reply["parts"]["arguments"], view["arguments"]);
        assert!(reply.get("ready").is_none());
    }
}
