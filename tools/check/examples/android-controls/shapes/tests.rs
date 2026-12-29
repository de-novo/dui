use super::*;
fn archive() -> PathBuf {
    root().join(".github/pr-evidence/android-shapes")
}
fn saved() -> Result<tempfile::TempDir> {
    let tmp = tempfile::tempdir()?;
    for name in ["results.json", "variants.json", "resets.json"] {
        fs::copy(archive().join(name), tmp.path().join(name))?;
    }
    Ok(tmp)
}
#[test]
fn observations_and_local_tables_are_byte_identical() -> Result<()> {
    let tmp = saved()?;
    audit::findings(tmp.path())?;
    for file in [
        "candidates.tsv",
        "reset-controls.tsv",
        "findings.json",
        "host.tsv",
    ] {
        assert!(
            fs::read(tmp.path().join(file))? == fs::read(archive().join(file))?,
            "{file}"
        );
    }
    for file in ["results.json", "variants.json", "resets.json"] {
        let path = tmp.path().join(file);
        let input = read(&path)?;
        wire::write(&path, list(&input)?, file == "variants.json")?;
        assert!(fs::read(path)? == fs::read(archive().join(file))?, "{file}");
    }
    Ok(())
}
#[test]
fn absent_duplicate_or_changed_basis_cannot_borrow_another_arm() -> Result<()> {
    let tmp = saved()?;
    let file = tmp.path().join("variants.json");
    let mut rows: Vec<V> = serde_json::from_slice(&fs::read(&file)?)?;
    save(&file, &&rows[1..])?;
    assert!(audit::findings(tmp.path()).is_err());
    let old = rows[0].clone();
    rows[0] = rows[1].clone();
    save(&file, &rows)?;
    assert!(audit::findings(tmp.path()).is_err());
    rows[0] = old;
    let trial = rows
        .iter_mut()
        .find(|r| r["name"] == "clip_two" && r["form"] == "length:cap")
        .expect("cap arm");
    trial["basis"] = json!(positive(&trial["basis"])? + 1.);
    save(&file, &rows)?;
    audit::findings(tmp.path())?;
    let mut wanted = read(archive().join("findings.json"))?;
    assert!(
        wanted
            .as_object_mut()
            .expect("findings")
            .remove("style.overflowClipRadius=length:cap")
            .is_some()
    );
    assert_eq!(read(tmp.path().join("findings.json"))?, wanted);
    Ok(())
}
#[test]
fn source_and_reset_programs_match_the_pre_migration_inputs() -> Result<()> {
    // Independently recorded from the two generators and all model file hashes at 05c6f8377.
    for (reset, expected) in [
        (
            false,
            "a894ef8895074f529bf5dc95786ab14092f5cf8285265c9a7c4a2ca3d1ce7bcb",
        ),
        (
            true,
            "776d7eb8d343dfe6ce2127790d4c33a306fbe0981f1599167a923f26dc2f0978",
        ),
    ] {
        let tmp = tempfile::tempdir()?;
        resources(tmp.path(), reset)?;
        assert_eq!(hash(&fs::read(tmp.path().join("shapes.tsv"))?), expected);
        assert!(resources(tmp.path(), reset).is_err());
    }
    let mut digest = Sha256::new();
    for screen in &WINDOWS[..2] {
        for c in cases() {
            let doc = document(&c, *screen)?;
            digest.update(word(&doc["files"][0]["sha256"])?);
            let group: Vec<_> = cases().into_iter().filter(|a| a.kind == c.kind).collect();
            assert_eq!(group.len(), if c.kind == "size" { 5 } else { 4 });
            if c.phase != "omitted" {
                let omitted = group
                    .iter()
                    .find(|a| a.phase == "omitted")
                    .expect("omission");
                let absent = document(omitted, *screen)?;
                assert_ne!(field(&doc), field(&absent));
                assert_eq!(
                    remove(&doc, c.property, "length:dp")["components"][0]["root"],
                    absent["components"][0]["root"]
                );
            }
        }
        for c in originals() {
            for &stroke in c.widths() {
                let doc = resets::reference(&c, *screen, stroke)?;
                digest.update(word(&doc["files"][0]["sha256"])?);
                for &form in c.resets() {
                    let (copy, off) = resets::reset(&doc, &c, form)?;
                    assert_ne!(copy, off);
                    if form == "auto" {
                        assert_eq!(off, doc);
                    }
                }
            }
        }
    }
    assert_eq!(
        format!("{:x}", digest.finalize()),
        "0106e9748d848353ccb475dcd771479550879ecc20af15c2b3e07584c9efbd8b"
    );
    Ok(())
}
#[test]
fn deletion_and_reset_failures_remain_distinct() -> Result<()> {
    let row = json!({"form":"length:dp","direct":0,"removed":0,"effect":36,"reasons":[]});
    assert!(audit::variant_reasons(&row, &json!(36))?.is_empty());
    for (key, value) in [
        ("removed", json!(1)),
        ("direct", json!(1)),
        ("effect", json!(0)),
        ("effect", json!(35)),
        ("form", json!("length:cap")),
        ("collision", json!(true)),
        ("reasons", json!(["missing face"])),
    ] {
        let mut bad = row.clone();
        bad[key] = value;
        assert!(!audit::variant_reasons(&bad, &json!(36))?.is_empty());
    }
    let mut negative = row;
    negative["form"] = json!("length:cap");
    negative["basis"] = json!(-1);
    assert!(!audit::variant_reasons(&negative, &json!(36))?.is_empty());
    let reset = json!({"strokeCase":false,"issues":[],"direct":0,"removed":0,"sourceError":0,"alternateError":0,"omissionError":0,"effect":36,"sdkEffect":36,"wrong":36,"baseChange":72});
    assert!(audit::reset_reasons(&reset)?.is_empty());
    for (key, value) in [
        ("strokeCase", json!(true)),
        ("removed", json!(1)),
        ("wrong", json!(0)),
        ("effect", json!(0)),
        ("sdkEffect", json!(35)),
        ("issues", json!(["missing attribute"])),
    ] {
        let mut bad = reset.clone();
        bad[key] = value;
        assert!(!audit::reset_reasons(&bad)?.is_empty());
    }
    Ok(())
}
