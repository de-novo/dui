//! Check the pinned Home Assistant map without opening Xcode or starting a capture.
use crate::Result;
use serde_json::Value;
use std::{env, fs, io::Write, path::Path, process::ExitCode};

pub(super) fn run(args: &[String]) -> Result<ExitCode> {
    let [map, copy] = args else {
        return Err("usage: dui-check swift-map-summary <map> <graph-copy>".into());
    };
    check(
        Path::new(map),
        Path::new(copy),
        &env::var("HA_IOS_COMMIT")?,
        Path::new(&env::var_os("GITHUB_STEP_SUMMARY").ok_or("missing GITHUB_STEP_SUMMARY")?),
        std::io::stdout().lock(),
    )
}

fn check(
    map: &Path,
    copy: &Path,
    commit: &str,
    summary: &Path,
    mut output: impl Write,
) -> Result<ExitCode> {
    let run: Value = serde_json::from_slice(&fs::read(map)?)?;
    let path = Path::new(run["output"].as_str().ok_or("missing map output")?).join("graph.json");
    let graph: Value = serde_json::from_slice(&fs::read(&path)?)?;
    let nodes = graph["nodes"].as_array().ok_or("missing graph nodes")?;
    let limits = run["screenDiscovery"]["limitations"]
        .as_array()
        .ok_or("missing limitations")?;
    if nodes.iter().any(|n| n["nativeSource"].is_null()) {
        return Err("missing nativeSource".into());
    }
    let coverage = run
        .get("coverage")
        .filter(|v| !v.is_null())
        .ok_or("missing coverage")?;
    let attempted = &coverage["attempted"];
    let captures = match coverage.get("attempted") {
        None => "undefined".to_owned(),
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) if n.is_f64() => n.as_f64().ok_or("invalid count")?.to_string(),
        Some(value) => value.to_string(),
    };
    let mut report = format!(
        "home-assistant/iOS @ {:.7}: {} declarations, {} limitations, {captures} captures.\n\nFirst limitations:\n",
        commit,
        nodes.len(),
        limits.len(),
    );
    for limit in limits.iter().take(10) {
        report.push_str("- ");
        report.push_str(limit.as_str().ok_or("expected limitation text")?);
        report.push('\n');
    }

    // The workflow publishes the original graph even when discovery fails a check.
    output.write_all(report.as_bytes())?;
    fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(summary)?
        .write_all(report.as_bytes())?;
    fs::copy(path, copy)?;

    let passed = !limits
        .iter()
        .any(|l| l.as_str().is_none_or(|s| s.starts_with("xcodebuild")))
        && nodes.len() >= 200
        && nodes
            .iter()
            .any(|n| n["nativeSource"]["name"] == "OnboardingWelcomeView")
        && nodes.iter().all(|n| {
            n["nativeSource"]["source"]
                .as_str()
                .is_some_and(|s| !s.starts_with('/'))
        })
        && attempted.as_f64() == Some(0.0);
    Ok(if passed {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn summary_failure_leaves_the_graph_unpublished() -> Result {
        let dir = tempfile::tempdir()?;
        let map = dir.path().join("map.json");
        let copy = dir.path().join("copy.json");
        fs::write(dir.path().join("graph.json"), r#"{"nodes":[]}"#)?;
        fs::write(
            &map,
            json!({"output":dir.path(), "coverage":{"attempted":0},
            "screenDiscovery":{"limitations":[]}})
            .to_string(),
        )?;
        let mut log = Vec::new();
        // A directory cannot be opened for append. The console already has the report.
        assert!(check(&map, &copy, "5c5ad975", dir.path(), &mut log).is_err());
        assert!(log.ends_with(b"First limitations:\n"));
        assert!(!copy.exists());
        Ok(())
    }

    #[test]
    fn reports_and_copies_before_rejecting_the_map() -> Result {
        let dir = tempfile::tempdir()?;
        let map = dir.path().join("map.json");
        let copy = dir.path().join("copy.json");
        let summary = dir.path().join("summary");
        let mut nodes =
            vec![json!({"nativeSource":{"name":"Other","source":"App/View.swift"}}); 200];
        nodes[199]["nativeSource"]["name"] = json!("OnboardingWelcomeView");
        let mut limits = vec!["note"; 11];
        let verify = |nodes: &[Value], limits: &[&str], attempted: u32, expected| -> Result {
            let graph = serde_json::to_string_pretty(&json!({"nodes":nodes}))?;
            fs::write(dir.path().join("graph.json"), &graph)?;
            fs::write(
                &map,
                json!({
                    "output":dir.path(),"screenDiscovery":{"limitations":limits},
                    "coverage":{"attempted":attempted}
                })
                .to_string(),
            )?;
            fs::write(&summary, "previous\n")?;
            let mut log = Vec::new();
            assert_eq!(
                check(&map, &copy, "5c5ad975", &summary, &mut log)?,
                expected
            );
            let report = format!(
                "home-assistant/iOS @ 5c5ad97: {} declarations, 11 limitations, {attempted} captures.\n\nFirst limitations:\n{}",
                nodes.len(),
                "- note\n".repeat(10)
            );
            assert_eq!(log, report.as_bytes());
            assert_eq!(fs::read_to_string(&summary)?, format!("previous\n{report}"));
            assert_eq!(fs::read_to_string(&copy)?, graph);
            fs::remove_file(&copy)?;
            Ok(())
        };
        verify(&nodes, &limits, 0, ExitCode::SUCCESS)?;
        verify(&nodes[1..], &limits, 0, ExitCode::FAILURE)?;
        verify(&nodes, &limits, 1, ExitCode::FAILURE)?;
        limits[10] = "xcodebuild failed";
        verify(&nodes, &limits, 0, ExitCode::FAILURE)?;
        limits[10] = "note";
        nodes[0]["nativeSource"]["source"] = json!("/checkout/View.swift");
        verify(&nodes, &limits, 0, ExitCode::FAILURE)?;
        nodes[0]["nativeSource"]["source"] = json!("View.swift");
        nodes[199]["nativeSource"]["name"] = json!("Other");
        verify(&nodes, &limits, 0, ExitCode::FAILURE)
    }
}
