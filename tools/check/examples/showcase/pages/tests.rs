mod graph;
mod projection;
use super::{MODELS, demo::Reads, expand, model, screens, server};
use crate::{Result, files, repository};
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
fn exact_graph_ids_and_reviewed_routes() -> Result {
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
    let mut input = json!({"screens":screens,"limit":2,"modelRoutes":["/","/article"]});
    for cells in [json!([]), json!([{"path":"/other"}])] {
        input["cells"] = cells;
        assert_eq!(model::select(&input)?, ["id:/", "id:/article"]);
    }
    for routes in [json!(["/", "/gone"]), json!(["/", "/"]), json!(["/"])] {
        input["modelRoutes"] = routes;
        assert!(model::select(&input).is_err());
    }
    input["modelRoutes"] = json!(["/", "/article"]);
    input["screens"][1] = screens[0].clone();
    assert!(model::select(&input).is_err());
    Ok(())
}

#[test]
fn navigation_hints_fill_spare_slots_after_captured_routes() -> Result {
    let routes = ["/", "/a", "/b", "/c", "/d"];
    let select = |limit: usize, start: &str| {
        model::select(
            &json!({"screens":routes.map(|route|json!({"id":route,"route":route})),"cells":routes.map(|path|json!({"path":path})),"navigationTargets":{"/":{},"/a":{},"/b":{}},"limit":limit,"startPath":start}),
        )
    };
    assert_eq!(select(3, "/")?, ["/", "/c", "/d"]);
    assert_eq!(select(4, "/")?, ["/", "/c", "/d", "/a"]);
    assert_eq!(select(2, "/b")?, ["/b", "/"]);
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
fn only_executed_commands_scale_and_headings_belong_to_the_route() {
    for (n, execute, seconds) in [
        (10, false, 300),
        (100, false, 300),
        (1, true, 300),
        (5, true, 450),
        (10, true, 900),
        (100, true, 900),
    ] {
        assert_eq!(expand::timeout(n, execute).as_secs(), seconds);
    }
    let element = |tag: &str, value: &str| json!({"kind":"element","tag":tag,"children":[{"kind":"text","parts":[{"kind":"literal","value":value}]}]});
    let mut m = json!({"screens":[{"route":"/en","component":"tea"},{"route":"/ko","component":"rice"}],"components":[{"id":"rice","root":{"children":[element("a","Green tea"),element("h1","이천 쌀")]}},{"id":"tea","root":element("a","이천 쌀")}]});
    assert_eq!(screens::heading(&m, "/ko").as_deref(), Some("이천 쌀"));
    assert_eq!(screens::heading(&m, "/en"), None);
    m["components"][1]["root"] = element("h1", "Green tea");
    assert_eq!(screens::heading(&m, "/en").as_deref(), Some("Green tea"));
}

#[test]
fn state_owners_exclude_private_inputs_and_reject_substitution() -> Result {
    let dir = repository().join("adapters/render-gpui/fixtures");
    let private: Value = files::json(&dir.join("workspace/dui.json"))?;
    let public = files::json(&dir.join("showcase/workspace/source-inputs.json"))?;
    let screens = ["Orders", "Settings"]
        .map(|id| json!({"id":id,"component":format!("App.tsx#{id}"),"route":format!("/{id}")}));
    let owners = |s: &[Value]| -> Result<Value> {
        Ok(json!(expand::owners(s, &public, &private["sourceInputs"])?))
    };
    let result = owners(&screens)?;
    assert!(!result.to_string().contains("sessionStorage"));
    assert_eq!(
        result,
        json!([
            ["compact", screens[1]],
            ["empty", screens[0]],
            ["error", screens[0]],
            ["filter-open", screens[0]]
        ])
    );
    assert!(owners(&screens[1..]).is_err());
    assert!(owners(&[screens[0].clone(), screens[1].clone(), screens[0].clone()]).is_err());
    let original = json!({"screens":[screens[0]],"diagnostics":[{"code":"browserless-execution","message":"Orders: executed"}]});
    expand::state_screen(&screens[0], &original)?;
    for (path, value) in [
        ("/screens", json!(screens)),
        ("/screens/0/route", json!("/wrong")),
        ("/diagnostics", json!([])),
        ("/diagnostics/0/code", json!("execution-failed")),
    ] {
        let mut m = original.clone();
        *m.pointer_mut(path).ok_or("Missing state field")? = value;
        assert!(expand::state_screen(&screens[0], &m).is_err());
    }
    Ok(())
}

#[test]
fn apps_requires_every_executed_root_and_exact_integration_list() -> Result {
    let screens:Vec<_>=(0..12).map(|i|json!({"component":i.to_string(),"route":if i==0{"/apps".into()}else{format!("/{i}")}})).collect();
    let filter = json!({"props":{"role":{"value":"combobox"},"aria-expanded":{"value":"false"}}});
    let parts:Vec<_>=(0..16).map(|i|json!({"kind":"literal","value":if i==0{"Here's a list of your apps for the integration!"}else{"Connect"}})).collect();
    let components:Vec<_>=screens.iter().map(|s|json!({"id":s["component"],"root":{"location":{"file":"browserless-dom-abc.json"},"children":[filter,filter,{"parts":parts}]}})).collect();
    let original = json!({"screens":screens,"components":components});
    expand::apps(&original)?;
    for (path, value, msg) in [
        (
            "/components/1/root/location/file",
            json!("static.tsx"),
            "static fallback",
        ),
        (
            "/components/0/root/children/0/props/aria-expanded/value",
            json!("true"),
            "filters",
        ),
        (
            "/components/0/root/children/2/parts",
            json!([parts[0]]),
            "integrations",
        ),
    ] {
        let mut m = original.clone();
        *m.pointer_mut(path).ok_or("Missing field")? = value;
        assert!(
            expand::apps(&m)
                .expect_err("bad apps")
                .to_string()
                .contains(msg)
        );
    }
    Ok(())
}

#[test]
fn pruning_retains_instances_layouts_global_and_unknown_owners() -> Result {
    let mut model = json!({"screens":[{"id":"home","component":"page","layoutChain":["layout"]},{"id":"login","component":"auth"}],"components":[{"id":"page","root":{"kind":"instance","id":"child","component":"button"}},{"id":"button"},{"id":"layout"},{"id":"auth"}],"documentStyle":{"displayClasses":{"*":[1],"page":[2],"layout":[3],"button":[4],"auth":[5],"unknown":[6]},"styleEvidence":[{"screen":"home"},{"screen":"login"},{"screen":"unknown"}]},"edges":[{"from":"child","to":{"kind":"screen","screen":"login"}},{"from":"child","to":{"kind":"screen","screen":"home"}}],"motion":[{"target":"child"},{"target":"gone"}]});
    let kept = model::prune(model.clone(), &["home".into()])?;
    assert_eq!(
        kept["documentStyle"],
        json!({"displayClasses":{"*":[1],"page":[2],"layout":[3],"button":[4],"unknown":[6]},"styleEvidence":[{"screen":"home"},{"screen":"unknown"}]})
    );
    assert_eq!(kept["edges"], json!([model["edges"][1]]));
    assert_eq!(kept["motion"], json!([model["motion"][0]]));
    model["documentStyle"] = json!({"displayClasses":{"auth":[5]}});
    assert!(
        model::prune(model, &["home".into()])?
            .get("documentStyle")
            .is_none()
    );
    Ok(())
}

#[test]
fn static_paths_decode_once_and_stay_below_the_root() -> Result {
    let dir = tempfile::tempdir()?;
    let root = dir.path().canonicalize()?;
    fs::create_dir(root.join("site"))?;
    fs::write(root.join("site/index.html"), "home")?;
    fs::write(root.join("site/test file"), "file")?;
    fs::write(root.join("private"), "private")?;
    let site = root.join("site");
    assert_eq!(server::local(&site, "/")?, site.join("index.html"));
    assert_eq!(
        server::local(&site, "/test%20file")?,
        site.join("test file")
    );
    assert!(server::local(&site, "/%2e%2e/private").is_err());
    assert!(server::local(&site, "/bad%").is_err());
    Ok(())
}
