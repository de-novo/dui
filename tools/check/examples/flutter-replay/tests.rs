use super::*;
fn first() -> View {
    View {
        w: 390,
        h: 844,
        z: 1,
    }
}
fn previous() -> PathBuf {
    archive("flutter-metric-lengths")
}
fn focus_data() -> Result<(Vec<V>, Vec<V>)> {
    let dir = archive("flutter-focus-controls");
    Ok((
        arr(&read(dir.join("direct.json"))?)?.to_vec(),
        arr(&read(dir.join("scores.json"))?)?.to_vec(),
    ))
}
#[test]
fn sdk_inputs_widths_and_omissions() -> Result {
    let source = archive("flutter-caret-proof").join("sdk");
    ledger::verify("flutter-caret", &source, &ledger::fixture("flutter-caret")?)?;
    for v in views() {
        let docs = caret::fields(&source.join(v.key()), v)?;
        for (doc, expected) in docs.iter().zip([vec![], vec![json!(6)], vec![json!(10)]]) {
            let values: Vec<_> = writes(&tree(doc)["children"][0], "caretWidth")?
                .iter()
                .map(|d| d["value"]["value"].clone())
                .collect();
            assert_eq!(values, expected);
        }
    }
    Ok(())
}
#[test]
fn occupied_and_empty_widgets_reach_both_look_parts() -> Result {
    let dir = archive("flutter-caret-proof").join("sdk/390x844/1");
    for text in ["", "Ada"] {
        let mut inputs = vec![];
        for name in caret::EXAMPLES {
            let mut i = read(file(&dir, name, "json"))?;
            let args = &mut i["arguments"]["controller"]["arguments"];
            args["text"] = json!(text);
            args["selection"]["arguments"] =
                json!({"baseOffset":text.len(),"extentOffset":text.len()});
            inputs.push(i)
        }
        caret::controls(&caret::widgets(&inputs)?)?;
    }
    fn visit(part: &V, out: &mut Vec<V>) {
        if part["name"] == "caret" {
            out.push(part["style"]["width"].clone())
        }
        if let Some(parts) = part["parts"].as_array() {
            for p in parts {
                visit(p, out)
            }
        }
    }
    let mut widths = vec![];
    visit(
        &read(root().join("rules/controls/flutter.v1.json"))?["controls"]["text-field"]["root"],
        &mut widths,
    );
    assert_eq!(widths, vec![json!({"author":"caretWidth","else":2}); 2]);
    Ok(())
}
#[test]
fn caret_credit_requires_every_width_unit_and_view() -> Result {
    let scores = read(archive("flutter-caret-proof").join("scores.json"))?;
    let cells = caret::findings(&scores)?;
    assert_eq!(cells.len(), 10);
    for u in UNITS {
        assert!(cells.contains_key(&format!("style.caretWidth=length:{u}")))
    }
    for key in [
        "/3",
        "/0/visible/1",
        "/1/rows/1",
        "/2/rows/0/9",
        "/3/rows/1/0/basis",
        "/0/rows/0/0/value",
    ] {
        let mut bad = scores.clone();
        *bad.pointer_mut(key).ok_or("missing input")? = json!(0);
        assert!(caret::findings(&bad).is_err(), "{key}")
    }
    let mut duplicate = scores.clone();
    duplicate[0] = scores[1].clone();
    assert!(caret::findings(&duplicate).is_err());
    assert!(caret::findings(&json!(&arr(&scores)?[..3])).is_err());
    Ok(())
}
#[test]
fn layer_removal_preserves_widget_default_only() -> Result {
    let dir = archive("flutter-caret-proof").join("layer");
    let inputs = [
        json!({"tree":{"tag":"input","facts":read(dir.join("defaults.json"))?}}),
        read(dir.join("20-block-over.json"))?,
        read(dir.join("20-block-implicit.json"))?,
        read(dir.join("20-block-under.json"))?,
    ];
    let trees = convert("Flutter", &inputs)?;
    let (defaults, over, implicit, under) = (&trees[0], &trees[1], &trees[2], &trees[3]);
    assert_eq!(implicit, under);
    let strip = |t: &V| without(t, "caretLayer", "above-text");
    assert_eq!(
        strip(&probes::widget_layer(over.clone(), defaults)?),
        *implicit
    );
    assert_ne!(strip(over), *implicit);
    assert_eq!(probes::widget_layer(implicit.clone(), defaults)?, *implicit);
    assert!(probes::widget_layer(over.clone(), &json!({"style":[]})).is_err());
    Ok(())
}
#[test]
fn rounded_controls_remain_unverified() -> Result {
    assert!((probes::coverage(1, 0, 0) - std::f64::consts::FRAC_PI_4).abs() < 0.0001);
    assert_eq!(probes::coverage(10, 0, 0), 0.);
    assert_eq!(probes::coverage(10, 9, 9), 1.);
    let rows = read(archive("flutter-caret-proof").join("corners.json"))?;
    let rows = arr(&rows)?;
    assert_eq!(rows.len(), 16);
    assert!(rows.iter().all(|r| r["pixels"].as_u64() > Some(0)));
    assert!(rows.iter().any(|r| r["asymmetric"].as_u64() > Some(0)
        && r["areaRedError"].as_u64() > r["paintedRedError"].as_u64()));
    Ok(())
}
#[test]
fn material_and_editable_archives_preserve_each_residual() -> Result {
    let dir = archive("flutter-caret");
    let scores = read(dir.join("material.json"))?;
    assert_eq!(arr(&scores)?.len(), 48);
    let tsv = fs::read_to_string(dir.join("editable.tsv"))?;
    let rows: Vec<Vec<_>> = tsv
        .lines()
        .skip(1)
        .map(|s| s.split('\t').collect())
        .collect();
    assert_eq!(rows.len(), 264);
    for v in views() {
        if v.z == 1 {
            for (prefix, count) in [("", 192), ("row-", 14)] {
                let image = |n: &str| v.image(dir.join(v.size()).join(format!("{prefix}{n}.png")));
                let next = image("after")?;
                assert_eq!(next.count(&image("sdk")?)?, 0);
                assert_eq!(next.count(&image("before")?)?, count)
            }
        }
        for state in caret::STATES {
            for (a, width) in caret::AMOUNTS.into_iter().zip([2, 6, 10]) {
                let r = single(
                    arr(&scores)?.iter().filter(|r| {
                        r["w"] == v.w
                            && r["h"] == v.h
                            && r["z"] == v.z
                            && r["state"] == state
                            && r["amount"] == a
                    }),
                    "missing material score",
                )?;
                let changed = if matches!(state, "empty" | "filled") {
                    (width - 2) * 24 * v.z * v.z
                } else {
                    0
                };
                assert_eq!(r["changed"], changed);
                if changed > 0 {
                    assert!(number(&r["result"]["count"])? < number(&r["initial"]["count"])?)
                } else {
                    assert_eq!(r["result"], r["initial"])
                }
                if state == "empty" {
                    assert_eq!(r["result"]["count"], 0)
                }
            }
        }
        for size in [23, 32] {
            for kind in ["square", "round", "smaller"] {
                let id = format!("{size}-{kind}");
                let hits: Vec<_> = rows
                    .iter()
                    .filter(|r| {
                        r[0] == v.w.to_string()
                            && r[1] == v.h.to_string()
                            && r[2] == v.z.to_string()
                            && r[3] == id
                    })
                    .collect();
                assert_eq!(hits.len(), 1);
                assert_eq!(hits[0][9].parse::<usize>()? == 0, kind == "square");
                if id == "23-square" {
                    assert_eq!(hits[0][7], if v.z == 1 { "0,9,7,13" } else { "0,8.5,7,13" })
                }
            }
        }
    }
    Ok(())
}
#[test]
fn focus_sdk_windows_and_previous_omissions() -> Result {
    let dir = archive("flutter-focus-controls");
    ledger::verify("flutter-focus", &dir, &ledger::fixture("flutter-focus")?)?;
    let (direct, _) = focus_data()?;
    assert_eq!(direct.len(), 24);
    for v in views() {
        let base = dir.join(v.size());
        let native = base.join("controls");
        for case in focus::CASES {
            let [p, g, off, other, _] = case;
            let out = focus::folder(&base.join("dui"), case);
            let row = focus::measure(&native, &out, case, v)?;
            assert!(direct.contains(&row), "{row}");
            assert_eq!(focus::exact(&row), focus::VERIFIED.contains(&case));
            if matches!(g, "caret" | "left") {
                let old = previous().join(v.size());
                let bytes = |d: &Path, n: &str| fs::read(d.join(format!("{n}-{}.png", v.z)));
                for n in [g, off, other] {
                    assert!(bytes(&native, n)? == bytes(&old.join("controls"), n)?)
                }
                assert!(
                    bytes(&out, "omitted")? == bytes(&old.join("dui"), &format!("omitted-{p}"))?
                )
            }
        }
    }
    Ok(())
}
fn measurements() -> Result<V> {
    Ok(
        json!({"boxes":[{"id":"case","x":0,"y":0,"width":390,"height":844}],"texts":[],"fontUnits":read(previous().join("font-units.json"))?,"open":[],"unresolved":[],"unrenderable":[]}),
    )
}
#[test]
fn height_requires_one_unconditional_override_and_one_line() -> Result {
    let case = focus::CASES[4];
    let docs = focus::controls(
        &archive("flutter-focus-controls").join("390x844/controls"),
        case,
    )?;
    let r = measurements()?;
    let replay = |doc: &V| variants(doc, &docs[2], case[0], case[4], &r, first());
    let list = replay(&docs[0])?;
    assert_eq!(list.len(), 9);
    for item in list {
        assert_ne!(item.form, "length:lh");
        assert_eq!(item.removed, docs[2])
    }
    for edit in 0..3 {
        let mut bad = docs[0].clone();
        let decls = style(&mut tree_mut(&mut bad)["children"][0])?;
        let hits: Vec<_> = decls
            .iter()
            .enumerate()
            .filter(|(_, d)| d["property"] == "caretHeight")
            .map(|(i, _)| i)
            .collect();
        match edit {
            0 => decls[hits[1]]["when"] = json!({"state":"focused"}),
            1 => decls[hits[0]]["value"]["value"] = json!(2),
            _ => decls.push(decls[hits[1]].clone()),
        }
        assert!(replay(&bad).is_err())
    }
    for (_, face, reason) in NEGATIVES {
        let mut bad = r.clone();
        bad["fontUnits"][case[4]] = json!({"unavailable":reason});
        verify_negative(
            &wrong_face(&docs[0], case[4], face)?,
            &wrong_face(&docs[2], case[4], face)?,
            case[0],
            case[4],
            &bad,
            first(),
            reason,
        )?
    }
    Ok(())
}
#[test]
fn focus_requires_complete_distinct_controls_and_amounts() -> Result {
    let (direct, scores) = focus_data()?;
    let check = |d: &[V], s: &[V]| focus::findings(d, s, &focus::VERIFIED);
    let cells = check(&direct, &scores)?;
    assert_eq!(cells.len(), 44);
    assert_eq!(
        cells
            .values()
            .filter(|s| s.starts_with("shown in "))
            .count(),
        1
    );
    for rows in [&direct, &scores] {
        let mut duplicate = rows.clone();
        duplicate.push(rows[0].clone());
        let mut changed = rows.clone();
        changed[0]["width"] = json!(391);
        for bad in [
            rows[1..].to_vec(),
            duplicate,
            changed,
            rows.iter().filter(|r| r["scale"] == 1).cloned().collect(),
        ] {
            if rows.len() == 24 {
                assert!(check(&bad, &scores).is_err())
            } else {
                assert!(check(&direct, &bad).is_err())
            }
        }
    }
    let mut stale = scores.clone();
    stale[0]["other"] = scores[0]["amount"].clone();
    assert!(check(&direct, &stale).is_err());
    let mut broken = direct.clone();
    broken[0]["omission"]["count"] = json!(1);
    assert!(check(&broken, &scores).is_err());
    broken[0]["omission"]["count"] = json!(0);
    broken[0]["hostChange"] = json!(8);
    assert!(check(&broken, &scores).is_err());
    let path = ledger::proofs_path();
    let ledger = read(&path)?;
    assert!(
        string(&ledger["cells"]["flutter-styles style.lensFocusOffsetX=length:dp"])?
            .starts_with("no visible effect")
    );
    let dir = tempfile::tempdir()?;
    let copy = dir.path().join("ledger.json");
    fs::copy(&path, &copy)?;
    ledger::publish(
        &copy,
        "flutter-focus",
        &ledger::fixture("flutter-focus")?["source"],
        cells,
    )?;
    assert_eq!(ledger, read(&copy)?);
    Ok(())
}
#[test]
fn live_scores_omit_absent_measurements() -> Result {
    let (_, scores) = focus_data()?;
    for r in &scores {
        let item = |k: &str| Variant {
            form: r["form"].to_string(),
            doc: V::Null,
            removed: V::Null,
            basis: r["basis"].as_f64(),
            amount: r[k].as_f64(),
        };
        let a = item("amount");
        let mut b = item("other");
        let saved = focus::amounts(&a, &b)?;
        for k in ["basis", "amount", "other"] {
            assert_eq!(
                saved.get(k).map(number).transpose()?,
                r.get(k).map(number).transpose()?
            );
        }
        if a.basis.is_some() {
            b.amount = None;
            assert!(focus::amounts(&a, &b).is_err())
        }
    }
    Ok(())
}
#[test]
fn pixel_threshold_and_opacity_are_independent() -> Result {
    let image = |data: Vec<u8>| Image { w: 2, h: 1, data };
    let a = image(vec![0, 0, 0, 255, 0, 0, 0, 255]);
    let mut b = image(vec![0, 2, 0, 255, 25, 0, 0, 255]);
    assert_eq!(a.diff(&b)?, (json!({"count":2,"gt2":1,"peak":25}), 1));
    b.data[3] = 254;
    assert!(a.diff(&b).is_err());
    Ok(())
}

