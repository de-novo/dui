use super::*;
fn source() -> PathBuf {
    archive("flutter-metric-lengths").join("390x844")
}
fn view() -> View {
    View {
        w: 390,
        h: 844,
        z: 1,
    }
}
fn measurements() -> Result<V> {
    let mut r = json!({"fontUnits":read(archive("flutter-metric-lengths").join("font-units.json"))?,"boxes":[],"texts":[],"open":[],"unresolved":[],"unrenderable":[]});
    let boxes = read(source().join("native/given.boxes.json"))?;
    r["boxes"] = V::Array(
        ["case", "case.0", "case.0.0"]
            .into_iter()
            .zip(arr(&boxes)?)
            .map(|(id, b)| json!({"id":id,"x":b[0],"y":b[1],"width":b[2],"height":b[3]}))
            .collect(),
    );
    Ok(r)
}
#[test]
fn steps_replace_one_value_and_reject_ambiguous_metrics() -> Result {
    let docs = GROUPS[0].inputs(&source().join("native"))?;
    let given = &docs["given"];
    let r = measurements()?;
    for &(p, off, _) in GROUPS[0].controls {
        let values = variants(given, &docs[off], p, "case.0", &r, view())?;
        assert_eq!(values.len(), 10);
        for (u, item) in UNITS.into_iter().zip(values) {
            let mut expected = given.clone();
            let d = style(node_mut(tree_mut(&mut expected), "case.0")?)?
                .iter_mut()
                .find(|d| d["property"] == p)
                .ok_or("missing declaration")?;
            let n = number(&d["value"]["value"])?;
            let x = item.amount.ok_or("amount")?;
            assert_eq!((x * item.basis.ok_or("basis")?) as f32, n as f32);
            d["value"] = json!({"kind":"length","unit":u,"value":x});
            assert_eq!(expected, item.doc);
            assert_eq!(item.removed, docs[off]);
        }
    }
    let replay = |doc: &V, r: &V| variants(doc, &docs["noWidth"], "widthStep", "case.0", r, view());
    for id in ["case", "case.0"] {
        for k in ["family", "size"].into_iter().chain(UNITS) {
            let mut bad = r.clone();
            bad["fontUnits"][id][k] = json!(0);
            assert!(replay(given, &bad).is_err())
        }
        let mut missing = r.clone();
        missing["fontUnits"][id] = V::Null;
        assert!(replay(given, &missing).is_err());
        assert!(replay(&wrong_face(given, id, "Roboto Mono")?, &r).is_err())
    }
    let mut swapped = r.clone();
    swapped["fontUnits"]["case.0"]["rch"] = r["fontUnits"]["case.0"]["ch"].clone();
    assert!(replay(given, &swapped).is_err());
    let mut bad = given.clone();
    tree_mut(&mut bad)["unresolvedStyle"] = json!([{}]);
    assert!(replay(&bad, &r).is_err());
    let mut zero = given.clone();
    let step = style(node_mut(tree_mut(&mut zero), "case.0")?)?
        .iter_mut()
        .find(|d| d["property"] == "widthStep")
        .ok_or("no step")?;
    step["value"]["value"] = json!(0);
    let mut repeated = given.clone();
    style(tree_mut(&mut repeated))?.push(step.clone());
    assert!(replay(&zero, &r).is_err() && replay(&repeated, &r).is_err());
    assert!(variants(given, &docs["noWidth"], "fontSize", "case.0", &r, view()).is_err());
    Ok(())
}
#[test]
fn compound_amounts_and_peer_isolation() -> Result {
    let dir = source().join("controls");
    for g in &GROUPS[1..] {
        let docs = g.inputs(&dir)?;
        for (p, zero, other) in g.controls {
            let off = tree(&docs[&format!("omit-{p}")]);
            assert_eq!(without(off, p, "length:dp"), *off);
            for key in [*zero, *other] {
                assert_ne!(docs[g.given], docs[key])
            }
        }
        if g.given == "caret" {
            assert!(amount(tree(&docs["caret"]), "caretHeight", None).is_err())
        }
    }
    let mixed = Group {
        controls: &[("caretOffsetX", "caretNoX", "caretOtherY")],
        ..GROUPS[3]
    };
    assert!(mixed.inputs(&dir).is_err());
    Ok(())
}
#[test]
fn no_layout_drift_or_invisible_effects() -> Result {
    let r = measurements()?;
    let mut bad = r.clone();
    bad["boxes"][1]["x"] = json!(-1);
    assert!(restored(&r, &bad).is_err());
    for k in ["open", "unresolved", "unrenderable"] {
        let mut bad = r.clone();
        bad[k] = json!(["gap"]);
        assert!(restored(&r, &bad).is_err())
    }
    let a = view().image(source().join("native/given-1.png"))?;
    let b = view().image(source().join("native/otherWidth-1.png"))?;
    assert!(a.same(&b).is_err());
    assert_eq!(a.diff(&a)?.1, 0);
    assert!(a.diff(&b)?.1 > 8);
    Ok(())
}
#[test]
fn complete_equivalences_only_and_no_foreign_writes() -> Result {
    let path = archive("flutter-metric-lengths").join("scores.json");
    let rows = read(&path)?;
    let data = arr(&rows)?;
    let cells = summarize(data, &GROUPS)?;
    assert_eq!(cells.len(), 90);
    assert!(summarize(&data[1..], &GROUPS).is_err());
    let mut duplicate = data.to_vec();
    duplicate.push(data[0].clone());
    assert!(summarize(&duplicate, &GROUPS).is_err());
    for (k, v) in [
        ("omission", json!(8)),
        ("difference", json!(8)),
        ("basis", json!(0)),
        ("changed", data[0]["value"].clone()),
        ("finding", json!("shown in a host")),
        (
            "finding",
            json!("same picture as the proven unrelated (dark) with 50 dp"),
        ),
    ] {
        let mut bad = data.to_vec();
        bad[0][k] = v;
        assert!(summarize(&bad, &GROUPS).is_err())
    }
    let temp = tempfile::tempdir()?;
    let file = temp.path().join("proofs.json");
    fs::copy(ledger::proofs_path(), &file)?;
    publish(&file, cells.clone())?;
    for (k, v) in [
        ("style.widthStep=length:ch", "shown in a host"),
        ("style.width=length:px", &cells["style.widthStep=length:ch"]),
        (
            "style.widthStep=length:ch",
            &cells["style.widthStep=length:ch"],
        ),
    ] {
        assert!(publish(&file, [(k.into(), v.to_string())].into()).is_err())
    }
    assert_eq!(read(&file)?, read(ledger::proofs_path())?);
    let copy = temp.path().join("scores.json");
    output::rows(copy.clone(), &rows)?;
    assert!(fs::read(copy)? == fs::read(path)?);
    Ok(())
}
