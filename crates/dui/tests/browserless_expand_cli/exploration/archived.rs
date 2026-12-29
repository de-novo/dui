//! The input layer captured by map also drives search and path restoration.
use super::{App, Command, PathBuf, Value, fs, json, report_json};

#[test]
fn archived_replay_survives_removing_the_profile_but_rejects_changed_samples() {
    let app = App::build();
    let home = app.root.path();
    let project = home.join("dist");
    let profile = project.join("dui.json");
    let mut inputs = app.inputs;
    inputs["states"]["default"]["execution"]["replay"]["steps"]
        .as_array_mut()
        .expect("steps")
        .pop();
    fs::write(&profile, json!({"sourceInputs":inputs}).to_string()).expect("profile");
    let mapped = Command::new(env!("CARGO_BIN_EXE_dui"))
        .env("HOME", home)
        .args(["--offline", "map"])
        .arg(&project)
        .output()
        .expect("map");
    let report: Value = serde_json::from_slice(&mapped.stdout).expect("summary");
    assert!(mapped.status.success(), "{report}");
    let run = PathBuf::from(report["output"].as_str().expect("archive"));
    let archived = run.join("source-inputs.json");
    fs::remove_file(profile).expect("remove live declaration");

    let expand = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_dui"))
            .env("HOME", home)
            .current_dir(home)
            .args(["--offline", "expand"])
            .arg(run.join("source-model.json"))
            .args([
                "--component",
                "index.html#document",
                "--execute",
                "--width",
                "390",
                "--height",
                "844",
            ])
            .args(args)
            .output()
            .expect("expand")
    };
    let search = expand(&[
        "--explore",
        "--explore-depth",
        "1",
        "--explore-runs",
        "3",
        "--out",
        "paths.json",
    ]);
    assert!(
        search.status.success(),
        "{}",
        String::from_utf8_lossy(&search.stdout)
    );
    let graph = report_json(&home.join("paths.json"));
    assert_eq!(
        graph["replays"][2]["trace"]["pages"][5]["requests"][0]["httpStatus"],
        200
    );
    let restore = [
        "--replay",
        "paths.json",
        "--replay-id",
        "r2",
        "--out",
        "page.json",
    ];
    let success = expand(&restore);
    let result: Value = serde_json::from_slice(&success.stdout).expect("restored");
    assert_eq!(result["replay"]["matched"], true, "{result}");
    let previous = fs::read(home.join("page.json")).expect("model");
    let mut saved = report_json(&archived);
    saved["states"]["default"]["execution"]["replay"]["steps"][1]["value"] = json!("different");
    fs::write(archived, saved.to_string()).expect("save changed inputs");
    let refused = expand(&restore);
    assert!(!refused.status.success());
    assert!(String::from_utf8_lossy(&refused.stdout).contains("replay-mismatch"));
    assert_eq!(
        fs::read(home.join("page.json")).expect("retained"),
        previous
    );
}
