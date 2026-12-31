use super::*;
#[test]
fn each_tile_loses_exactly_one_declaration() -> Result {
    for (w, h) in SIZES {
        let dir = archive("flutter-layer-blend").join(format!("{w}x{h}/native"));
        let text = fs::read_to_string(dir.join("facts.jsonl"))?;
        let mut cases = read(dir.join("cases.json"))?;
        let doc = scene::build(&text, &cases, w, h)?;
        assert_eq!(
            cases["modes"]["boxes"].as_object().ok_or("boxes")?.len(),
            107
        );
        for (id, mode) in TARGETS {
            let mut expected = tree(&doc).clone();
            let layer = node_mut(&mut expected, &format!("{id}.layer"))?;
            assert_eq!(form(&declaration(layer, "blendMode")?["value"]), mode);
            style(layer)?.retain(|d| d["property"] != "blendMode");
            assert_eq!(without(tree(&doc), "blendMode", mode), expected);
            assert_eq!(
                form(
                    &declaration(node_mut(&mut expected, "srcOver.layer")?, "blendMode")?["value"]
                ),
                "normal"
            );
        }
        if w == 390 {
            assert!(
                scene::build(
                    &text.replace("\"value\":\"clear\"", "\"value\":\"dst\""),
                    &cases,
                    w,
                    h
                )
                .is_err()
            );
            cases["omitted"]["root"]["children"][0]["row"] =
                cases["omitted"]["root"]["row"].clone();
            assert!(scene::build(&text, &cases, w, h).is_err());
        }
    }
    Ok(())
}
fn image(red: u8) -> Image {
    let mut data = [0, 0, 0, 255].repeat(96);
    for x in 2..8 {
        for y in 1..7 {
            data[(12 * y + x) * 4] = red
        }
    }
    Image { w: 12, h: 8, data }
}
#[test]
fn tile_masks_alpha_thresholds_and_visibility() -> Result {
    let mut off = image(200);
    off.data[0] = 180;
    let test = |a: &Image, b: &Image, d: &Image, z| {
        compare(
            View { w: 12, h: 8, z },
            &json!([2, 1, 6, 6]),
            [a, b, &image(0), d],
        )
    };
    assert_eq!(
        test(&image(2), &off, &image(198), 1)?,
        json!({"changed":36,"visible":36,"maxRGB":2,"controlMaxRGB":2})
    );
    for bad in [&off, &image(0), &image(197)] {
        assert!(test(&image(2), &off, bad, 1).is_err())
    }
    assert!(test(&image(3), &off, &image(200), 1).is_err());
    assert!(test(&image(0), &off, &image(200), 2).is_err());
    let mut alpha = image(200);
    alpha.data[3] = 254;
    assert!(test(&image(0), &off, &alpha, 1).is_err());
    assert!(test(&image(0), &image(1), &image(1), 1).is_err());
    let mut shifted = image(200);
    shifted.data[56] = 0;
    let mut actual = image(200);
    actual.data[56] = 1;
    assert!(test(&image(0), &shifted, &actual, 1).is_err());
    Ok(())
}
#[test]
fn exact_boxes_without_diagnostics() -> Result {
    let b = json!({"id":"root","x":0,"y":0,"width":12,"height":8});
    let boxes = json!({"root":[0,0,12,8]});
    let r = json!({"boxes":[b],"open":[],"unresolved":[],"unrenderable":[]});
    check_boxes(&r, &boxes)?;
    for key in ["open", "unresolved", "unrenderable"] {
        let mut bad = r.clone();
        bad[key] = json!(["blendMode"]);
        assert!(check_boxes(&bad, &boxes).is_err())
    }
    for items in [
        json!([]),
        json!([b, b]),
        json!([{"id":"root","x":1,"y":0,"width":12,"height":8}]),
    ] {
        let mut bad = r.clone();
        bad["boxes"] = items;
        assert!(check_boxes(&bad, &boxes).is_err())
    }
    Ok(())
}
#[test]
fn all_four_configurations_and_exact_direct_ledger() -> Result {
    let record = read(archive("flutter-layer-blend").join("attribution.json"))?;
    let ledger = read(ledger::proofs_path())?;
    check(&record, &ledger)?;
    let rows = arr(&record["scores"])?;
    assert_eq!(rows.len(), 52);
    assert_eq!(findings(&record["scores"])?.len(), 13);
    assert!(findings(&json!(&rows[1..])).is_err());
    for (k, v) in [
        ("changed", json!(0)),
        ("visible", json!(8)),
        ("maxRGB", json!(3)),
        ("controlMaxRGB", json!(3)),
        ("cell", json!("style.blendMode=plus-darker")),
        ("cell", rows[1]["cell"].clone()),
    ] {
        let mut bad = record.clone();
        bad["scores"][0][k] = v;
        assert!(check(&bad, &ledger).is_err())
    }
    for k in ["inputs", "check"] {
        let mut bad = record.clone();
        bad[k] = V::Null;
        assert!(check(&bad, &ledger).is_err())
    }
    for note in [
        "same picture as the proven modes",
        "no visible effect in modes",
    ] {
        let mut bad = ledger.clone();
        bad["cells"]["flutter-layers style.blendMode=clear"] = json!(note);
        assert!(check(&record, &bad).is_err())
    }
    let mut extra = ledger.clone();
    extra["cells"]["flutter-layers style.blendMode=plus-darker"] = json!("shown in modes");
    assert!(check(&record, &extra).is_err());
    let mut duplicate = ledger.clone();
    duplicate["hosts"]["other"] = entry();
    assert!(check(&record, &duplicate).is_err());
    Ok(())
}
#[test]
fn no_web_or_gpui_credit_for_host_comparisons() -> Result {
    let matrix = read(root().join("rules/support-matrix.v1.json"))?;
    let row = single(
        arr(&matrix["modelProperties"])?
            .iter()
            .filter(|r| r["property"] == "blendMode"),
        "missing blendMode",
    )?;
    assert_eq!(
        row["hostComparisons"]["Flutter"],
        json!({"direct":13,"equivalent":0,"noVisibleEffect":0,"unequal":0})
    );
    let web = read(root().join("rules/render/web.json"))?;
    let gpui = read(root().join("rules/render/gpui.json"))?;
    for (_, mode) in TARGETS.into_iter().chain([("", "plus-darker")]) {
        let c = cell(mode);
        let source = single(
            arr(&web["cells"])?.iter().filter(|r| r["cell"] == c),
            "web row",
        )?;
        assert_eq!(source["status"], "unsupported");
        assert_eq!(source["reason"], "assertion-failed");
        assert_eq!(
            source["check"],
            format!(
                "cargo run --locked --release -q -p dui-check --example gpui-pictures -- cells --cell {c}"
            )
        );
        let row = single(
            arr(&gpui["cells"])?.iter().filter(|r| r["cell"] == c),
            "gpui row",
        )?;
        assert_eq!(
            *row,
            json!({"cell":c,"status":"unsupported","reason":"no-official-renderer-proof","detail":"the reference page's picture of this value differs from Chrome's own drawing, so Chrome's picture of the model proves nothing"})
        );
    }
    Ok(())
}
