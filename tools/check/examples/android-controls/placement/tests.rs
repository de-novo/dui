use super::*;

#[test]
fn one_xml_attribute_per_arm() -> Result<()> {
    let mut files = BTreeMap::new();
    for c in cases()? {
        assert_ne!(c.values[0], c.values[1]);
        let mut normalized = BTreeSet::new();
        for i in 0..3 {
            let (id, xml, bitmap) = c.variant(i)?;
            let text = bitmap.as_ref().unwrap_or(&xml);
            assert!(!text.contains('$'));
            let mut original = text.clone();
            if i < 2 {
                let needle = format!("android:{}=\"{}\"", c.input, c.values[i]);
                assert_eq!(text.matches(&needle).count(), 1);
                original = original.replacen(&needle, "", 1);
            }
            normalized.insert(original);
            assert!(files.insert(format!("layout/{id}.xml"), xml).is_none());
            if let Some(drawable) = bitmap {
                files.insert(format!("drawable/{id}.xml"), drawable);
            }
        }
        assert_eq!(normalized.len(), 1, "{}", c.id);
    }
    assert_eq!(files.len(), 189);
    // SHA-256 over sorted relative paths and XML bytes from the previous generator at 05c6f8377.
    let mut digest = Sha256::new();
    for (name, xml) in files {
        digest.update(name);
        digest.update([0]);
        digest.update(xml);
        digest.update([0]);
    }
    assert_eq!(
        format!("{:x}", digest.finalize()),
        "80895dfc5e438238ed7ab2ad48e513cb9020f527c0afc3087d90deb65d9ffd79"
    );
    Ok(())
}
#[test]
fn wrong_or_identical_controls_cannot_pass() -> Result<()> {
    let sdk = ["a", "b", "c"].map(|s| s.repeat(64));
    let all: Vec<_> = sdk
        .iter()
        .enumerate()
        .map(|(i, s)| json!({"diff":0,"wrong":if i==2{3}else{2},"issues":[],"model":s,"rgba":s}))
        .collect();
    let row = json!({"key":"390x844/1","id":"example","change":[2,3,4],"sdk":sdk,"all":all});
    assert!(audit::failures(&row)?.is_empty());
    let mut bad = row.clone();
    bad["all"][2]["issues"] = json!(["unresolved"]);
    assert_eq!(audit::failures(&bad)?, ["diagnostic"]);
    let mut bad = row.clone();
    bad["all"][1]["rgba"] = json!(sdk[0]);
    bad["all"][1]["diff"] = json!(2);
    bad["all"][1]["wrong"] = json!(0);
    assert_eq!(
        audit::failures(&bad)?,
        ["pixel mismatch", "wrong control matches"]
    );
    let mut bad = row.clone();
    bad["sdk"][2] = json!(sdk[0]);
    bad["all"][2]["rgba"] = json!(sdk[0]);
    bad["change"] = json!([2, 0, 2]);
    bad["all"][2]["wrong"] = json!(0);
    assert_eq!(
        audit::failures(&bad)?,
        ["omission matches original", "wrong control matches"]
    );
    let mut bad = row.clone();
    bad["all"][0]["wrong"] = json!(0);
    assert!(audit::failures(&bad).is_err());
    assert!(audit::inventory(&[row]).is_err());
    Ok(())
}
#[test]
fn archived_windows_and_baseline_agree() -> Result<()> {
    let dir = root().join(".github/pr-evidence/android-placement");
    audit::regression(&dir)?;
    let tmp = tempfile::tempdir()?;
    let file = dir.join("results.json");
    let out = tmp.path().join("results.json");
    wire::write(&out, list(&read(&file)?)?, false)?;
    assert!(fs::read(file)? == fs::read(out)?);
    Ok(())
}
fn value<'a>(node: &'a V, p: &str) -> &'a V {
    let mut found = node["style"]
        .as_array()
        .expect("style")
        .iter()
        .filter(|d| d["property"] == p);
    let v = found.next().map_or(&V::Null, |d| &d["value"]["value"]);
    assert!(found.next().is_none());
    v
}
#[test]
fn parent_edges_gravity_padding_and_baselines() -> Result<()> {
    let cases = cases()?;
    let xml = |name: &str, i| {
        cases
            .iter()
            .find(|c| c.id == name)
            .expect("case")
            .variant(i)
            .expect("input")
            .1
    };
    let mut inputs = vec![
        xml("relative_toendof", 2),
        xml("relative_toendof", 0).replace("@id/a", "@id/missing"),
        xml("stack_rtl", 2),
        xml("frame_margins", 0),
        xml("frame_margins", 1),
        xml("baseline_image", 0),
        xml("baseline_image", 2),
    ];
    for name in [
        "clip_framelayout",
        "clip_linearlayout",
        "clip_relativelayout",
    ] {
        inputs.extend([
            xml(name, 0),
            xml(name, 2),
            xml(name, 0).replace("\"false\"", "\"@bool/unknown\""),
        ]);
    }
    let calls: Vec<_> = inputs
        .iter()
        .map(|s| json!(["androidLayout",["host",s,{"direction":"ltr"}]]))
        .collect();
    let replies = batch(&calls)?
        .iter()
        .map(|r| serde_json::from_str::<V>(r.get()))
        .collect::<serde_json::Result<Vec<_>>>()?;
    let expected = [
        "left = parent.left + 36, top = parent.top + 26",
        "left = parent.left + 90, top = parent.top + 60",
        "left = parent.left, top = parent.top",
    ];
    for (i, s) in expected.iter().enumerate() {
        assert_eq!(
            value(&replies[0][i + 1], "edgeConstraint"),
            &json!(format!("\"{s}\""))
        );
    }
    assert!(!list(&replies[1][3]["unresolvedStyle"])?.is_empty());
    assert!(value(&replies[1][3], "edgeConstraint").is_null());
    assert_eq!(value(&replies[2][0], "display"), "grid");
    for node in &list(&replies[2])?[1..] {
        for p in ["gridRowStart", "gridColumnStart"] {
            assert_eq!(value(node, p), 1);
        }
    }
    for (p, n) in [
        "marginStart",
        "marginEnd",
        "marginTop",
        "marginBottom",
        "left",
        "top",
    ]
    .into_iter()
    .zip([8, 4, 6, 2, 2, 2])
    {
        assert_eq!(value(&replies[3][1], p), n);
    }
    for p in ["left", "top"] {
        assert!(value(&replies[4][1], p).is_null());
    }
    assert_eq!(value(&replies[5][2], "alignSelf"), "baseline");
    assert_eq!(value(&replies[5][2], "firstBaselineOffset"), 6);
    assert!(value(&replies[6][2], "alignSelf").is_null());
    for group in replies[7..].as_chunks::<3>().0 {
        assert_eq!(value(&group[0][0], "overflowClipBox"), "padding-box");
        assert_eq!(value(&group[1][0], "overflowClipBox"), "content-box");
        assert!(!list(&group[2][0]["unresolvedStyle"])?.is_empty());
        assert!(value(&group[2][0], "overflowClipBox").is_null());
    }
    Ok(())
}

#[test]
fn converter_preserves_every_node_digest_and_bitmap_gap() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    controls::write(tmp.path())?;
    let data = convert_all(tmp.path(), &cases()?)?;
    let archive = read(root().join(".github/pr-evidence/android-placement/results.json"))?;
    assert_eq!(data.inputs.len(), 177);
    assert_eq!(data.missing.len(), 6);
    for row in list(&archive)? {
        for (phase, measurement) in PHASES.into_iter().zip(list(&row["all"])?) {
            let id = format!("{}_{phase}", word(&row["id"])?);
            if measurement.get("error").is_some() {
                assert!(data.missing.contains(&id), "{id}");
            } else {
                assert_eq!(data.hashes[&id], measurement["model"], "{id}");
                let mut issues = vec![];
                problems(&data.inputs[&id].0["node"], &mut issues)?;
                assert!(list(&measurement["issues"])?.starts_with(&issues));
            }
        }
    }
    Ok(())
}
