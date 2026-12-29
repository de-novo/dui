use super::*;
fn dir(w: usize, h: usize) -> PathBuf {
    archive("flutter-strut-resets").join(format!("{w}x{h}"))
}
#[test]
fn assignments_in_both_orders_and_sdk_defaults() -> Result {
    for (w, h) in SIZES {
        let mut inputs = vec![];
        for p in PROBES {
            let before = capture(&dir(w, h), p, "before")?;
            let given = capture(&dir(w, h), p, "given")?;
            assert_eq!(before, capture(&dir(w, h), p, "restored")?);
            let combine = |a: &V, b: &V| -> Result<V> {
                let mut result = given.clone();
                let facts = |v: &V| arr(&v["tree"]["children"][0]["facts"]).map(|s| s.to_vec());
                result["tree"]["children"][0]["facts"] = V::Array([facts(a)?, facts(b)?].concat());
                Ok(result)
            };
            inputs.extend([
                before.clone(),
                given.clone(),
                combine(&before, &given)?,
                combine(&given, &before)?,
                capture(&dir(w, h), p, "absent")?,
            ])
        }
        let trees = bridge("--fact-trees", "Flutter", &inputs)?;
        for (p, [before, given, ordered, reversed, absent]) in
            PROBES.into_iter().zip(trees.as_chunks::<5>().0)
        {
            let (prop, f, _, on) = spec(p)?;
            let cases = controls(p, before, given)?;
            let declarations = writes(first(&cases[3]), prop)?;
            assert_eq!(declarations.len(), 2);
            assert_eq!(
                declarations[1]["value"],
                json!({"kind":if f=="number"{"number"}else{"keyword"},"value":on})
            );
            assert_eq!(ordered, if p == "paragraph" { &cases[3] } else { given });
            assert_eq!(
                writes(first(reversed), prop)?.last(),
                Some(&declarations[0])
            );
            assert_ne!(cases[2], *given);
            assert!(controls(p, before, before).is_err());
            assert!(controls(p, before, &cases[2]).is_err());
            let mut bad = given.clone();
            bad["children"][0]["id"] = json!("another");
            assert!(controls(p, before, &bad).is_err());
            if matches!(p, "paragraph" | "distribution") {
                assert_eq!(arr(&first(absent)["unresolvedStyle"])?.len(), 1);
                assert!(writes(first(absent), prop)?.is_empty())
            } else {
                assert_eq!(
                    first(absent),
                    first(if matches!(p, "weight" | "italic") {
                        before
                    } else {
                        given
                    })
                )
            }
        }
    }
    Ok(())
}
#[test]
fn all_baselines_matter_but_do_not_supply_style() -> Result {
    let host = capture(&dir(390, 844), "weight", "given")?;
    let mut changed = host.clone();
    changed["rect"][1] = json!(number(&host["rect"][1])? + 1.);
    changed["lines"][1]["baseline"] = json!(number(&host["lines"][1]["baseline"])? + 1.);
    let trees = convert("Flutter", &[host.clone(), changed.clone()])?;
    assert_eq!(trees[0], trees[1]);
    assert_eq!(
        measure::delta(&host, &changed)?,
        json!({"rect":false,"baseline":2,"height":3,"advances":0,"width":3})
    );
    changed["lines"] = json!([]);
    assert!(measure::delta(&host, &changed).is_err());
    Ok(())
}
#[test]
fn failed_web_and_prior_selection_evidence_is_preserved() -> Result {
    let web = read(root().join("rules/render/web.json"))?;
    let ledger = read(ledger::proofs_path())?;
    for p in PROBES {
        let (prop, f, ..) = spec(p)?;
        let cell = format!("style.{prop}={f}");
        let row = single(
            arr(&web["cells"])?.iter().filter(|r| r["cell"] == cell),
            "missing web cell",
        )?;
        assert_eq!(
            row["reason"],
            if matches!(p, "normal" | "italic" | "weight") {
                "no-official-renderer-proof"
            } else {
                "assertion-failed"
            }
        );
        if matches!(p, "normal" | "weight") {
            assert!(
                string(&ledger["cells"][format!("flutter-styles {cell}")])?.starts_with(
                    "no visible effect in style.selection_height_includeLineSpacingBottom"
                )
            )
        }
    }
    Ok(())
}
#[test]
fn archived_reset_geometry_and_hashes() -> Result {
    let path = archive("flutter-strut-resets");
    let data = read(path.join("results.json"))?;
    assert_eq!(hashes(&path)?, data["hashes"]);
    assert_eq!(arr(&data["rows"])?.len(), 28);
    for row in arr(&data["rows"])? {
        validate(row)?;
        let name = format!("{}-given-{}.png.json", string(&row["probe"])?, row["scale"]);
        let r = read(path.join(format!("{}x{}/dui/{name}", row["w"], row["h"])))?;
        assert!(same_numbers(&measure::geometry(&r)?, &row["given"]));
    }
    Ok(())
}
#[test]
fn cold_and_retained_pixels_and_restoration() -> Result {
    for v in views() {
        let dir = dir(v.w, v.h);
        let shot = |p: &str, s: &str| v.image(dir.join(format!("native/{p}-{s}-{}.png", v.z)));
        if v.w == 390 && v.z == 1 {
            for p in PROBES {
                let before = shot(p, "before")?;
                before.same(&shot(p, "restored")?)?;
                let (d, n) = before.diff(&shot(p, "given")?)?;
                if p == "paragraph" {
                    assert_eq!(d["count"], 0)
                } else {
                    assert!(n > 8)
                }
            }
        }
        let a = capture(&dir, "paragraph", "given")?;
        let b = capture(&dir, "paragraph", "cold")?;
        assert_eq!(a["tree"], b["tree"]);
        assert_eq!(measure::delta(&a, &b)?["baseline"], 0);
        assert!(
            shot("paragraph", "cold")?
                .diff(&shot("paragraph", "given")?)?
                .1
                > 8
        );
    }
    Ok(())
}

#[test]
fn paragraph_replays_all_five_controls_at_phone_size() -> Result {
    let dir = archive("flutter-strut-resets");
    let row = measure::score(
        &dir,
        "paragraph",
        View {
            w: 390,
            h: 844,
            z: 1,
        },
    )?;
    validate(&row)?;
    let data = read(dir.join("results.json"))?;
    assert!(same_numbers(&row, &data["rows"][0]));
    Ok(())
}
