use super::*;
use crate::column::{Verdicts, derive, from_host};
use serde_json::json;

#[test]
fn complete_controls_and_historical_failures_are_both_required() -> Result {
    archive()?;
    let files = ["sources", "effects", "metrics", "before", "after"].map(|name| {
        fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../..")
                .join(DIR)
                .join(format!("{name}.tsv")),
        )
        .expect("tracked measurements")
    });
    let refs = files.each_ref().map(String::as_str);
    for (index, from, to) in [
        (0, "31360\t", "0\t"),
        (
            1,
            "safe-top\tstyle.safeAreaInsets=token",
            "safe-keyboard\tstyle.safeAreaInsets=token",
        ),
        (1, "\t12542\t", "\t8\t"),
        (2, "12.66796875", "9.9140625"),
        (2, "Left-given", "Right-given"),
        (2, "\tch\t", "\trch\t"),
        (3, "\timplicit\t", "\tinherit\t"),
        (4, "390x844-1-rtl", "390x844-1-ltr"),
        (4, "\toverride\t", "\texplicit\t"),
    ] {
        let mut altered = refs;
        let replaced = refs[index].replacen(from, to, 1);
        assert_ne!(replaced, refs[index]);
        altered[index] = &replaced;
        assert!(measurements::validate(altered).is_err(), "{from}");
    }
    let mut repeated = refs;
    repeated[4] = refs[3];
    assert!(measurements::validate(repeated).is_err());
    Ok(())
}

#[test]
fn registration_retains_older_owners_and_excludes_partial_controls() -> Result {
    let mut ledger = Proofs::default();
    let old = "gtk-styles style.anchorPlacement=bottom";
    ledger.hosts.insert(
        "gtk-styles".into(),
        Host {
            host: "gtk-styles".into(),
            source: "earlier".into(),
            options: vec![],
        },
    );
    ledger.cells.insert(old.into(), "shown in bottom".into());
    controls::register(&mut ledger, &expected())?;
    ledger.cells.insert(
        "later style.safeAreaInsets=keyboard".into(),
        "unverified keyboard".into(),
    );
    controls::register(&mut ledger, &expected())?;
    ledger.validate_series()?;
    assert_eq!(ledger.cells.len(), 59);
    assert_eq!(ledger.series.len(), 57);
    assert_eq!(
        ledger
            .cells
            .values()
            .filter(|v| v.starts_with("same picture as the proven "))
            .count(),
        42
    );
    assert_eq!(
        ledger
            .cells
            .values()
            .filter(|v| v.starts_with("shown in "))
            .count(),
        16
    );
    assert_eq!(
        from_host("style.anchorPlacement=bottom", &ledger)
            .fixture
            .as_deref(),
        Some("rules/controls/measured/gtk-styles.v1.json")
    );
    for (cell, fixture) in [
        ("style.safeAreaInsets=start", EDGES),
        ("style.safeAreaInsets=inherit", DIRECT),
        ("style.anchorPlacement=over", DIRECT),
        ("style.placementMarginBottom=length:ric", METRICS),
    ] {
        let row = from_host(cell, &ledger);
        assert_eq!(row.fixture.as_deref(), Some(fixture));
        assert!(row.check.is_some_and(|s| s.ends_with(" -- apple-safe")));
    }
    for cell in [
        "style.anchorPlacement=auto",
        "style.safeAreaInsets=keyboard",
        "style.safeAreaInsets=auto",
        "style.tickMarkSide=before",
        "style.majorTickMarks=number",
        "style.materialUnionDistance=length:ch",
    ] {
        assert_eq!(from_host(cell, &ledger).status, "unsupported");
    }
    Ok(())
}

#[test]
fn reject_transfers_incomplete_series_and_failed_web_proofs() -> Result {
    let key = format!("{SAFE} style.safeAreaInsets=end");
    let mut alias = expected();
    alias.cells.insert(
        "iphone-values style.safeAreaInsets=end".into(),
        alias.cells[&key].clone(),
    );
    assert!(controls::register(&mut alias, &expected()).is_err());
    let mut partial = expected();
    partial
        .series
        .get_mut(&key)
        .ok_or("missing series")?
        .remove("390x844@2x");
    assert!(controls::register(&mut partial, &expected()).is_err());
    let mut wrong = expected();
    wrong.hosts.get_mut(OVERLAY).ok_or("unknown host")?.host = "system-popover".into();
    assert!(controls::register(&mut wrong, &expected()).is_err());
    let mut swapped = expected();
    swapped
        .cells
        .insert(key, "same picture as the proven start".into());
    assert!(controls::register(&mut swapped, &expected()).is_err());
    let cell = "style.safeAreaInsets=end";
    let verdicts = Verdicts {
        chrome: String::new(),
        options: vec![],
        pictures: [("style.safeAreaInsets--end".into(), "differs".into())].into(),
    };
    for web in [
        json!({"status":"unsupported","reason":"assertion-failed"}),
        json!({"status":"supported"}),
    ] {
        assert_eq!(
            derive(cell, &web, &verdicts, &expected())?.status,
            "unsupported"
        );
    }
    Ok(())
}
