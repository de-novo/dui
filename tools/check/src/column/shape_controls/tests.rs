use super::*;
use serde_json::{Value, json};
use std::collections::BTreeSet;

fn packet(name: &str, file: &str) -> Result<String> {
    Ok(fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../.github/pr-evidence")
            .join(name)
            .join(file),
    )?)
}

#[test]
fn full_arms_only_and_no_unrelated_direct_credit() -> Result {
    let expected = audited()?;
    let mut proofs = Proofs::default();
    controls::register(&mut proofs, &expected)?;
    controls::register(&mut proofs, &expected)?;
    check(&proofs, &expected)?;
    let cells = |host: &str| {
        proofs
            .cells
            .keys()
            .filter_map(|key| key.strip_prefix(&format!("{host} ")).map(str::to_owned))
            .collect::<BTreeSet<_>>()
    };
    let android = cells(ANDROID);
    let swift = cells(TILES);
    let lines = cells(LINES);
    assert_eq!((android.len(), swift.len(), lines.len()), (56, 35, 10));
    assert!(swift.is_subset(&android));
    assert!(android.is_disjoint(&lines));
    assert_eq!(proofs.series.len(), 101);
    for (key, views) in &proofs.series {
        assert_eq!(views.len(), 4);
        assert!(views.values().all(|v| v == "equal"));
        let (_, cell) = key.split_once(' ').ok_or("missing cell")?;
        let row = crate::column::from_host(cell, &proofs);
        assert_eq!(
            row.fixture.as_deref(),
            Some(if lines.contains(cell) { SCORES } else { SHAPES })
        );
    }
    for cell in [
        "style.fontLeading=length:dp",
        "style.rowStripeColor=color",
        "style.listMarkerSize=length:ch",
        "style.borderDashLength=auto",
        "style.borderDashGap=length:px",
        "style.controlSize=inherit",
    ] {
        assert!(!android.contains(cell) && !lines.contains(cell));
    }
    let key = format!("{TILES} style.overflowClipRadius=length:dp");
    proofs
        .series
        .get_mut(&key)
        .ok_or("missing series")?
        .remove("1440x920@2x");
    assert!(check(&proofs, &expected).is_err());
    assert!(controls::register(&mut proofs, &expected).is_err());
    proofs.series = expected.series.clone();
    proofs.cells.insert(
        "other style.overflowClipRadius=length:dp".into(),
        "shown in unrelated control".into(),
    );
    assert!(check(&proofs, &expected).is_err());
    proofs.cells = expected.cells.clone();
    proofs.hosts.get_mut(TILES).ok_or("missing tiles")?.source = "full edge smoothing".into();
    assert!(check(&proofs, &expected).is_err());
    Ok(())
}

#[test]
fn changed_basis_with_consistent_amount_is_still_wrong() -> Result {
    let line = packet("apple-lines", "sources.tsv")?;
    let scores = packet("apple-lines", "scores.tsv")?;
    for (from, to) in [
        (
            "rch\t9.9140625\t0.8069345941686368",
            "rch\t12.66796875\t0.631514030218933",
        ),
        ("1711\t1711", "8\t1711"),
        ("12727e11", "02727e11"),
        ("390x844-1", "390x844-2"),
        ("lines-other", "lines-given"),
        ("lines-given", "rows-given"),
    ] {
        let bad = scores.replacen(from, to, 1);
        assert_ne!(scores, bad);
        assert!(mac::validate(&line, &bad, true).is_err(), "{from}");
    }
    let bad = line.replacen("24,62,100", "24,54,84", 1);
    assert!(mac::validate(&bad, &scores, true).is_err());
    let tiles = packet("apple-treatments", "sources.tsv")?;
    let forms = packet("apple-treatments", "forms.tsv")?;
    for (from, to) in [
        ("292\t-", "0\t-"),
        ("tiles-omitted", "tiles-other"),
        ("0\t-\t-\t[]", "1\t-\t-\t[]"),
    ] {
        let bad = tiles.replacen(from, to, 1);
        assert_ne!(tiles, bad);
        assert!(mac::validate(&bad, &forms, false).is_err());
    }
    assert!(mac::validate(&tiles, &forms.replacen("6550d98a", "97f2bc71", 1), false).is_err());
    Ok(())
}

