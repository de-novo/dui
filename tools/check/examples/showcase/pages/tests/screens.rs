use super::super::{MODELS, archive, demo::Reads, screens};
use crate::Result;
use serde_json::{Value, json};
use std::fs;

fn cards() -> Value {
    let screens =
        ["a", "b"].map(|id| json!({"id":id,"component":id,"route":"/shared","name":"duplicate"}));
    let components=["a","b"].map(|id|json!({"id":id,"root":{"kind":"element","location":{"file":if id=="a"{"app.tsx"}else{"browserless-dom.json"}}}}));
    json!({"screens":screens,"components":components})
}

#[test]
fn companion_order_and_exact_identity() -> Result {
    let model = cards();
    let primary = screens::records(&model)?;
    let plan = screens::plan(&primary, primary.iter().rev().cloned().collect())?;
    assert_eq!(plan[0].id, "a");
    assert_eq!(plan[1].id, "b");
    assert_eq!(plan[0].provenance, "static or unverified");
    assert_eq!(plan[1].provenance, "browserless DOM, verification unknown");
    assert!(screens::plan(&primary, primary[1..].to_vec()).is_err());
    for (path, value) in [
        ("/screens/0/route", "/wrong"),
        ("/screens/0/component", "b"),
        ("/screens/0/id", "other"),
    ] {
        let mut other = model.clone();
        *other.pointer_mut(path).ok_or("Missing field")? = value.into();
        assert!(screens::plan(&primary, screens::records(&other)?).is_err());
    }
    for path in ["/screens/0/id", "/components/0/id", "/screens/0/component"] {
        let mut other = model.clone();
        *other.pointer_mut(path).ok_or("Missing field")? = if path.ends_with("component") {
            "missing"
        } else {
            "b"
        }
        .into();
        assert!(screens::records(&other).is_err());
    }
    let mut other = model;
    other["screens"][0]["name"] = "+1".into();
    let records = screens::records(&other)?;
    assert!(screens::plan(&records, records.clone()).is_err());
    Ok(())
}

#[test]
fn provenance_is_per_screen_even_for_overlays() -> Result {
    let mut model = cards();
    model["diagnostics"] = json!([{"code":"layout-read-unknown","message":"a: executed, unverified"},{"code":"execution-failed","message":"b: execution unavailable or failed, static fallback"}]);
    let records = screens::records(&model)?;
    assert_eq!(
        records[0].provenance,
        "executed, unverified: layout-read-unknown"
    );
    assert_eq!(records[1].provenance, "static fallback");
    model["diagnostics"] = json!([{"code":"browserless-execution","message":"a: executed"}]);
    assert_eq!(screens::records(&model)?[0].provenance, "executed");
    model["screens"][0]["id"] = "route:/".into();
    model["screens"][1]["id"] = "route:/#overlay:info".into();
    for suffix in ["", " (proof-failed)", " (input-missing)"] {
        model["diagnostics"] = json!([{"code":"execution-failed","message":format!("route:/#overlay:info: execution unavailable or failed, static fallback{suffix}")}]);
        let result = screens::records(&model)?;
        assert_eq!(result[0].provenance, "static or unverified");
        assert_eq!(result[1].provenance, "static fallback");
    }
    Ok(())
}

fn state() -> Value {
    json!({"selected":1,"selection":{"route":"/shared"},"railWidth":196,"inspectorOpen":true,"selectedBounds":[0,0,1440,920],"painted":1})
}

#[test]
fn selected_card_excludes_siblings_and_viewer_controls() -> Result {
    let card = &screens::records(&cards())?[1];
    let desktop = |s: &Value| screens::clip(s, card, 1, [1440, 920]);
    for (field, value) in [
        ("selected", json!(0)),
        ("selection", json!({"route":"/wrong"})),
        (
            "selection",
            json!({"route":"/shared","error":"missing component"}),
        ),
        ("selectedBounds", json!([-400, 0, 100, 100])),
        ("selectedBounds", json!([0, 0, null, 42])),
    ] {
        let mut s = state();
        s[field] = value;
        assert!(desktop(&s).is_err());
    }
    let mut s = state();
    assert_eq!(
        desktop(&s)?,
        json!({"x":266,"y":60,"width":816,"height":850,"scale":1})
    );
    assert!(screens::clip(&s, card, 1, [390, 844]).is_err());
    s["selectedBounds"] = json!([278, 220, 792, 506]);
    let clip = desktop(&s)?;
    assert_eq!(
        clip,
        json!({"x":284,"y":226,"width":780,"height":494,"scale":1})
    );
    s["inspectorOpen"] = false.into();
    s["selectedBounds"] = json!([35, 68, 320, 1700]);
    assert_eq!(
        screens::clip(&s, card, 1, [390, 844])?,
        json!({"x":41,"y":74,"width":308,"height":710,"scale":1})
    );
    Ok(())
}

