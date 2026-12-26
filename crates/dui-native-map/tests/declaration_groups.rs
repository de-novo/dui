//! Groups consume the declared input names and preserve the order of the
//! original observations, even when the winning parts have different origins.
use dui_native_map::{
    FactUnit, FactValue as F, NativeFact, Unit,
    foundation::{
        register::{GroupEntry, KindContext, Register, Registered},
        rules::Rules,
    },
    inputs::declarations::{AREA, Action},
};
use serde_json::{Value, json};
use std::sync::LazyLock;

static RULES: LazyLock<Rules> = LazyLock::new(|| Rules::read().expect("native rules"));

fn fact(input: &str, value: Value, line: u32) -> NativeFact {
    let (platform, path) = input.split_once('/').expect("platform");
    serde_json::from_value(json!({
        "platform":platform, "path":path, "value":value,
        "from":{"syntax":"inline","text":"setting","location":{
            "file":"view","line":line,"column":1,"start":0,"end":7
        }}
    }))
    .expect("native fact")
}

fn typed(kind: &str, facts: &[NativeFact]) -> Option<Value> {
    let registry = Register::new(&[&AREA], &[]).expect("declarations");
    let Some(Registered::Group(group)) = registry.kind(kind) else {
        panic!("expected registered group {kind}")
    };
    let entries: Vec<_> = facts
        .iter()
        .map(|fact| GroupEntry {
            rule: RULES.rule(&fact.input()).expect("defining rule"),
            fact,
        })
        .collect();
    let rule = RULES.of_kind(kind).next().expect("group rule");
    let context = KindContext {
        rule,
        unit: &FactUnit::None,
        platform: "",
    };
    let writes = (group.combine)(&entries, &context)?;
    let [write] = writes.as_slice() else {
        panic!("one declaration")
    };
    Some(json!({"property":write.property,"value":write.value}))
}

fn observed(kind: &str, facts: Value) -> Option<F> {
    let request = json!({"kind":kind,"input":facts[0]["input"],"facts":facts});
    Action::Group.read(&serde_json::from_value(request).expect("observations"))
}

#[test]
fn opacity_replaces_before_multiplication_and_keeps_the_last_origin() {
    let css = "GTK/Gtk.opacity";
    let widget = "GTK/Widget.opacity";
    let mut parts = [
        fact(css, json!(false), 1),
        fact(widget, json!(0.5), 2),
        fact(css, json!(0.25), 3),
    ];
    let kind = "opacityProduct";
    assert_eq!(
        typed(kind, &parts),
        Some(json!({"property":"opacity","value":{"kind":"number","value":0.125}}))
    );
    let plan = observed(
        kind,
        json!([{"input":css},{"input":widget,"value":0.5},{"input":css,"value":0.25}]),
    )
    .expect("group");
    assert_eq!(plan.at("source").number(), Some(2.));
    assert_eq!(
        plan.at("style").at("value").at("value").number(),
        Some(0.125)
    );
    parts[2].value = Some(F::numeric(0.));
    assert_eq!(typed(kind, &parts).expect("zero")["value"]["value"], 0);
    parts[2].value = None;
    assert!(typed(kind, &parts).is_none());
    parts[2].value = Some(F::numeric(1.1));
    assert!(typed(kind, &parts).is_none());
    parts[2].value = Some(F::numeric(1.));
    parts[2].unit = FactUnit::Unknown("factor".into());
    assert!(typed(kind, &parts).is_none());
}

