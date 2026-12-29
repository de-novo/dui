//! Test archived evidence and executable checker protocol against a real run.
use super::{Case, Result, Value, array, copy, env, fs, json, path, read, string};
use std::path::Path;

pub(super) fn plugin() -> Result<()> {
    let request: Value = serde_json::from_reader(std::io::stdin())?;
    assert_eq!(request["version"], 1);
    if Path::new("invented").try_exists()? {
        println!("{}", json!({"findings":[{"nodeId":"invented"}]}));
        return Ok(());
    }
    assert_eq!(
        request["designSpec"]["content"],
        fs::read_to_string("expected.txt")?
    );
    println!("{}", json!({"findings":[]}));
    Ok(())
}

pub(super) fn check(c: &Case) -> Result<Value> {
    copy(Path::new("examples/design-audit"), &c.site)?;
    let config = c.site.join("dui.json");
    let manifest = read(&config)?;
    let file = string(&manifest["designSpec"]);
    let spec_path = c.site.join(file);
    let mut spec = read(&spec_path)?;
    let rule = spec["rules"][0].clone();
    let key = string(&rule["token"]);
    let token = string(&spec["tokens"][key]).to_owned();
    let changed = format!("#{:06x}", u32::from_str_radix(&token[1..], 16)? ^ 0xffffff);
    let capture = || c.run(&["run", path(&c.site), path(&config)]);
    let audit =
        |run: &str, code| c.invoke("home", &["audit", run, "--design", path(&config)], code);
    let baseline = capture()?;
    let passed = &audit(string(&baseline["output"]), 0)?["designAudit"];
    assert_eq!(passed["status"], "passed");
    assert_eq!(passed["auditedCells"], array(&manifest["widths"]).len());
    assert_eq!(passed["findings"], json!([]));
    let html = c.site.join("index.html");
    fs::write(
        &html,
        fs::read_to_string(&html)?.replacen(&token, &changed, 1),
    )?;
    let drifted = capture()?;
    let run = string(&drifted["output"]);
    let archived = read(Path::new(run).join("report.json"))?;
    let cells = array(&archived["cells"]);
    let drift = &c.invoke(
        "home",
        &["audit", run, "--design", path(&config), "--goal", "100"],
        5,
    )?["designAudit"];
    assert_eq!(drift["status"], "findings");
    let findings = array(&drift["findings"]);
    assert_eq!(findings.len(), cells.len());
    let mut evidence = Vec::new();
    for (f, cell) in findings.iter().zip(cells) {
        let node = array(&cell["observation"]["renderTree"])
            .iter()
            .find(|n| n["tag"] == rule["tag"])
            .expect("measured node");
        assert_eq!(f["cell"]["width"], cell["width"]);
        assert_eq!(f["nodeId"], node["id"]);
        assert_eq!(f["rect"], node["rect"]);
        assert_eq!(f["measured"], node["style"][string(&rule["property"])]);
        assert_eq!(f["expected"], token);
        assert_eq!(f["specRef"], format!("{file}#/rules/0"));
        evidence
            .push(json!({"nodeId":f["nodeId"],"expected":f["expected"],"measured":f["measured"]}));
    }
    let checker = format!("check-text{}", env::consts::EXE_SUFFIX);
    fs::copy(env::current_exe()?, c.site.join(&checker))?;
    let markdown = c.site.join("markdown.json");
    for file in ["DESIGN.md", "expected.txt"] {
        fs::write(c.site.join(file), format!("# Action color\n{token}"))?;
    }
    fs::write(
        &markdown,
        json!({"designSpec":"DESIGN.md","plugins":[checker]}).to_string(),
    )?;
    assert_eq!(
        c.run(&["audit", run, "--design", path(&markdown)])?["designAudit"]["status"],
        "passed"
    );
    spec["tokens"][key] = json!(changed);
    fs::write(&spec_path, spec.to_string())?;
    assert_eq!(audit(run, 0)?["designAudit"]["status"], "passed");
    spec["rules"][0]["property"] = json!("missingMeasurement");
    fs::write(&spec_path, spec.to_string())?;
    let missing = &audit(run, 5)?["designAudit"];
    assert_eq!(missing["status"], "unverified");
    assert_eq!(array(&missing["unverified"]).len(), cells.len());
    let mut invalid = manifest.clone();
    invalid["plugins"] = json!([checker]);
    fs::write(c.site.join("invented"), "")?;
    fs::write(&config, invalid.to_string())?;
    assert!(string(&audit(run, 3)?["reason"]).contains("captured node evidence"));
    assert!(c.run(&["audit", run])?.get("designAudit").is_none());
    let incomplete = c.dir.path().join("incomplete");
    fs::create_dir(&incomplete)?;
    let mut empty = cells.to_vec();
    for cell in &mut empty {
        cell["observation"] = json!({});
    }
    fs::write(
        incomplete.join("report.json"),
        json!({"cells":empty}).to_string(),
    )?;
    let unavailable = &audit(path(&incomplete), 5)?["designAudit"];
    assert_eq!(unavailable["auditedCells"], 0);
    assert_eq!(array(&unavailable["unverified"]).len(), cells.len());
    Ok(
        json!({"baseline":passed["status"],"drift":evidence,"updatedTokens":"passed","missingMeasurement":missing["status"]}),
    )
}