#[test]
fn invalid_rewrites_and_defaults_do_not_qualify() -> Result {
    let load = |name: &str| -> Result<Vec<Value>> {
        Ok(serde_json::from_str(&packet("android-shapes", name)?)?)
    };
    let sources = load("results.json")?;
    let variants = load("variants.json")?;
    let resets = load("resets.json")?;
    for (field, value) in [
        ("basis", json!(9.9140625)),
        ("direct", json!(1)),
        ("removed", json!(1)),
        ("collision", json!(true)),
        ("effect", json!(8)),
        ("reasons", json!(["unavailable"])),
    ] {
        let mut bad = variants.clone();
        let row = bad
            .iter_mut()
            .find(|r| r["name"] == "dash_two" && r["form"] == "length:ch")
            .ok_or("missing rewrite")?;
        row[field] = value;
        assert!(
            android::validate(&sources, &bad, &resets).is_err(),
            "{field}"
        );
    }
    let mut bad = sources.clone();
    bad[0]["removed"]["vsOmitted"] = json!(1);
    assert!(android::validate(&bad, &variants, &resets).is_err());
    bad[0] = sources[1].clone();
    assert!(android::validate(&bad, &variants, &resets).is_err());
    bad[0] = sources[0].clone();
    bad.iter_mut()
        .find(|r| r["name"] == "field_one")
        .ok_or("missing field")?["direct"] = json!(0);
    assert!(android::validate(&bad, &variants, &resets).is_err());
    for (field, value) in [
        ("wrong", json!(8)),
        ("deleted", json!("round_2_omitted")),
        ("sourceError", json!(1)),
        ("direct", json!(1)),
    ] {
        let mut bad = resets.clone();
        bad.iter_mut()
            .find(|r| r["name"] == "round_2_one_auto")
            .ok_or("missing reset")?[field] = value;
        assert!(android::validate(&sources, &variants, &bad).is_err());
    }
    Ok(())
}

#[test]
fn root_metric_rejects_the_local_basis() -> Result {
    let mut doc = json!({"components":[{"root":{"children":[{"style":[
        {"property":"fontLeading","value":{"kind":"length","unit":"ric","value":8.0 / 18.0}}
    ]}]}}]});
    replay::model(&doc, "fontLeading", "ric", 8., false)?;
    doc["components"][0]["root"]["children"][0]["style"][0]["value"]["value"] = json!(8. / 23.);
    assert!(replay::model(&doc, "fontLeading", "ric", 8., false).is_err());
    Ok(())
}

#[test]
fn only_complete_opaque_pixels_enter_the_comparison() -> Result {
    use png::ColorType::{Rgb, Rgba};
    let rgb = vec![0, 1, 2, 253, 254, 255];
    assert_eq!(replay::opaque_rgb(Rgb, rgb.clone())?, rgb);
    assert_eq!(
        replay::opaque_rgb(Rgba, vec![0, 1, 2, 255, 253, 254, 255, 255])?,
        rgb
    );
    assert!(replay::opaque_rgb(Rgba, vec![0, 1, 2, 255, 253, 254, 255, 254]).is_err());
    for tail in 1..4 {
        assert!(replay::opaque_rgb(Rgba, vec![255; 4 + tail]).is_err());
    }
    for tail in 1..3 {
        assert!(replay::opaque_rgb(Rgb, vec![255; 3 + tail]).is_err());
        assert!(!replay::visible(
            &[0; 29][..27 + tail],
            &[255; 29][..27 + tail]
        ));
    }
    Ok(())
}

#[test]
fn decoding_keeps_the_tile_match_and_filled_edge_difference() -> Result {
    let dir =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.github/pr-evidence/android-shapes");
    let capture = |name: &str| dir.join(format!("390x844-{name}.png"));
    let size = (390, 844);
    let tiles = replay::picture(&capture("sdk-clip_two"), size)?;
    assert_eq!(tiles.len(), 390 * 844 * 3);
    assert!(tiles == replay::picture(&capture("dui-clip_two"), size)?);
    assert!(replay::picture(&capture("sdk-clip_two"), (780, 1688)).is_err());
    let field = replay::picture(&capture("sdk-field_one"), size)?;
    let model = replay::picture(&capture("dui-field_one"), size)?;
    assert!(field != model);
    Ok(())
}

#[test]
fn visibility_requires_nine_changed_pixels_and_more_than_24_in_one_channel() {
    let mut single_channel = [0, 0, 25].repeat(9);
    assert!(replay::visible(&[0; 27], &single_channel));
    single_channel[26] = 24;
    assert!(!replay::visible(&[0; 27], &single_channel));
    assert!(!replay::visible(&[0; 24], &[255; 24]));
    assert!(!replay::visible(&[0; 27], &[24; 27]));
    assert!(!replay::visible(&[0; 27], &[255; 30]));
    assert!(replay::visible(&[0; 27], &[25; 27]));
}

#[test]
fn legacy_ledger_remains_readable_and_ineligible_inventory_is_rejected() -> Result {
    let mut proofs = Proofs::default();
    verify(&proofs, &json!({}))?;
    let expected = audited()?;
    controls::register(&mut proofs, &expected)?;
    let mut inventory:Vec<Value>=proofs.cells.keys()
        .filter_map(|k|k.split_once(' ').map(|(_,cell)|cell)).collect::<BTreeSet<_>>()
        .into_iter().map(|cell|json!({"cell":cell,"status":"unsupported","reason":"no-official-renderer-proof"})).collect();
    verify(&proofs, &json!({"cells":inventory}))?;
    inventory[0]["status"] = json!("supported");
    assert!(verify(&proofs, &json!({"cells":inventory})).is_err());
    Ok(())
}
