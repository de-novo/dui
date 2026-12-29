use super::*;

fn input() -> Value {
    json!({
        "width":430,
        "designSpec":{"content":serde_json::from_slice::<Value>(RULES).expect("viewer rules")},
        "renderTree":[
            {"id":"root", "tag":"p","text":"Go😀123456789"},
            {"id":"a","parentId":"root","tag":"a","text":"Go","rect":{"width":12,"height":12}},
            {"id":"b","role":"button","text":" /private/scratch ","rect":{"width":23.5,"height":24}},
            {"id":"c","role":"link","text":"C","rect":{"width":24,"height":24}},
            {"id":"d","tag":"button","rect":{"width":0,"height":12}},
        ],
    })
}

#[test]
fn scope_paths_and_targets_to_measured_controls() -> Result {
    let mut input = input();
    let report = check(&input)?;
    let findings = report["findings"].as_array().expect("findings");
    assert_eq!(findings.len(), 2);
    assert_eq!(findings[0]["rule"], "local-path");
    assert_eq!(findings[0]["measured"], "/private/scratch");
    assert_eq!(findings[1]["rule"], "tap-target");
    assert_eq!(findings[1]["measured"], "23.5 × 24");
    assert_eq!(findings[1]["nodeId"], "b");
    assert_eq!(
        report["unverified"]
            .as_array()
            .expect("missing evidence")
            .len(),
        1
    );
    input["renderTree"][0]["text"] = json!("Go😀12345678");
    assert_eq!(check(&input)?["findings"][0]["nodeId"], "a");
    input["width"] = json!(431);
    assert_eq!(
        check(&input)?["findings"]
            .as_array()
            .expect("findings")
            .len(),
        1
    );
    Ok(())
}

#[test]
fn staged_executable_and_rules_belong_to_the_manifest() -> Result {
    let temp = tempfile::tempdir()?;
    let root = temp.path().join("checker");
    let path = stage(&root)?;
    let manifest: Value = serde_json::from_slice(&fs::read(path)?)?;
    let resolve = |name: &Value| -> Result<PathBuf> {
        let file = root
            .join(name.as_str().ok_or("not a string")?)
            .canonicalize()?;
        assert!(file.is_file() && file.starts_with(root.canonicalize()?));
        Ok(file)
    };
    assert_eq!(fs::read(resolve(&manifest["designSpec"])?)?, RULES);
    assert_eq!(manifest["plugins"].as_array().expect("plugins").len(), 1);
    let binary = resolve(&manifest["plugins"][0])?;
    assert_eq!(
        fs::metadata(binary)?.len(),
        fs::metadata(env::current_exe()?)?.len()
    );
    assert!(stage(&root).is_err());
    Ok(())
}
