//! The tint argument sets the color. Its owner independently selects the
//! SDK mode, so an unknown class may leave just that second write missing.
use dui_native_map::{
    FactUnit, FactValue as F, converter,
    foundation::{
        reason::Reason,
        register::{Converted, KindContext},
        rules::Rule,
    },
    inputs::declarations::Action,
    resolution,
};
use serde_json::{Value, json};

const TINT: &str = "Android/R.attr.tint";

fn write(index: u8, owner: Value) -> Option<F> {
    let input = json!({"input":TINT,"index":index,"owner":owner,"value":[0,1,254,255]});
    Action::Write.read(&serde_json::from_value(input).expect("request"))
}

#[test]
fn only_the_declared_class_selects_a_default_and_only_for_its_own_write() {
    let db = converter().expect("converter");
    let writes = db
        .rules
        .rule(TINT)
        .expect("tint")
        .writes
        .as_ref()
        .expect("writes");
    let rule: Rule = serde_json::from_value(writes[1].to_json()).expect("mode");
    let context = KindContext {
        platform: "Android",
        rule: &rule,
        unit: &FactUnit::None,
    };
    let misleading = F::Text("vector".into());
    assert!(
        db.register
            .convert_value("owner", Some(&misleading), &context)
            .is_none()
    );
    let convert = |owner| {
        db.register
            .convert_declaration(Some(&misleading), owner, &context)
    };
    for (class, mode) in [
        ("ImageView", "source-atop"),
        ("ImageButton", "source-atop"),
        ("vector", "source-in"),
        ("bitmap", "source-in"),
        ("nine-patch", "source-in"),
        ("shape", "source-in"),
    ] {
        let Some(Converted::Value(value)) = convert(Some(class)) else {
            panic!("missing mode for {class}")
        };
        let expected = json!({"kind":"keyword","value":mode});
        assert_eq!(serde_json::to_value(value).expect("mode"), expected);
        let result = write(1, json!(class)).expect("selected");
        assert_eq!(
            result.at("style").to_json(),
            json!({"property":"contentTintMode","value":expected})
        );
        assert_eq!(result.at("precedence").number(), Some(0.));
    }
    for owner in [None, Some(""), Some("imageview"), Some("unlisted")] {
        assert!(matches!(
            convert(owner),
            Some(Converted::Unconverted(Reason::NotConvertedHere(_)))
        ));
        assert!(write(1, json!(owner)).is_none());
    }
    for owner in [
        Value::Null,
        json!(false),
        json!(["ImageView"]),
        json!({"name":"vector"}),
    ] {
        assert!(write(1, owner.clone()).is_none());
        let color = write(0, owner).expect("separate color");
        assert_eq!(
            color.at("style").to_json(),
            json!({"property":"contentTintColor","value":{"kind":"color","value":"#0001feff"}})
        );
    }
}

#[test]
fn the_compound_plan_passes_only_the_owner_or_keeps_the_mode_gap() {
    let db = converter().expect("converter");
    let mode = &db
        .rules
        .rule(TINT)
        .expect("tint")
        .writes
        .as_ref()
        .expect("writes")[1];
    let mut request = F::object([
        ("write", mode.clone()),
        ("value", F::Text("ImageView".into())),
    ]);
    let decision = |request: &F| {
        resolution::Action::Decision
            .read(request)
            .expect("decision")
    };
    let missing = decision(&request);
    assert_eq!(missing.at("effective"), &F::Bool(true));
    assert!(
        missing
            .string("missing")
            .expect("reason")
            .contains("owning view class")
    );
    request.put("owner", F::Text("vector".into()));
    let plan = decision(&request);
    assert_eq!(
        plan.to_json(),
        json!({"status":"convert","observation":{"owner":"vector"}})
    );
    let mut bound = plan.at("observation").clone();
    bound.put("input", F::Text(TINT.into()));
    bound.put("index", F::numeric(1.));
    assert_eq!(
        Action::Write
            .read(&bound)
            .expect("mode")
            .at("style")
            .at("value")
            .string("value"),
        Some("source-in")
    );
}

#[test]
fn an_unlisted_destination_or_unknown_keyword_cannot_escape_as_text() {
    let db = converter().expect("native readers");
    for (property, meaning) in [
        (Value::Null, "source-in"),
        (json!("unknownProperty"), "source-in"),
        (json!("contentTintMode"), "sourceFromInput"),
    ] {
        let rule: Rule = serde_json::from_value(json!({
            "kind":"owner", "property":property, "owners":{"vector":meaning},
            "values":{"vector":"source-atop"}
        }))
        .expect("selector");
        let context = KindContext {
            platform: "Android",
            unit: &FactUnit::None,
            rule: &rule,
        };
        let input = F::Text("vector".into());
        assert!(
            db.register
                .convert_value("owner", Some(&input), &context)
                .is_none()
        );
        assert!(matches!(
            db.register
                .convert_declaration(Some(&input), Some("vector"), &context),
            Some(Converted::Unconverted(_))
        ));
    }
}
