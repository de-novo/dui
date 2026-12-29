//! The input table supplies each widget's rule and surrounding fact names.
use dui_native_map::flutter::{action, resolve};
use serde_json::{Value as V, json};

fn styles(value: V, known: V) -> Result<V, String> {
    let around = known
        .as_object()
        .expect("known values")
        .iter()
        .map(|(path, v)| json!({"platform":"Flutter","path":path,"value":v}))
        .collect::<Vec<_>>();
    let scope = serde_json::from_value(json!({
        "rule":{"by":"typography","locale":"locale","brightness":"brightness","gives":"style"},
        "ids":[0],"facts":[{"platform":"Flutter","value":value}],"around":around
    }))
    .expect("style facts");
    let result = json!(resolve(&scope)?);
    let mut out = json!({});
    for f in result["gives"].as_array().expect("styles") {
        out[f["on"].as_str().expect("style name")] = f["value"].clone();
    }
    Ok(out)
}

#[test]
fn modern_typography_is_shared_by_scripts() {
    let default = styles(json!({}), json!({})).expect("default styles");
    assert_eq!(default.as_object().expect("styles").len(), 15);
    assert_eq!(
        default,
        styles(json!({"type":"Typography.material2021"}), json!({})).expect("2021 styles")
    );
    assert_eq!(
        default["displayLarge"]["fontSize"]["value"].as_f64(),
        Some(57.)
    );
    assert_eq!(default["displayLarge"]["fontSize"]["unit"], "dp");
    assert_eq!(
        default["displayLarge"]["leadingDistribution"]["value"],
        "even"
    );
}

#[test]
fn the_older_generation_needs_the_language() {
    let of = json!({"type":"Typography.material2018"});
    assert!(styles(of.clone(), json!({})).is_err());
    let at = |locale: &str| styles(of.clone(), json!({"locale":locale})).expect("2018 styles");
    for (locale, size) in [("en_US", 20.), ("ko_KR", 21.), ("ar", 21.)] {
        assert_eq!(
            at(locale)["titleLarge"]["fontSize"]["value"].as_f64(),
            Some(size)
        );
    }
    assert_eq!(
        at("zh-Hant-TW")["titleMedium"]["fontSize"]["value"].as_f64(),
        Some(17.)
    );
    assert_eq!(
        at("ar")["titleSmall"]["fontWeight"]["value"].as_f64(),
        Some(500.)
    );
}

#[test]
fn brightness_and_script_select_overrides() {
    let colors = json!({"black":{"bodySmall":{"color":[1,2,3,255]}},"white":{"bodySmall":{"color":[9,9,9,255]}}});
    assert!(styles(colors.clone(), json!({})).is_err());
    for (brightness, expected) in [
        ("Brightness.dark", json!([9, 9, 9, 255])),
        ("Brightness.light", json!([1, 2, 3, 255])),
    ] {
        let found = styles(colors.clone(), json!({"brightness":brightness})).expect("text colors");
        assert_eq!(found["bodySmall"]["color"]["value"], expected);
    }
    for (locale, n) in [("ja", 30.), ("en", 12.)] {
        let found = styles(
            json!({"dense":{"bodySmall":{"fontSize":30}}}),
            json!({"locale":locale}),
        )
        .expect("dense");
        assert_eq!(found["bodySmall"]["fontSize"]["value"].as_f64(), Some(n));
    }
}

#[test]
fn an_unknown_generation_remains_unresolved() {
    assert!(styles(json!({"type":"Typography.material2030"}), json!({})).is_err());
}

#[test]
fn an_omitted_line_limit_differs_from_an_explicit_null() {
    let lines = |v: V| json!(action("fieldLines", &json!({"given":v})));
    assert_eq!(lines(json!({}))["numbers"], json!({}));
    assert_eq!(
        lines(json!({"maxLines":null}))["numbers"]["most-lines"].as_f64(),
        Some(0.)
    );
    assert!(lines(json!({"maxLines":0})).is_null());
}

#[test]
fn tree_rows_stop_at_collapsed_nodes() {
    let node = json!({"type":"TreeSliverNode","arguments":{"content":"Parent","children":[{"type":"TreeSliverNode","arguments":{"content":1}}]}});
    let mut input = json!({"value":[node]});
    let count = |v: &V| {
        json!(action("treeRows", v))["children"]
            .as_array()
            .expect("rows")
            .len()
    };
    assert_eq!(count(&input), 1);
    input["value"][0]["arguments"]["expanded"] = json!(true);
    assert_eq!(count(&input), 2);
}

#[test]
fn band_order_follows_the_picker_and_skips_null_overlays() {
    use dui_native_map::flutter::wheel_bands;
    let mut request = json!({
        "control":{"numbers":{"date-last":1,"period-first":1}},
        "slots":{"date":["today"],"hour":[2],"period":["pm"]},
        "bands":["part", null, "day"]
    });
    let out = wheel_bands(&request).expect("three wheels");
    assert_eq!(out["slots"]["period-selection"], json!(["part"]));
    assert_eq!(out["slots"]["date-selection"], json!(["day"]));
    assert!(out["slots"].get("hour-selection").is_none());
    request["bands"] = json!([]);
    assert!(wheel_bands(&request).is_none());
}