#[test]
fn axis_maps_preserve_order_and_named_constants_belong_to_their_rule() {
    let kind = "fontAxisSet";
    let map = "Flutter/painting.TextStyle.fontVariations";
    let icon = "Flutter/widgets.Icon.weight";
    let stretch = "GTK/Gtk.font-stretch";
    let mut first = fact(map, Value::Null, 1);
    first.value = Some(serde_json::from_str(r#"{"wght":500,"wdth":90}"#).expect("ordered map"));
    let mut parts = [
        first,
        fact(icon, json!(0), 2),
        fact(stretch, json!("condensed"), 3),
    ];
    let out = typed(kind, &parts).expect("axes");
    assert_eq!(out["property"], "fontVariationAxes");
    assert_eq!(
        out["value"]["axes"],
        json!([
            {"tag":"wght","origin":"explicit","value":0},
            {"tag":"wdth","origin":"explicit","value":75}
        ])
    );
    let answer = observed(
        kind,
        json!([{"input":stretch,"key":"condensed","part":"wght","values":{"condensed":0}}]),
    )
    .expect("named axis");
    let wdth = &answer.at("style").at("value").at("axes").items()[0];
    assert_eq!(wdth.string("tag"), Some("wdth"));
    assert_eq!(wdth.at("value").number(), Some(75.));
    parts[2].value = Some(F::Text("unlisted".into()));
    assert!(typed(kind, &parts).is_none());
    parts[2].value = None;
    assert!(typed(kind, &parts).is_none());
    parts[0].value = Some(F::object([("bad", F::numeric(1.))]));
    assert!(typed(kind, &parts[..2]).is_none());
    assert!(
        observed(
            kind,
            json!([{"input":icon,"value":3},{"input":"GTK/Gtk.opacity","value":1}])
        )
        .is_none()
    );
}

#[test]
fn one_label_declaration_can_clear_but_cannot_borrow_an_offset() {
    let kind = "labelShadow";
    let color = "iOS/UIKit.UILabel.shadowColor";
    let offset = "iOS/UIKit.UILabel.shadowOffset";
    let mut ink = fact(color, Value::Null, 1);
    let clear = typed(kind, std::slice::from_ref(&ink)).expect("explicit nil");
    assert_eq!(
        clear,
        json!({"property":"textShadow","value":{"kind":"textShadows","layers":[]}})
    );
    ink.value = None;
    assert!(typed(kind, std::slice::from_ref(&ink)).is_none());
    ink.value = Some(serde_json::from_value(json!([0, 1, 254, 255])).expect("ink"));
    let mut shift = fact(offset, json!({"width":-1,"height":0}), 2);
    shift.unit = FactUnit::Known(Unit::Dp);
    let mut parts = [ink, shift];
    assert!(typed(kind, &parts).is_none());
    parts[1].from = parts[0].from.clone();
    let out = typed(kind, &parts).expect("same declaration");
    assert_eq!(
        out["value"]["layers"][0],
        json!({
            "x":{"value":-1,"unit":"dp"},"y":{"value":0,"unit":"dp"},
            "blur":{"value":0,"unit":"dp"},"color":"#0001feff"
        })
    );
    assert!(typed(kind, &[parts[0].clone(), parts[0].clone()]).is_none());
    parts[1].problem = Some("dynamic".into());
    assert!(typed(kind, &parts).is_none());
    parts[1].problem = None;
    parts[1].unit = FactUnit::Known(Unit::Px);
    assert!(typed(kind, &parts).is_none());
    let incomplete = observed(kind, json!([{"input":color,"value":null}])).expect("join first");
    assert!(!incomplete.has("style"));
    let reset = observed(kind, json!([{"input":color,"value":null,"isNull":true}])).expect("nil");
    assert_eq!(reset.at("style").at("value").at("layers"), &F::List(vec![]));
}

#[test]
fn empty_groups_and_other_declarations_are_not_controls_for_these_groups() {
    let other = [fact("GTK/Gtk.opacity", json!(0.5), 1)];
    for group in AREA.groups {
        assert!(typed(group.name, &[]).is_none());
        if group.name != "opacityProduct" {
            assert!(typed(group.name, &other).is_none());
        }
    }
}

#[test]
fn source_plan_requests_only_the_observations_needed_for_each_member() {
    for join in [false, true] {
        let plan = Action::Sources
            .read(
                &serde_json::from_value(json!({
                    "join":join, "others":[], "facts":[
                        {"input":"iOS/UIKit.UILabel.shadowColor","source":1},
                        {"input":"iOS/UIKit.UILabel.shadowOffset","source":2},
                        {"input":"GTK/Gtk.font-stretch","source":3},
                        {"input":"Flutter/painting.TextStyle.fontVariations","source":4},
                        {"input":"GTK/Widget.opacity","source":5}
                    ]
                }))
                .expect("sources"),
            )
            .expect("plan");
        let rows = plan.at("rows").items();
        assert_eq!(rows.len(), 5);
        assert_eq!(rows[0].at("group") == rows[1].at("group"), join);
        assert_eq!(rows[2].at("group"), rows[3].at("group"));
        for (row, read) in rows
            .iter()
            .zip(["record", "record", "named", "record", "number"])
        {
            assert_eq!(row.string("observe"), Some(read));
        }
    }
}
