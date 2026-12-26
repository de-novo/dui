//! The same facts that the platform readers place on one element.
use dui_native_map::{
    FactUnit, FactValue as F, converter,
    foundation::{
        register::{Converted, KindContext},
        rules::Rule,
    },
    inputs::{ElementInputs, INPUTS, groups, shapes},
};
use serde_json::{Value as V, json};

fn fact(text: &str) -> F {
    serde_json::from_str(text).expect("recorded fact")
}

#[test]
fn own_style_members_keep_order_source_and_null_semantics() {
    let db = INPUTS.as_ref().expect("input tables");
    assert_eq!(
        db.lookup("macOS/UIKit.NSAttributedString.Key.foregroundColor")
            .2,
        "iOS/UIKit.UILabel.textColor"
    );
    let style = fact(
        r#"{"platform":"Android","path":"R.attr.absListViewStyle","from":{"line":4},"value":{
      "textSize":{"value":12,"unit":"sp"},"textColor":{"value":null},"alpha":{"value":0.7}}}"#,
    );
    let expanded = db.expand(&[style]);
    assert_eq!(expanded.len(), 2);
    assert_eq!(expanded[0].string("path"), Some("R.attr.textSize"));
    assert_eq!(expanded[1].string("path"), Some("R.attr.alpha"));
    assert!(!expanded[1].has("unit"));
    for member in expanded {
        assert_eq!(member.at("from").at("line").number(), Some(4.));
        assert_eq!(member.at("styled"), &F::Bool(true));
        assert_eq!(member.string("on"), Some("absListView"));
    }
}

#[test]
fn state_wrappers_and_selector_priority() {
    let db = INPUTS.as_ref().expect("input tables");
    let records = fact(
        r#"[
        {"platform":"Flutter","path":"padding","value":{"type":"material.WidgetStatePropertyAll","arguments":{"value":{"value":3,"unit":"dp"}}}},
        {"platform":"Android","path":"R.attr.alpha","value":{"selector":[
           {"states":["-enabled"],"value":0.2},{"states":["-enabled"],"value":0.5},{"value":1}
        ]}}
    ]"#,
    );
    let actual = db.resolve(records.items(), &F::object([]));
    assert_eq!(actual.len(), 3);
    assert_eq!(actual[0].string("unit"), Some("dp"));
    assert_eq!(actual[1].at("value").number(), Some(0.2));
    assert_eq!(actual[1].string("state"), Some("disabled"));
    assert!(!actual[2].has("state"));
}

#[test]
fn a_missing_sibling_is_a_named_gap() {
    let rule: Rule =
        serde_json::from_value(json!({"kind":"circle","width":"Width","height":"Height"}))
            .expect("rule");
    let register = converter().expect("converter").register;
    let ctx = KindContext {
        platform: "",
        rule: &rule,
        unit: &FactUnit::None,
    };
    let input = F::Text("circle".into());
    let Some(Converted::Unconverted(reason)) = register.convert_value("circle", Some(&input), &ctx)
    else {
        panic!("circle needs two dimensions")
    };
    assert!(reason.to_string().contains("width and height"));
    let mut element = ElementInputs::default();
    for k in ["width", "height"] {
        element
            .siblings
            .insert(k.into(), json!({"value":3,"unit":"dp"}));
    }
    let options = fact(r#"{"width":"Width","height":"Height"}"#);
    assert_eq!(
        shapes::read("circle", &input, &V::Null, &options, &element),
        Some(json!({"kind":"length","value":50,"unit":"percent"}))
    );
}

#[test]
fn late_tab_edits_see_the_direction_and_cannot_collide() {
    let mut context = ElementInputs::default();
    let edits = fact(
        r#"[
      {"rule":{"part":"list"},"fact":{"value":[{"alignment":"left","position":9}]}},
      {"rule":{"part":"add"},"fact":{"value":{"alignment":"right","position":5}}},
      {"rule":{"part":"add"},"fact":{"value":{"alignment":"decimal","position":9}}}
    ]"#,
    );
    let run = |ctx: &ElementInputs, n| groups::combine("tabStopSet", &edits.items()[..n], ctx);
    assert!(run(&context, 2).is_none());
    context.direction = Some("rtl".into());
    assert_eq!(
        run(&context, 2).expect("two stops")[0]["value"]["value"],
        "start 5px, end 9px"
    );
    assert!(run(&context, 3).is_none());
}

