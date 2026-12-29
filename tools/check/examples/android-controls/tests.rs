use super::*;

#[test]
fn layouts_and_drawables_match_the_retained_inputs() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let res = lengths()?;
    res.write(dir.path())?;
    assert!(res.write(dir.path()).is_err());
    assert_eq!(res.layouts.len(), 27);
    assert_eq!(
        groups()
            .iter()
            .map(|g| g.property)
            .collect::<BTreeSet<_>>()
            .len(),
        7
    );
    let archive = root().join(ARCHIVE).join("source");
    let files = ledger::fingerprints(&archive)?;
    assert_eq!(
        files,
        read(root().join("rules/controls/measured/android-lengths.v1.json"))?["inputs"]
    );
    let keys = files.as_object().expect("fingerprints");
    assert_eq!(keys.keys().filter(|k| k.ends_with(".png")).count(), 108);
    for key in keys.keys() {
        if let Some(relative) = key.strip_prefix("res/") {
            assert_eq!(
                fs::read(dir.path().join(relative))?,
                fs::read(archive.join(key))?
            );
        }
    }
    for g in groups() {
        let xml = if let Some(file) = g.drawable {
            fs::read_to_string(root().join(RES).join(format!("drawable/{file}.xml")))?
        } else {
            fs::read_to_string(root().join(RES).join(format!("layout/{}.xml", g.layout)))?
        };
        let [original, alternate, omitted] = variants(&xml, g)?;
        assert_eq!(original, xml);
        assert!(alternate.contains(&format!("android:{}=\"{}\"", g.attr, g.alternate)));
        assert!(variants(&omitted, g).is_err());
        assert!(variants(&xml.repeat(2), g).is_err());
        assert!(variants(&alternate, g).is_err());
        let re = regex::Regex::new(&format!(r#"\s+android:{}="[^"]+""#, g.attr))?;
        assert_eq!(re.replace(&alternate, ""), omitted);
    }
    Ok(())
}

#[test]
fn sizing_baseline_binds_dependent_arrays_and_independent_strokes() -> Result<()> {
    let res = sizing()?;
    let dir = tempfile::tempdir()?;
    res.write(dir.path())?;
    let before = baseline(dir.path())?;
    assert_eq!(before.len(), 111);
    let padding = regex::Regex::new(r#" android:includeFontPadding="(true|false)""#)?;
    let mut fixed = 0;
    for (name, xml) in &res.layouts {
        let node = &before[name].0["node"];
        if !name.starts_with("invalid_") {
            assert!(node["unresolvedStyle"].is_null() || node["unresolvedStyle"] == json!([]));
        }
        if name.starts_with("fixed_") {
            fixed += 1;
            assert!(!xml.contains("autoSize"));
            let omitted = format!("{}_omitted", name.rsplit_once('_').expect("phase").0);
            assert_eq!(
                padding.replace(xml, "").as_ref(),
                word(&before[&omitted].0["xml"])?
            );
        }
    }
    assert_eq!(fixed, 12);
    for (kind, _, attr, _) in STROKES {
        let re = regex::Regex::new(&format!(r#"android:{attr}="[0-9]+dp""#))?;
        let set: BTreeSet<_> = TRIALS
            .iter()
            .map(|p| fs::read_to_string(dir.path().join(format!("drawable/{kind}_{p}.xml"))))
            .collect::<std::io::Result<_>>()?;
        assert_eq!(set.len(), 7);
        assert_eq!(
            set.iter()
                .map(|s| re.replace(s, ""))
                .collect::<BTreeSet<_>>()
                .len(),
            1
        );
    }
    fs::OpenOptions::new()
        .append(true)
        .open(dir.path().join("values/sizes.xml"))?
        .write_all(b"\n")?;
    assert!(
        baseline(dir.path())
            .expect_err("changed dependency")
            .to_string()
            .contains("resources differ")
    );
    Ok(())
}

#[test]
fn every_window_needs_visible_exact_controls() {
    let g = groups()[0];
    let rows: Vec<_> = WINDOWS
        .into_iter()
        .map(|(w, h, z)| {
            json!({
                "w":w, "h":h, "z":z, "layout":g.layout, "property":g.property,
                "direct":[0,0,0], "measured":[0,0,0], "deleted":0, "changed":[40,60,20]
            })
        })
        .collect();
    assert!(ledger::exact(&rows, g));
    assert!(!ledger::exact(&rows, groups()[1]));
    assert!(!ledger::exact(&rows[1..], g));
    let mut duplicate = rows.clone();
    duplicate.push(rows[0].clone());
    assert!(!ledger::exact(&duplicate, g));
    for (k, v) in [
        ("direct", json!([0, 0, 1])),
        ("deleted", json!(1)),
        ("changed", json!([30, 20, 8])),
        ("measured", json!([0, 1, 0])),
        ("measured", json!([])),
        ("z", json!(2)),
        ("error", V::Null),
    ] {
        let mut bad = rows.clone();
        bad[0][k] = v;
        assert!(!ledger::exact(&bad, g));
    }
}

#[test]
fn archived_cap_ratio_round_trips_without_a_one_ulp_change() -> Result<()> {
    let scores = read(root().join(ARCHIVE).join("scores.json"))?;
    let trial = list(&scores[0]["scores"])?
        .iter()
        .find(|r| r["p"] == "alternate" && r["unit"] == "cap")
        .expect("cap trial");
    assert_eq!(trial["basis"], 11.4375);
    let ratio = 12.0_f64 / 11.4375;
    assert_ne!(10491803278688525_u64 as f64 / 1e16, ratio);
    assert_eq!(number(&trial["value"])?.to_bits(), ratio.to_bits());
    Ok(())
}

fn effective(v: &mut V) {
    if let Some(map) = v.as_object_mut() {
        map.remove("from");
        for value in map.values_mut() {
            effective(value);
        }
    }
    if let Some(rows) = v.as_array_mut() {
        for value in rows {
            effective(value);
        }
    }
}

#[test]
fn authored_values_deletions_and_negative_face_controls() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let res = lengths()?;
    res.write(tmp.path())?;
    let inputs = convert(tmp.path(), &res, None)?;
    assert_eq!(inputs.len(), 27);
    for g in groups() {
        let mut removed = vec![];
        let mut amounts = vec![];
        for p in PHASES {
            let doc = model(&inputs, &g.name(p), WINDOWS[0])?;
            assert_eq!(doc["components"][0]["root"]["tag"], "div");
            if p == "omitted" {
                continue;
            }
            let value = specified(field(&doc), g.property)?;
            amounts.push(value.clone());
            let mut off = without(&doc, g.property)?;
            assert!(specified(field(&off), g.property).is_err());
            assert!(specified(field(&doc), g.property).is_ok());
            let mut tree = off["components"][0]["root"].take();
            effective(&mut tree);
            removed.push(tree);
        }
        assert_eq!(removed[0], removed[1]);
        assert_ne!(amounts[0]["value"], amounts[1]["value"]);
        assert_eq!(amounts[0]["unit"], amounts[1]["unit"]);
        assert_eq!(
            format!("{}{}", amounts[1]["value"], word(&amounts[1]["unit"])?),
            g.alternate
        );
    }
    // Replay actual SDK offsets against an independently specified metric context.
    let x = groups()
        .into_iter()
        .find(|g| g.property == "initialScrollOffsetX")
        .expect("X offset");
    let doc = context(model(&inputs, &x.name("original"), WINDOWS[0])?)?;
    let mut metrics = json!({"family":FACE, "size":18});
    for unit in UNITS {
        metrics[unit] = json!(9);
    }
    let mut report = json!({
        "open":[], "unresolved":[], "unrenderable":[], "texts":[],
        "boxes":[{"id":"layout.0", "width":120.0}],
        "fontUnits":{"root":metrics, "layout.0":metrics}
    });
    report["fontUnits"]["layout.0"]["size"] = json!(16);
    let choices = versions(&doc, x.property, &report)?;
    assert_eq!(choices.len(), 11);
    assert_eq!(choices[0].value, 3.);
    assert_eq!(choices[10].value, 22.5);
    assert_eq!(choices[10].off, without(&doc, x.property)?);
    report["boxes"][0]["width"] = json!(119);
    assert!(versions(&doc, x.property, &report).is_err());
    report["boxes"][0]["width"] = json!(120);
    report["fontUnits"]["layout.0"]["rch"] = json!(10);
    assert!(versions(&doc, x.property, &report).is_err());

    let g = groups()
        .into_iter()
        .find(|g| g.property == "scrollEdgeEffectLength")
        .expect("fade");
    let base = context(model(&inputs, &g.name("original"), WINDOWS[0])?)?;
    let doc = failing(&base, "layout.0", NEGATIVES[0].1)?;
    let ids = [
        "root",
        "room",
        "layout.0",
        "layout.0/0-content",
        "layout.1",
        "layout.2",
    ];
    let ok = json!({"family":FACE,"size":18,"ch":9,"ex":9,"cap":9,"ic":18,"lh":20,"rch":9,"rex":9,"rcap":9,"ric":18,"rlh":20});
    let missing = json!({"unavailable":"missing face"});
    let mut r = json!({"open":[],"texts":[],"unresolved":[symptom()],"unrenderable":[],"boxes":ids.map(|id|json!({"id":id})),"fontUnits":{}});
    for (i, id) in ids.iter().enumerate() {
        r["fontUnits"][*id] = if i < 2 { ok.clone() } else { missing.clone() };
    }
    let check = |doc: &V, r: &V| reject(doc, g.property, r, "layout.0", "missing face");
    check(&doc, &r)?;
    assert!(versions(&doc, g.property, &r).is_err());
    assert!(check(&base, &r).is_err());
    for (k, v) in [
        ("unresolved", json!([])),
        ("unresolved", json!([symptom(), symptom()])),
        ("open", json!(["extra"])),
        ("error", json!("extra")),
        ("texts", json!(["extra"])),
        ("unrenderable", json!(["extra"])),
    ] {
        let mut bad = r.clone();
        bad[k] = v;
        assert!(check(&doc, &bad).is_err());
    }
    for (path, v) in [
        ("/unresolved/0/text", json!("Other")),
        ("/fontUnits/layout.2", ok),
        (
            "/fontUnits/layout.0",
            json!({"unavailable":"missing metric glyph"}),
        ),
        ("/fontUnits/root", missing),
    ] {
        let mut bad = r.clone();
        *bad.pointer_mut(path).expect("symptom") = v;
        assert!(check(&doc, &bad).is_err());
    }
    Ok(())
}

#[test]
fn archived_findings_require_both_phases_for_each_window() -> Result<()> {
    let dir = root().join(ARCHIVE);
    let inputs = convert(&dir.join("source/res"), &lengths()?, None)?;
    let direct = read(dir.join("direct.json"))?;
    let direct = list(&direct)?;
    let scores = read(dir.join("scores.json"))?;
    let scores = list(&scores)?;
    let findings = |rows: &[V], trials: &[V]| ledger::findings(rows, trials, &inputs);
    let cells = findings(direct, scores)?;
    assert_eq!(cells, read(dir.join("findings.json"))?);
    assert_eq!(cells.as_object().expect("cells").len(), 32);
    let fade = "scrollEdgeEffectLength";
    let offsets = findings(
        direct,
        &scores
            .iter()
            .filter(|r| r["property"] != fade)
            .cloned()
            .collect::<Vec<_>>(),
    )?;
    assert_eq!(offsets.as_object().expect("cells").len(), 22);
    for (key, value) in offsets.as_object().expect("cells") {
        assert_eq!(&cells[key], value);
    }
    for unit in UNITS {
        assert!(cells.get(format!("style.{fade}=length:{unit}")).is_some());
    }
    let x = "style.initialScrollOffsetX=length:ch";
    assert!(findings(direct, &scores[1..])?.get(x).is_none());
    let mut twice = scores.clone();
    twice.push(scores[0].clone());
    assert!(findings(direct, &twice)?.get(x).is_none());
    assert_eq!(
        findings(
            &direct
                .iter()
                .filter(|r| r["z"] == 1)
                .cloned()
                .collect::<Vec<_>>(),
            scores
        )?,
        json!({})
    );
    for key in ["basis", "value"] {
        let mut bad = scores.clone();
        bad[0]["scores"][0][key] = json!(number(&bad[0]["scores"][0][key])? + 1.);
        assert!(findings(direct, &bad)?.get(x).is_none());
    }
    let mut wanted = cells.clone();
    wanted
        .as_object_mut()
        .expect("cells")
        .remove("style.scrollEdgeEffectLength=length:rch");
    for (i, row) in scores
        .iter()
        .enumerate()
        .filter(|(_, r)| r["property"] == fade)
    {
        let mut bad = scores.clone();
        bad.remove(i);
        assert_eq!(findings(direct, &bad)?, offsets);
        for phase in ["original", "alternate"] {
            let mut bad = scores.clone();
            let n = list(&row["scores"])?
                .iter()
                .position(|s| s["unit"] == "rch" && s["p"] == phase)
                .expect("rch");
            bad[i]["scores"].as_array_mut().expect("scores").remove(n);
            assert_eq!(findings(direct, &bad)?, wanted);
        }
    }
    let mut changed = direct.clone();
    changed
        .iter_mut()
        .find(|r| r["property"] == fade && r["w"] == 1440 && r["z"] == 2)
        .expect("fade")["deleted"] = json!(1);
    assert_eq!(findings(&changed, scores)?, offsets);
    let tmp = tempfile::tempdir()?;
    let file = tmp.path().join("ledger");
    let original = fs::read(root().join(LEDGER))?;
    fs::write(&file, &original)?;
    ledger::publish(&file, &cells)?;
    assert_eq!(fs::read(&file)?, original);
    Ok(())
}

#[test]
fn density_comes_only_from_recorded_screens() -> Result<()> {
    let data = read(root().join("rules/controls/measured/android-layouts.v1.json"))?;
    let system = &data["system"];
    let mut calls = vec![];
    for z in [1, 2] {
        calls.push(json!([
            format!("{STYLE}#androidPictureDensity"),
            [system, z]
        ]));
        for name in ["layout.auto_size_step", "layout.auto_size_presets"] {
            let case = &data["cases"][name];
            for scheme in ["light", "dark"] {
                assert!(!case["scenes"][scheme].is_null());
                calls.push(json!([
                    format!("{STYLE}#androidTree"),
                    [case, scheme, system, z]
                ]));
            }
        }
    }
    for (record, z) in [
        (json!({"$undefined":true}), json!(2)),
        (json!({}), json!(1)),
        (json!({"scales":[2]}), json!(1)),
        (system.clone(), json!(1.5)),
        (json!({"scales":[3]}), json!(3)),
    ] {
        calls.push(json!([
            format!("{STYLE}#androidPictureDensity"),
            [record, z]
        ]));
        calls.push(json!([
            format!("{STYLE}#androidTree"),
            [data["cases"]["layout.auto_size_step"], "light", record, z]
        ]));
    }
    let rows = batch(&calls)?
        .iter()
        .map(|r| serde_json::from_str::<V>(r.get()))
        .collect::<serde_json::Result<Vec<_>>>()?;
    for (i, group) in rows[..10].as_chunks::<5>().0.iter().enumerate() {
        assert_eq!(group[0], i + 1);
        for (j, node) in group[1..].iter().enumerate() {
            assert!(node["unresolvedStyle"].is_null() || node["unresolvedStyle"] == json!([]));
            let get = |p: &str| &node["style"][index(node, p).expect("style")]["value"];
            assert_eq!(get("glyphPlacement")["value"], "pixel");
            if j < 2 {
                assert_eq!(
                    get("textFitStep"),
                    &json!({"kind":"length","unit":"sp","value":7})
                );
            } else {
                assert!(
                    !list(&node["style"])?
                        .iter()
                        .any(|d| d["property"] == "textFitStep")
                );
                assert_eq!(get("textFitSizes")["value"], "\"12 17 40\"");
            }
        }
    }
    for pair in rows[10..].as_chunks::<2>().0 {
        assert_eq!(pair[0], json!({"$undefined":true}));
        assert!(
            list(&pair[1]["unresolvedStyle"])?
                .iter()
                .any(|d| d["reason"].as_str().is_some_and(|s| s.contains("density")))
        );
        assert!(
            !list(&pair[1]["style"])?
                .iter()
                .any(|d| d["property"] == "glyphPlacement")
        );
    }
    Ok(())
}

#[test]
fn rejects_invalid_inputs_before_writing_evidence() {
    for args in [
        vec!["--filter"],
        vec!["--host", "other"],
        vec!["--out"],
        vec!["--host-data", "--proofs"],
    ] {
        assert!(lengths::check(&args.into_iter().map(str::to_owned).collect::<Vec<_>>()).is_err());
    }
    assert!(tables::direct(&json!({"name":"invalid_range","metrics":"java.lang.IllegalArgumentException: unrelated"})).is_err());
    assert!(tables::direct(&json!({"name":"step_104_one","metrics":"1 7"})).is_err());
}

#[test]
fn retained_offset_pixels_distinguish_raw_and_visible_changes() -> Result<()> {
    let archive = root().join(ARCHIVE);
    let dir = archive.join("source/sdk/390x844/1");
    let g = groups()
        .into_iter()
        .find(|g| g.layout == "scroll_initial_x")
        .expect("horizontal offset");
    let a = image(&dir, &g.name("original"))?;
    let b = image(&dir, &g.name("alternate"))?;
    a.screen(WINDOWS[0])?;
    a.same(&image(&archive.join("dui/390x844/1"), &g.name("original"))?)?;
    let direct = read(archive.join("direct.json"))?;
    let row = list(&direct)?
        .iter()
        .find(|r| r["layout"] == g.layout && r["w"] == 390 && r["z"] == 1)
        .expect("direct");
    assert_eq!(
        a.diff(&b)?,
        row["changed"][0].as_u64().expect("raw") as usize
    );
    let scores = read(archive.join("scores.json"))?;
    assert_eq!(
        a.effect(&b)?,
        scores[0]["changed"][0].as_u64().expect("visible") as usize
    );
    assert!(a.effect(&a).is_err());
    Ok(())
}