#[test]
fn lens_rewrites_preserve_parent_tokens_and_signed_amounts() -> Result {
    let case = focus::CASES[0];
    let docs = focus::controls(
        &archive("flutter-focus-controls").join("390x844/controls"),
        case,
    )?;
    let mut report = measurements()?;
    report["fontUnits"]["case.0.1"] = report["fontUnits"]["case.0"].clone();
    let replay = |doc: &V| variants(doc, &docs[2], case[0], case[4], &report, first());
    let direct = replay(&docs[0])?;
    let changed = replay(&docs[1])?;
    assert_eq!(direct.len(), 34);
    for (a, b) in direct.iter().zip(&changed) {
        let row = focus::amounts(a, b)?;
        if let Some(n) = row["amount"].as_f64() {
            assert_eq!(n, -number(&row["other"])?);
        }
        if a.form == "inherit" {
            assert_ne!(tree(&a.removed), tree(&docs[2]));
            assert_eq!(
                without(tree(&a.removed), case[0], "length:dp"),
                *tree(&docs[2])
            );
        } else {
            assert_eq!(tree(&a.removed), tree(&docs[2]));
        }
        if a.form == "token" {
            assert_eq!(a.removed["tokens"][0]["id"], "host#sameValue");
        }
    }
    Ok(())
}