#[test]
fn density_consumes_only_the_last_padding_declaration() {
    let padding = json!({"path":"pad","value":{"left":2}});
    let input = json!({
        "ids":[2], "around":[],
        "rule":{"by":"denser","padding":"pad","gives":{"limits":"box","padding":"pad"}},
        "facts":[padding,padding,{"path":"density","value":{"horizontal":1}}]
    });
    let scope = serde_json::from_value(input).expect("density");
    let out = json!(resolve(&scope).expect("padding"));
    assert!(out["changes"].get("0").is_none());
    assert_eq!(out["changes"]["1"]["dropped"], true);
    assert_eq!(out["gives"][1]["value"]["left"]["value"].as_f64(), Some(6.));
}

#[test]
fn a_placeholder_fills_only_the_bounded_axis() {
    let input = json!({
        "ids":[0,1],
        "rule":{"by":"sizeWhenOpen","limits":{"width":"x","height":"y"},"gives":{"width":"w","height":"h"}},
        "facts":[{"path":"box.fallbackWidth","value":10},{"path":"box.fallbackHeight","value":30}],
        "around":[{"path":"x","value":true},{"path":"y","value":false}]
    });
    let scope = serde_json::from_value(input).expect("constraints");
    let out = json!(resolve(&scope).expect("placeholder"));
    assert_eq!(out["gives"][0]["value"], "infinity");
    assert_eq!(out["gives"][1]["value"].as_f64(), Some(30.));
    assert_eq!(out["gives"][1]["unit"], "dp");
}

fn change(rule: V, facts: V) -> Result<V, String> {
    let scope = serde_json::from_value(json!({
        "rule":rule,"ids":[0],"facts":facts,"around":[]
    }))
    .expect("Flutter facts");
    Ok(json!(resolve(&scope)?))
}

#[test]
fn only_resolved_flutter_controls_supply_the_handle_kind() {
    let controls = |name: &str| {
        let input = json!({"type":name,"arguments":{}});
        let result = change(
            json!({"by":"selectionControls"}),
            json!([{"value":input,"from":"control"}]),
        )
        .expect("selection controls");
        assert_eq!(result["gives"][0]["from"], "control");
        result["gives"][0]["value"].clone()
    };
    assert_eq!(
        controls("material.MaterialTextSelectionControls"),
        "materialTextSelectionControls"
    );
    assert_eq!(
        controls("cupertino.CupertinoTextSelectionHandleControls"),
        "cupertinoTextSelectionHandleControls"
    );
    assert_eq!(
        controls("app.MaterialTextSelectionControls")["type"],
        "app.MaterialTextSelectionControls"
    );
    let notifier = |value: V| {
        change(
            json!({"by":"cursorNotifier"}),
            json!([{"value":{"type":"foundation.ValueNotifier","arguments":{"_":value}}}]),
        )
    };
    assert_eq!(
        notifier(json!(false)).expect("hidden")["gives"][0]["value"],
        false
    );
    assert!(notifier(json!("false")).is_err());
}

#[test]
fn a_dimmed_wheel_uses_its_center_scale_only_in_the_same_state() {
    let wheel = |alpha: V, state: &str| {
        change(
            json!({"by":"wheelLens","opacity":"opacity","switch":"useMagnifier"}),
            json!([
                {"path":"magnification","value":1.4,"from":"scale","state":"active"},
                {"path":"useMagnifier","value":false,"state":"active"},
                {"path":"opacity","value":alpha,"state":state}
            ]),
        )
    };
    for alpha in [0., 0.447, 0.999] {
        let dimmed = wheel(json!(alpha), "active").expect("dimmed");
        assert_eq!(dimmed["take"], json!([1]));
        let lens = &dimmed["gives"][0];
        assert_eq!(
            lens["model"],
            json!({"property":"lensMagnification","value":{"kind":"number","value":1.4}})
        );
        assert_eq!(lens["from"], "scale");
    }
    for (alpha, state) in [(1., "active"), (0.5, "inactive")] {
        let normal = wheel(json!(alpha), state).expect("ordinary wheel");
        assert_eq!(normal["take"], json!([]));
        assert_eq!(normal["gives"][0]["path"], "magnification");
    }
    for invalid in [json!(1.1), json!(-0.1), json!(null)] {
        assert!(wheel(invalid, "active").is_err());
    }
}

#[test]
fn wheel_geometry_requires_a_positive_extent_and_bounded_perspective() {
    let valid = |path: &str, value: f64| {
        change(
            json!({"by":"wheelBounds"}),
            json!([{"path":path,"value":value}]),
        )
        .is_ok()
    };
    assert!(valid("wheel.perspective", 0.01));
    assert!(!valid("wheel.perspective", 0.011));
    assert!(!valid("wheel.perspective", 0.));
    assert!(valid("wheel.itemExtent", 24.));
    assert!(!valid("wheel.itemExtent", -1.));
}
