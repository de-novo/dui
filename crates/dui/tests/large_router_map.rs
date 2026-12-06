use dui_core::source_model as m;
use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

fn fixture_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/large-router")
}

#[test]
fn large_router_fixture_maps_without_browser_and_degrades_mutated_locals() {
    let temp = tempfile::tempdir().expect("temp home");
    let output = Command::new(env!("CARGO_BIN_EXE_dui"))
        .args(["map", fixture_dir().to_str().expect("utf8 path")])
        .env("HOME", temp.path())
        .env("DUI_CHROMIUM", temp.path().join("no-browser"))
        .output()
        .expect("run dui map");
    assert!(
        output.status.success(),
        "dui map failed: status={:?}\nstderr={}\nstdout={}",
        output.status,
        String::from_utf8_lossy(&output.stderr),
        String::from_utf8_lossy(&output.stdout),
    );

    let report: Value = serde_json::from_slice(&output.stdout).expect("map report json");
    assert!(
        report["browser"].is_null(),
        "default dui map must not launch a browser: {report}"
    );
    let artifact_dir = PathBuf::from(report["output"].as_str().expect("output directory"));
    let model_bytes = fs::read(artifact_dir.join("source-model.json")).expect("source-model.json");
    let model: m::SourceModel = serde_json::from_slice(&model_bytes).expect("parse source model");
    m::validate(&model).expect("extracted source model validates");

    assert!(
        !model.screens.is_empty(),
        "expected at least one screen from large-router fixture"
    );
    assert!(
        model.components.iter().any(|c| c.name == "StatusPage"),
        "expected healthy page components to survive"
    );

    let stacked_bars = model
        .components
        .iter()
        .find(|c| c.name == "StackedBars")
        .expect("StackedBars component");
    for slot_name in ["offset", "inlineOffset", "rects"] {
        let slot = stacked_bars
            .slots
            .iter()
            .find(|s| s.name == slot_name)
            .expect(slot_name);
        assert!(
            slot.initial.is_none(),
            "StackedBars.{slot_name} must remain unresolved: {:?}",
            slot.initial
        );
    }

    let summary_stats = model
        .components
        .iter()
        .find(|c| c.name == "SummaryStats")
        .expect("SummaryStats component");
    for slot_name in ["total", "values"] {
        let slot = summary_stats
            .slots
            .iter()
            .find(|s| s.name == slot_name)
            .expect(slot_name);
        assert!(
            slot.initial.is_none(),
            "SummaryStats.{slot_name} must remain unresolved: {:?}",
            slot.initial
        );
    }

    let mutation_diags: Vec<_> = model
        .diagnostics
        .iter()
        .filter(|d| d.code == "unrepresentable-mutation")
        .collect();
    assert!(
        mutation_diags.len() >= 4,
        "expected diagnostics for mutated locals in MetricsChart.tsx: {mutation_diags:?}"
    );
    assert!(
        mutation_diags.iter().all(|d| {
            d.location
                .as_ref()
                .is_some_and(|loc| loc.file == "src/components/MetricsChart.tsx" && loc.line > 0)
        }),
        "diagnostics must name file and location: {mutation_diags:?}"
    );
}
