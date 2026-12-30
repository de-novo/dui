use super::super::{export, list, projection};
use crate::Result;
use serde_json::{Value, json};
use std::{fs, path::Path, time::Duration};

#[test]
fn an_archive_keeps_only_public_observations() -> Result {
    let directory = tempfile::tempdir()?;
    let run = directory.path();
    let graph = json!({"nodes":[{"id":"home","kind":"screen","label":"/"}],"edges":[],"sourceInputs":"private.json"});
    fs::write(run.join("graph.json"), graph.to_string())?;
    let without = export::enrich(run)?;
    assert!(without.get("cells").is_none() && without.get("sourceInputs").is_none());

    let tree = json!(vec![json!({"tag":"div"}); 10]);
    let cell = json!({"path":"/","width":390,"image":"card.png","locale":"en","status":"unverified",
        "observation":{"renderTree":tree,"redirectedTo":"/","bootstrapJs":"hidden"}});
    let bare = json!({"path":"/","width":1440,"image":"missing.png","observation":null});
    let report = json!({"cells":[cell,bare],"locales":["en","ko"],"screenDiscovery":{"routeStates":{"rows":[]}}});
    fs::write(run.join("report.json"), report.to_string())?;
    fs::write(run.join("source-model.json"), "{}")?;
    let header = b"\x89PNG\r\n\x1a\n00000000\0\0\x01\x86\0\0\x03\x4c";
    fs::write(run.join("card.png"), header)?;
    let enriched = export::enrich(run)?;
    for key in ["nodes", "edges"] {
        assert_eq!(enriched[key], graph[key]);
    }
    for key in ["screenDiscovery", "locales"] {
        assert_eq!(enriched[key], report[key]);
    }
    assert!(enriched.get("sourceInputs").is_none());
    assert_eq!(enriched["sourceModel"], "source-model.json");
    assert!(enriched.get("expandedModel").is_none());
    assert_eq!(
        enriched["cells"],
        json!([
            {"path":"/","width":390,"image":"card.png","locale":"en","status":"unverified",
             "imageWidth":390,"imageHeight":844,"renderTree":tree,"redirectedTo":"/"},
            {"path":"/","width":1440,"image":"missing.png"},
        ])
    );
    projection::check(&enriched, &[])
}

#[test]
fn a_blank_archive_is_refused() {
    let drawn = json!({"renderTree":vec![Value::Null; 10]});
    let short = json!({"renderTree":vec![Value::Null; 9]});
    let ready = json!({"sourcePreview":{"status":"ready","scene":{"frames":[{},{}]}}});
    let single = json!({"sourcePreview":{"status":"ready","scene":{"frames":[{}]}}});
    let failed = json!({"sourcePreview":{"status":"failed","scene":{"frames":[{},{}]}}});
    let native = json!({"nativeSource":{"name":"Home"}});
    for (cells, nodes, shown) in [
        (json!([drawn, drawn]), json!([]), true),
        (json!([]), json!([ready, ready]), true),
        (json!([]), json!([native, native]), true),
        (json!([drawn, short]), json!([ready, native]), false),
        (json!([]), json!([ready, single, failed]), false),
        (Value::Null, Value::Null, false),
    ] {
        let graph = json!({"cells":cells,"nodes":nodes});
        assert_eq!(
            export::content(&graph, list(&graph, "cells"), "fixture").is_ok(),
            shown,
            "{graph}"
        );
    }
}

#[test]
fn both_sizes_execute_every_screen_within_a_deadline() {
    let path = Path::new("model.json");
    for (size, width) in crate::VIEWPORTS.into_iter().zip(["390", "1440"]) {
        let command = export::expand_command(
            Path::new("dui"),
            path,
            Path::new("out.json"),
            size,
            "/home/a",
        );
        let args: Vec<_> = command.get_args().filter_map(|arg| arg.to_str()).collect();
        assert!(args.contains(&"--execute") && args.contains(&"--all-screens"));
        assert!(args.windows(2).any(|pair| pair == ["--width", width]));
    }
    for (screens, seconds) in [(1, 300), (5, 450), (10, 900), (100, 900)] {
        assert_eq!(export::deadline(screens), Duration::from_secs(seconds));
    }
}

#[test]
fn execution_counts_must_cover_every_screen() {
    let counts = |executed: i64, unverified: i64, fallback: i64| json!({"execution":{"executed":executed,"unverified":unverified,"staticFallback":fallback}});
    for good in [counts(0, 0, 1), counts(1, 0, 0), counts(1, 1, 0)] {
        assert!(export::diagnostics(&good, 1).is_ok(), "{good}");
    }
    for bad in [
        json!({"screens":1}),
        json!({"execution":{"executed":1,"unverified":0}}),
        counts(0, 1, 1),
        counts(1, 0, 1),
        counts(0, 0, 0),
        counts(1, -1, 0),
    ] {
        assert!(export::diagnostics(&bad, 1).is_err(), "{bad}");
    }
}
