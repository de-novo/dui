use serde_json::{Value, json};
use std::{env::consts::EXE_SUFFIX, fs, process::Command};

#[test]
fn executable_design_audit_requires_opt_in_and_captured_evidence()
-> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let root = temp.path();
    let project = root.join("project");
    fs::create_dir(&project)?;
    let plugins = ["zeta", "alpha"].map(|name| format!("{name}{EXE_SUFFIX}"));
    let compiled = Command::new("rustc")
        .args(["--edition", "2024"])
        .arg(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/design_audit_cli/checker.rs"
        ))
        .arg("-o")
        .arg(project.join(&plugins[0]))
        .status()?;
    assert!(compiled.success());
    fs::copy(project.join(&plugins[0]), project.join(&plugins[1]))?;

    let audit = |design: bool, code: i32| -> Value {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_dui"));
        cmd.current_dir(root)
            .env("HOME", root)
            .env("PATH", "")
            .args(["audit", "."]);
        if design {
            cmd.args(["--design", "project/dui.json"]);
        }
        let output = cmd.output().expect("run dui audit");
        assert_eq!(output.status.code(), Some(code), "{output:?}");
        serde_json::from_slice(&output.stdout).expect("CLI JSON")
    };
    let configure = |spec: &str| {
        fs::write(
            project.join("dui.json"),
            json!({"designSpec":spec,"plugins":plugins}).to_string(),
        )
    };
    let report = root.join("report.json");
    let response = project.join("response.json");
    let calls = project.join("calls");
    let rect = json!({"x":1,"y":2,"width":30,"height":40});
    let observation = json!({"renderTree":[{"id":"title","rect":rect}],
        "keyboard":{"returned":true},"dismissal":{"closed":true}});
    let cell = json!({"status":"verified","width":390,"state":"open","locale":"ko",
        "scenario":"menu","observation":observation});
    fs::write(
        &report,
        json!({"path":"/home","cells":[
            {"status":"unverified","reason":"pending","width":320,"observation":observation},
            cell, {"status":"verified","width":800,"observation":{"renderTree":[]}}
        ]})
        .to_string(),
    )?;
    configure("tokens.json")?;
    fs::write(project.join("tokens.json"), r#"{"size":32}"#)?;
    fs::write(&response, r#"{"findings":[]}"#)?;
    assert!(audit(false, 0).get("designAudit").is_none());
    assert!(!calls.exists());

    let missing = &audit(true, 5)["designAudit"];
    assert_eq!(missing["status"], "unverified");
    assert_eq!(missing["auditedCells"], 1);
    assert_eq!(missing["unverified"][0]["reason"], "pending");
    assert_eq!(missing["unverified"][1]["cell"]["index"], 2);
    assert_eq!(fs::read_to_string(&calls)?, "zeta\nalpha\n");
    let input = |name: &str| -> Value {
        serde_json::from_slice(&fs::read(project.join(name)).expect("checker input"))
            .expect("JSON input")
    };
    let location = json!({"index":1,"path":"/home","width":390,"state":"open","locale":"ko","scenario":"menu"});
    let mut expected = location.clone();
    expected["version"] = json!(1);
    expected["designSpec"] = json!({"path":"tokens.json","content":{"size":32}});
    for key in ["renderTree", "keyboard", "dismissal"] {
        expected[key] = observation[key].clone();
    }
    assert_eq!(input("zeta.json"), expected);
    assert_eq!(input("alpha.json"), expected);

    let mut result = json!({"findings":[{"rule":"size","severity":"warning","nodeId":"title",
        "rect":rect,"summary":"Too narrow","measured":30,"expected":32}]});
    fs::write(&response, result.to_string())?;
    let drift = &audit(true, 5)["designAudit"];
    assert_eq!(drift["status"], "findings");
    for (i, plugin) in plugins.iter().enumerate() {
        assert_eq!(drift["findings"][i]["plugin"], plugin.as_str());
        assert_eq!(drift["findings"][i]["cell"], location);
    }
    result["findings"][0]["rect"]["x"] = json!(99);
    fs::write(&response, result.to_string())?;
    assert!(
        audit(true, 3)["reason"]
            .as_str()
            .is_some_and(|s| s.contains("captured node evidence"))
    );

    fs::write(&report, json!({"cells":[cell]}).to_string())?;
    fs::write(&response, r#"{"findings":[]}"#)?;
    configure("DESIGN.md")?;
    fs::write(project.join("DESIGN.md"), "# Size\n")?;
    assert_eq!(audit(true, 0)["designAudit"]["status"], "passed");
    assert_eq!(input("alpha.json")["designSpec"]["content"], "# Size\n");

    configure("../report.json")?;
    fs::remove_file(&calls)?;
    audit(true, 2);
    assert!(!calls.exists());
    Ok(())
}
