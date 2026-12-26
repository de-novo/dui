//! Android 37.2, framework res/values/attrs.xml (layoutlib-resources 17.1.1).
//! The part backgrounds declare format="color", or "reference|color" for
//! textColorHighlight. A reference cannot add a drawable's geometry.
use dui_native_map::{
    Converter, FactUnit, FactValue, converter,
    foundation::register::{Converted, KindContext},
    inputs::INPUTS,
};
use serde_json::{Value, json};

const BACKGROUNDS: &[(&str, &str)] = &[
    ("amPmBackgroundColor", "amPm"),
    ("backgroundDimColor", "scrim"),
    ("dayOfWeekBackground", "dayOfWeek"),
    ("effectColor", "ripple"),
    ("focusedSearchResultHighlightColor", "searchResult"),
    ("navigationBarColor", "navigationBar"),
    ("numbersBackgroundColor", "numbers"),
    ("numbersSelectorColor", "numbers/selector"),
    ("searchResultHighlightColor", "searchResult"),
    ("statusBarColor", "statusBar"),
    ("textColorHighlight", "selectedText"),
    ("windowSplashScreenBackground", "splashScreen"),
    ("windowSplashScreenIconBackgroundColor", "splashScreen/icon"),
    ("yearListSelectorColor", "yearList/selector"),
];

fn placed(attr: &str, value: Value, theme: &FactValue) -> Vec<FactValue> {
    let db = INPUTS.as_ref().expect("native inputs");
    let fact = serde_json::from_value(json!({
        "platform":"Android", "path":format!("R.attr.{attr}"), "value":value,
        "from":{"text":attr}
    }))
    .expect("recorded attribute");
    db.expand(&db.resolve(&[fact], theme))
}

fn background(map: &Converter, fact: &FactValue) -> Converted {
    let input = format!("Android/{}", fact.string("path").expect("attribute"));
    let target = INPUTS.as_ref().expect("native inputs").lookup(&input).2;
    let rule = map.rules.rule(&target).expect("defining rule");
    assert_eq!(rule.property.as_deref(), Some("background"), "{input}");
    assert!(
        rule.writes.is_none() && !rule.rest.contains_key("also"),
        "{input}"
    );
    let ctx = KindContext {
        platform: "Android",
        rule,
        unit: &FactUnit::None,
    };
    map.register
        .convert_value(
            rule.kind.as_deref().expect("kind"),
            fact.field("value"),
            &ctx,
        )
        .expect("registered conversion")
}

fn assert_color(map: &Converter, fact: &FactValue, hex: &str) {
    let Converted::Value(value) = background(map, fact) else {
        panic!("missing color for {fact:?}");
    };
    assert_eq!(json!(value), json!({"kind":"color","value":hex}));
}

#[test]
fn only_colors_reach_the_declared_part_and_state() {
    let map = converter().expect("converter");
    let theme = FactValue::object([]);
    let color = json!([55, 138, 192, 128]);
    let dash = json!({"drawable":"shape","shape":"oval","solid":color,"stroke":{
        "width":{"value":2,"unit":"dp"},"color":[80,40,100,255],
        "dashGap":{"value":2,"unit":"dp"},"dashWidth":{"value":5,"unit":"dp"}
    }});
    let gradient = json!({"drawable":"shape","gradient":{
        "type":"linear","startColor":color,"endColor":[255,255,0,255]
    }});
    for &(attr, part) in BACKGROUNDS {
        let state = (attr == "focusedSearchResultHighlightColor").then_some("focused");
        for value in [
            &color,
            &dash,
            &gradient,
            &json!({"drawable":"image","path":"res/drawable/hero.png"}),
            &json!([256, 0, 0, 255]),
            &json!("@color/missing"),
        ] {
            let facts = placed(attr, value.clone(), &theme);
            let [fact] = facts.as_slice() else {
                panic!("expected one fact for {attr}")
            };
            assert_eq!(fact.at("from").string("text"), Some(attr));
            assert_eq!(fact.string("on"), Some(part), "{attr}");
            assert_eq!(fact.string("state"), state, "{attr}");
            if value == &color {
                assert_color(&map, fact, "#378ac080");
            } else {
                assert!(
                    matches!(background(&map, fact), Converted::Unconverted(_)),
                    "{attr}: {value}"
                );
            }
        }
    }
}

#[test]
fn selection_color_resolves_on_the_text_and_rejects_drawable_references() {
    let map = converter().expect("converter");
    let theme = serde_json::from_value(json!({
        "R.attr.colorAccent":{"value":[17,34,51,0]},
        "R.attr.background":{"value":{"drawable":"shape","solid":[17,34,51,128],
            "corners":{"radius":{"value":8,"unit":"dp"}}}}
    }))
    .expect("resolved theme");
    let highlight = |name: &str| placed("textColorHighlight", json!({"api":name}), &theme);
    let color = highlight("R.attr.colorAccent");
    assert_eq!(color[0].string("on"), Some("selectedText"));
    assert_color(&map, &color[0], "#11223300");
    let shape = highlight("R.attr.background");
    assert_eq!(shape[0].at("value").string("drawable"), Some("shape"));
    assert!(matches!(
        background(&map, &shape[0]),
        Converted::Unconverted(_)
    ));
}

#[test]
fn resolved_colors_and_selector_items_keep_their_answers() {
    let map = converter().expect("converter");
    let values: Value = serde_json::from_str(include_str!(
        "../../../rules/input/native-values/android.v1.json"
    ))
    .expect("SDK values");
    let android = values["platforms"]
        .as_array()
        .expect("platforms")
        .iter()
        .find(|p| p["platform"] == "Android")
        .expect("Android");
    let theme = serde_json::from_value(android["themes"]["Theme.Material.Light"].clone())
        .expect("light theme");
    let primary = json!({"api":"R.attr.colorPrimaryDark"});
    let status = placed("statusBarColor", primary.clone(), &theme);
    assert_color(&map, &status[0], "#757575ff");
    let missing = placed("statusBarColor", primary, &FactValue::object([]));
    assert!(missing[0].string("problem").is_some());
    assert!(matches!(
        background(&map, &missing[0]),
        Converted::Unconverted(_)
    ));

    let states = placed(
        "amPmBackgroundColor",
        json!({"selector":[
            {"states":["-enabled"],"value":[1,2,3,4]},
            {"states":["-enabled"],"value":[5,6,7,8]},
            {"value":{"api":"R.attr.colorControlActivated"}}
        ]}),
        &theme,
    );
    assert_eq!(states.len(), 2);
    for fact in &states {
        assert_eq!(fact.string("on"), Some("amPm"));
    }
    assert_eq!(states[0].string("state"), Some("disabled"));
    assert_color(&map, &states[0], "#01020304");
    assert!(!states[1].has("state"));
    assert_color(&map, &states[1], "#008577ff");
}