#[test]
fn invalid_layer_does_not_leave_a_partial_write() {
    let entries = fact(
        r#"[
        {"rule":{"part":"image"},"fact":{"value":[{"color":[0,1,2,255]},{"color":[1,2,3,255]}]}},
        {"rule":{"part":"clip"},"fact":{"value":["content-box"]}},
        {"rule":{"part":"repeat"},"fact":{"value":["no-repeat","invalid"]}}
    ]"#,
    );
    let ctx = ElementInputs::default();
    let out = groups::combine("fillLayerSet", &entries.items()[..2], &ctx).expect("layers");
    assert_eq!(out[0]["value"]["layers"][1]["clip"], "contentBox");
    assert_eq!(out[1]["value"]["value"], "content-box");
    assert!(groups::combine("fillLayerSet", entries.items(), &ctx).is_none());
}

// Compact recordings cover every registered kind, including direct probes
// for fontAxis and shapeSquare, which the fixtures do not call alone.
#[test]
fn structured_values_round_trip_through_the_model() {
    use dui_core::source_model::StyleValue;
    use std::collections::BTreeSet;
    let mut seen = BTreeSet::new();
    let style = |v: V| serde_json::from_value::<StyleValue>(v).expect("model value");
    for line in include_str!("inputs.jsonl").lines() {
        let case = fact(line);
        let kind = case.string("kind").expect("kind");
        seen.insert(kind.to_owned());
        let element = serde_json::from_str(line).expect("element");
        let actual = shapes::read(
            kind,
            case.at("value"),
            &case.at("unit").to_json(),
            case.at("options"),
            &element,
        )
        .map(style);
        let expected = case.at("expected").to_json();
        assert_eq!(
            actual,
            (!expected.is_null()).then(|| style(expected)),
            "{line}"
        );
    }
    assert_eq!(seen.len(), dui_native_map::inputs::AREA.kinds.len());
}

#[test]
fn unresolved_bundle_member_does_not_hide_its_siblings() {
    let db = INPUTS.as_ref().expect("tables");
    let input = fact(
        r#"{"platform":"Android","path":"R.attr.absListViewStyle","value":{"members":{
        "textColor":{"api":"missing"},"alpha":{"value":0.5}
    }}}"#,
    );
    let resolved = db.resolve(&[input], &F::object([]));
    let out = db.expand(&resolved);
    assert_eq!(out.len(), 2);
    assert_eq!(
        out[0].at("value").string("\0error"),
        Some("Unknown named value missing")
    );
    assert_eq!(out[1].at("value").number(), Some(0.5));
}

#[test]
fn scrollbar_margins_are_logical_and_require_the_orientation() {
    let mut ctx = ElementInputs::default();
    let facts = fact(
        r#"[
        {"rule":{"part":"cross"},"fact":{"value":2,"unit":"dp"}},
        {"rule":{"part":"padding"},"fact":{"value":{"right":3,"top":4}}}
    ]"#,
    );
    let run = |c: &ElementInputs| groups::combine("scrollbarMargins", facts.items(), c);
    assert!(run(&ctx).is_none());
    ctx.siblings
        .insert("orientation".into(), json!({"value":"right"}));
    assert!(run(&ctx).is_none());
    ctx.direction = Some("rtl".into());
    let margins = run(&ctx).expect("orientation and direction");
    assert_eq!(margins[0]["property"], "scrollbarInsetStart");
    assert_eq!(margins[0]["value"]["value"].as_f64(), Some(5.));
    assert_eq!(margins[1]["value"]["value"].as_f64(), Some(4.));
}

#[test]
fn follower_keeps_its_unlinked_position_and_own_anchor() {
    let facts = fact(
        r#"[
        {"rule":{"part":"follower"},"fact":{"value":{"x":1,"y":-1},"direction":"rtl"}},
        {"rule":{"part":"linked"},"fact":{"value":{"dx":5,"dy":0}}},
        {"rule":{"part":"unlinked"},"fact":{"value":{"dx":9,"dy":0}}}
    ]"#,
    );
    let writes = groups::combine("followerLink", facts.items(), &ElementInputs::default())
        .expect("follower");
    let left = &writes[1]["value"]["expression"]["terms"][0];
    assert_eq!(left["side"], "100%");
    assert_eq!(left["fallback"]["value"].as_f64(), Some(4.));
    assert_eq!(
        writes[4]["value"]["operations"][0]["translate"]["x"]["value"].as_f64(),
        Some(-100.)
    );
}

