//! Replay declared transitions in Chrome and keep the verdict of each edge (#31).
use super::{Case, Path, Result, Value, array, fs, hosts, json, path, read, string};

const VERIFIED: [u64; 2] = [375, 1280];

pub(super) fn check(c: &Case) -> Result<Value> {
    c.toggle()?;
    fs::write(
        c.site.join("main.tsx"),
        include_str!("transitions/main.tsx"),
    )?;
    let manifest = c.manifest(serde_json::from_str(include_str!("transitions/dui.json"))?)?;
    let (site, manifest) = (path(&c.site), path(&manifest));
    let captured = c.run(&["run", site, manifest])?;
    let run = string(&captured["output"]);
    let report = c.run(&["transitions", site, manifest, run])?;
    let input = json!({"project":site,"manifest":manifest,"runDir":run});
    assert_eq!(report, hosts::mcp(c, "transitions", input)?);
    let summary = &report["summary"];
    for (key, count) in [
        ("total", 4),
        ("verified", 2),
        ("extracted", 1),
        ("inferred", 1),
        ("failed", 2),
    ] {
        assert_eq!(summary[key], count, "{key} in {summary}");
    }
    for (from, to, provenance, failure) in [
        ("/order", "/confirm", "verified", None),
        ("/confirm", "/cancelled", "verified", None),
        ("/order", "/help", "extracted", Some("destination-mismatch")),
        ("/confirm", "/help", "inferred", Some("selector-not-found")),
    ] {
        let edge = array(&report["transitions"])
            .iter()
            .find(|edge| edge["from"] == from && edge["to"] == to)
            .ok_or_else(|| format!("no transition {from} {to}: {report}"))?;
        assert_eq!(edge["provenance"], provenance, "{edge}");
        assert_eq!(edge["replayVerified"], failure.is_none(), "{edge}");
        if let Some(reason) = failure {
            let text = edge["failedWidths"]["375"].as_str().unwrap_or_default();
            assert!(text.contains(reason), "{edge}");
        } else {
            assert_eq!(edge["confirmedWidths"], json!(VERIFIED), "{edge}");
        }
    }
    assert!(Path::new(run).join("transitions.json").exists());
    let graph = read(Path::new(run).join("graph.json"))?;
    assert!(
        array(&graph["edges"]).iter().any(|edge| {
            edge["source"] == "route:/order"
                && edge["target"] == "route:/confirm"
                && edge["provenance"] == "verified"
                && edge["replayVerified"] == true
        }),
        "{}",
        graph["edges"]
    );
    Ok(json!({"ok":true,"summary":summary,"cliMcpParity":true}))
}