#[test]
fn changed_sdk_fingerprints_are_rejected() -> Result {
    let dir = archive("flutter-focus-controls");
    let mut record = ledger::fixture("flutter-focus")?;
    ledger::verify("flutter-focus", &dir, &record)?;
    record["inputs"]["390x844/controls/caret-1.png"] = json!("stale");
    assert!(ledger::verify("flutter-focus", &dir, &record).is_err());
    Ok(())
}

#[test]
fn expanded_bar_requires_its_own_and_root_contexts() -> Result {
    let v = first();
    let archive = archive("flutter-caret-proof");
    let docs = caret::fields(&archive.join("sdk").join(v.key()), v)?;
    let scores = read(archive.join("scores.json"))?;
    let mut report = measurements()?;
    let mut field = json!({"family":"Droid Sans Fallback", "size":16});
    for row in arr(&scores[0]["rows"][0])? {
        field[string(&row["unit"])?] = row["basis"].clone();
    }
    report["fontUnits"] =
        json!({"root":report["fontUnits"]["case"],"case":field,"case-caret":field});
    report["boxes"] = json!([{"id":"case-caret","width":10}]);
    let replay = |r: &V| variants(&docs[2], &docs[0], "caretWidth", "case", r, v);
    let items = replay(&report)?;
    assert_eq!(items.len(), 10);
    for item in items {
        assert_eq!(item.removed, docs[0]);
    }
    for id in ["root", "case"] {
        for (_, face, reason) in NEGATIVES {
            let mut bad = report.clone();
            bad["fontUnits"][id] = json!({"unavailable":reason});
            let result = variants(
                &wrong_face(&docs[2], id, face)?,
                &wrong_face(&docs[0], id, face)?,
                "caretWidth",
                "case",
                &bad,
                v,
            );
            assert!(result.is_err_and(|e| e.to_string() == "unverified face or glyphs"));
        }
    }
    report["fontUnits"]["case-caret"]["size"] = json!(17);
    assert!(replay(&report).is_err());
    Ok(())
}