#[test]
fn layer_anchor_after_frame_keeps_position_and_moves_the_edges() {
    let entries = fact(
        r#"[
        {"rule":{"part":"frame"},"fact":{"platform":"iOS","value":{
            "x":{"value":5,"unit":"dp"},"y":{"value":9,"unit":"dp"},
            "width":{"value":30,"unit":"dp"},"height":{"value":40,"unit":"dp"}
        }}},
        {"rule":{"part":"anchor"},"fact":{"value":{"x":{"value":1},"y":{"value":0}}}}
    ]"#,
    );
    let mut ctx = ElementInputs::default();
    let run =
        |ctx: &ElementInputs| groups::combine("layerFrame", entries.items(), ctx).expect("frame");
    let normal = run(&ctx);
    assert_eq!(normal[1]["value"]["value"].as_f64(), Some(-10.));
    assert_eq!(normal[2]["value"]["value"].as_f64(), Some(29.));
    let key = "iOS/UIKit.NSLayoutAnchor.constraint(equalTo:)";
    ctx.siblings
        .insert(key.into(), json!({"value":{"isActive":false}}));
    assert_eq!(run(&ctx), normal);
    // The view of an unresolved constraint could be this view. Its
    // frame cannot silently take over the constraint's placement.
    ctx.siblings.insert(key.into(), json!({"value":{}}));
    assert_eq!(run(&ctx), &normal[6..]);
    ctx.siblings.remove(key);
    ctx.siblings.insert(
        "mask".into(),
        json!({"platform":"iOS","container":{"width":100,"height":80},"value":["flexibleWidth"]}),
    );
    ctx.siblings.insert(
        "frame".into(),
        json!({"value":{"x":5,"y":9,"width":30,"height":40}}),
    );
    assert_eq!(run(&ctx), &normal[6..]);
}

#[test]
fn shadow_uses_its_outline_only_when_a_path_is_present() {
    let entries = fact(r#"[{"rule":{"part":"opacity"},"fact":{"platform":"iOS","value":0.5}}]"#);
    let mut ctx = ElementInputs::default();
    let run =
        |ctx: &ElementInputs| groups::combine("layerShadow", entries.items(), ctx).expect("shadow");
    assert_eq!(run(&ctx)[0]["property"], "filter");
    ctx.siblings
        .insert("path".into(), json!({"value":{"data":"M0 0H12L6 8Z"}}));
    let outlined = run(&ctx);
    assert_eq!(outlined[2]["property"], "shadowBlur");
    assert_eq!(outlined[2]["value"]["value"].as_f64(), Some(6.));
    assert_eq!(outlined[4]["value"]["value"], "#00000080");
}

#[test]
fn last_gradient_assignment_wins_and_invalidates_the_whole_group() {
    let entries = fact(
        r#"[
        {"rule":{"part":"colors"},"fact":{"value":[[0,0,0,255],[255,255,255,255]]}},
        {"rule":{"part":"type"},"fact":{"value":"axial"}},
        {"rule":{"part":"type"},"fact":{"value":"radial"}}
    ]"#,
    );
    let run = |n| {
        groups::combine(
            "layerGradient",
            &entries.items()[..n],
            &ElementInputs::default(),
        )
    };
    assert_eq!(run(2).expect("axial")[0]["property"], "fillLayers");
    assert!(run(3).is_none());
}

#[test]
fn indent_is_relative_to_the_leading_margin() {
    let entries = fact(
        r#"[
        {"rule":{"part":"first"},"fact":{"value":4,"unit":"dp"}},
        {"rule":{"part":"head"},"fact":{"value":10,"unit":"dp"}},
        {"rule":{"part":"tail"},"fact":{"value":30,"unit":"dp"}}
    ]"#,
    );
    let run = |n| {
        groups::combine(
            "paragraphIndent",
            &entries.items()[..n],
            &ElementInputs::default(),
        )
    };
    assert_eq!(
        run(2).expect("indent")[0]["value"]["value"].as_f64(),
        Some(-6.)
    );
    assert!(run(3).is_none());
}

#[test]
fn visual_format_requires_every_metric_before_writing_constraints() {
    let read = |metrics: V| {
        let entries = json!([{"rule":{"part":"format"},"fact":{
            "platform":"iOS","value":{"format":"V:|-gap-[title(20)]",
            "metrics": metrics,"views":{"title":"self"}}
        }}]);
        groups::combine(
            "viewConstraints",
            fact(&entries.to_string()).items(),
            &ElementInputs::default(),
        )
    };
    assert_eq!(read(json!({})), None);
    let writes = read(json!({"gap":6})).expect("complete metrics");
    assert_eq!(
        writes[0]["value"]["value"],
        r#""top = parent.top + 6, height = 20""#
    );
}