#[test]
fn gradients_and_rounded_selection_strokes_are_not_body_detail() -> Result {
    let mut pixels = vec![[255; 4]; 4096];
    assert!(!screens::detail(&pixels, 64));
    for (i, p) in pixels.iter_mut().enumerate() {
        p[0] = (i % 64) as u8;
    }
    assert!(!screens::detail(&pixels, 64));
    for y in 12..40 {
        pixels[y * 64 + 40][0] = 255;
    }
    assert!(screens::detail(&pixels, 64));
    let mut s = state();
    s["selectedBounds"] = json!([300, 100, 96, 96]);
    let clip = screens::clip(&s, &screens::records(&cards())?[1], 1, [1440, 920])?;
    assert_eq!(
        clip,
        json!({"x":306,"y":106,"width":84,"height":84,"scale":1})
    );
    let mut shell = vec![[255; 4]; 96 * 96];
    for (i, p) in shell.iter_mut().enumerate() {
        let delta = |x: usize| (8.5 - x.min(95 - x) as f64).max(0.);
        if (6.0..=10.).contains(&delta(i % 96).hypot(delta(i / 96))) {
            p[1] = 0;
        }
    }
    assert!(screens::detail(&shell, 96));
    let body: Vec<_> = shell
        .chunks(96)
        .skip(6)
        .take(84)
        .flat_map(|row| row[6..90].iter().copied())
        .collect();
    assert!(!screens::detail(&body, 84));
    Ok(())
}

#[test]
fn a_graph_and_its_model_name_the_same_screens() -> Result {
    let screens =
        ["/", "/other", "/article"].map(|route| json!({"id":format!("id:{route}"),"route":route}));
    let nodes = screens
        .clone()
        .map(|s| json!({"kind":"screen","id":s["id"]}));
    screens::graph_ids(&json!({"nodes":[nodes[2],nodes[1],nodes[0]]}), &screens)?;
    for bad in [
        json!([nodes[1], nodes[2]]),
        json!([nodes[1], nodes[1], nodes[2]]),
        json!([nodes[1],nodes[2],{"kind":"screen","id":"other","label":"/"}]),
    ] {
        assert!(screens::graph_ids(&json!({"nodes":bad}), &screens).is_err());
    }
    Ok(())
}

#[test]
fn lazy_reads_follow_each_first_paint_once() -> Result {
    for (first, other) in [(390, 1440), (1440, 390)] {
        let path =
            |k: &str, w: u32| format!("/demo/archive/{k}/{}", MODELS[usize::from(w == 1440)]);
        let mut reads = Reads::default();
        for (key, w) in [("a", first), ("b", first), ("a", other)] {
            reads.request(&path(key, w));
            reads.painted(key, w)?;
        }
        reads.request("/demo/archive/a/asset-123.png");
        reads.painted("a", first)?;
        reads.painted("b", first)?;
        for bad in [
            path("a", first),
            path("a", other),
            path("b", first),
            "/demo/archive/a/source-model.json".into(),
        ] {
            let mut reads = Reads::default();
            reads.request(&path("a", first));
            reads.request(&bad);
            assert!(reads.painted("a", first).is_err());
        }
        let mut missing = Reads::default();
        missing.request(&path("a", first));
        missing.painted("a", first)?;
        assert!(missing.painted("a", other).is_err());
    }
    Ok(())
}

#[test]
fn a_manifest_names_each_public_project_once() -> Result {
    let directory = tempfile::tempdir()?;
    let root = directory.path();
    let manifest = |runs: Value| -> Result<Vec<Value>> {
        fs::write(root.join("runs.json"), runs.to_string())?;
        archive::manifest(root)
    };
    let runs = json!([{"key":"workspace"},{"key":"dispatch"}]);
    assert_eq!(json!(manifest(runs.clone())?), runs);
    for bad in [
        json!([]),
        json!([{"key":"a"},{"key":"a"}]),
        json!([{"key":"../x"}]),
        json!([{"key":"."}]),
        json!([{}]),
        json!([{"key":"locale-products"}]),
    ] {
        assert!(manifest(bad.clone()).is_err(), "{bad}");
    }
    fs::create_dir(root.join("locale-products"))?;
    assert!(manifest(runs).is_err());
    Ok(())
}