#[test]
fn an_affine_outline_preserves_the_matrix_entries() {
    let v = fact(
        r#"{"shape":{"value":{"\u0000sdk":"outline",
        "of":{"value":{"\u0000sdk":"box","kind":{"value":"rectangle"}}},
        "step":{"value":"transform"},"matrix":{"value":[1,0.5,0,1,2,3]}}},
        "rect":{"value":{"x":0,"y":0,"width":100,"height":60}}}"#,
    );
    let result = shapes::read(
        "shapePath",
        &v,
        &V::Null,
        &F::Null,
        &ElementInputs::default(),
    )
    .expect("transformed shape");
    let path = &result["clips"][0]["shape"]["path"]["segments"];
    assert_eq!(path[2]["x"].as_f64(), Some(102.));
    assert_eq!(path[2]["y"].as_f64(), Some(113.));
}

#[test]
fn matrix_cell_aliases_keep_source_order() {
    let read = |source| {
        let filter = shapes::read(
            "matrixFields",
            &fact(source),
            &V::Null,
            &F::Null,
            &ElementInputs::default(),
        )
        .expect("matrix");
        filter["operations"][0]["values"][0].as_f64()
    };
    assert_eq!(read(r#"{"r1":0.3,"m11":0.6}"#), Some(0.6));
    assert_eq!(read(r#"{"m11":0.6,"r1":0.3}"#), Some(0.3));
}

#[test]
fn system_face_metrics_use_only_an_exact_runtime_and_size() {
    let runtime = json!({"os":"Version 26.5 (Build 23F77)", "catalyst":false, "idiom":"phone"});
    let font = json!({"size":{"value":28,"unit":"dp"}, "design":{"value":"default"},
        "weight":{"value":"regular"}, "leading":{"value":1.0234,"unit":"dp"}});
    let measure = |platform: &str, runtime: &V, font: &V, style: bool| {
        dui_native_map::inputs::font_gap("systemMetrics", &json!([platform, runtime, font, style]))
    };
    let measured = measure("iOS", &runtime, &font, true).expect("regular title");
    assert_eq!(measured["ascentOverride"]["value"], 1950.0 / 2048.0);
    assert_eq!(measured["descentOverride"]["value"], 494.0 / 2048.0);
    assert_eq!(measured["leading"], json!({"value":0.5859,"unit":"dp"}));
    let direct = measure("iOS", &runtime, &font, false).expect("explicit gap");
    assert!(direct.get("leading").is_none());
    assert!(measure("macOS", &runtime, &font, true).is_none());
    assert!(measure("iOS", &V::Null, &font, true).is_none());
    for (field, value) in [
        ("size", json!({"value":28.01,"unit":"dp"})),
        ("size", json!({"value":28,"unit":"px"})),
        ("weight", json!({"value":"medium"})),
        ("families", json!({"value":["Custom"]})),
        ("descentOverride", json!({"value":0.25})),
    ] {
        let mut changed = font.clone();
        changed[field] = value;
        assert!(measure("iOS", &runtime, &changed, true).is_none());
    }
}

#[test]
fn apple_members_respect_the_receiver_and_sdk() {
    let db = INPUTS.as_ref().expect("input tables");
    let rules = converter().expect("converter").rules;
    let resolve = |path: &str| {
        rules
            .rule(&db.lookup(path).2)
            .map(|rule| rule.input.as_str())
    };
    for platform in ["iOS/UIKit", "macOS/AppKit"] {
        for edit in ["addTabStop(_:)", "removeTabStop(_:)"] {
            let target = format!("iOS/UIKit.NSMutableParagraphStyle.{edit}");
            assert_eq!(
                resolve(&format!("{platform}.NSMutableParagraphStyle.{edit}")),
                Some(target.as_str())
            );
            assert_eq!(
                resolve(&format!("{platform}.NSParagraphStyle.{edit}")),
                None
            );
        }
        for receiver in ["NSParagraphStyle", "NSMutableParagraphStyle"] {
            assert_eq!(
                resolve(&format!("{platform}.{receiver}.tabStops")),
                Some("iOS/UIKit.NSParagraphStyle.tabStops")
            );
        }
    }
    let stripes = "macOS/SwiftUI.View.alternatingRowBackgrounds(_:)";
    assert_eq!(resolve(stripes), Some(stripes));
    assert_eq!(
        resolve("macOS/SwiftUI.SwiftUICore.View.alternatingRowBackgrounds(_:)"),
        Some(stripes)
    );
    assert_eq!(
        resolve("iOS/SwiftUI.View.alternatingRowBackgrounds(_:)"),
        None
    );
    assert_eq!(
        resolve("macOS/SwiftUI.View.hidden()"),
        Some("iOS/SwiftUI.View.hidden()")
    );
}
