use super::*;
use crate::column::{Verdicts, derive, from_host};
use serde_json::json;

const OLD: &str = include_str!("../../../../../.github/pr-evidence/apple-inheritance/scores.tsv");
const NEW: &str = include_str!("../../../../../.github/pr-evidence/apple-proof/forms.tsv");
const MODES: &str = include_str!("../../../../../.github/pr-evidence/apple-proof/blends.tsv");

#[test]
fn no_incomplete_or_counterfeit_control() -> Result {
    archive()?;
    for (from, to) in [
        ("390x844-1", "390x844-2"),
        ("\tplacement\t", "\tframe\t"),
        ("\tframe\t", "\talignment\t"),
        (
            "\trtl-edges\topticalInsetEnd",
            "\trtl-edges\topticalInsetStart",
        ),
        ("contentHuggingX", "contentResistanceX"),
        ("\t400\t", "\t401\t"),
        ("\t958\t", "\t8\t"),
        ("\t0\t0\t", "\t9\t9\t"),
        ("99827875", "wrongsha"),
    ] {
        let edit = OLD.replacen(from, to, 1);
        assert_ne!(edit, OLD);
        assert!(measure::trials(&edit, NEW).is_err(), "{from}");
    }
    for (from, to) in [
        ("#anchor.right", "#other.right"),
        ("\tinherit\t", "\tnumber\t"),
        ("12.66796875", "9.9140625"),
        ("length:ch", "length:rlh"),
        ("concentricCornerMinimum", "fontLeading"),
        ("\tdepth\t", "\tplacement\t"),
        ("\tleft\tleft", "\tleft\tplacementMarginLeft"),
        ("\tother\t", "\tgiven\t"),
    ] {
        let edit = NEW.replacen(from, to, 1);
        assert_ne!(edit, NEW);
        assert!(measure::trials(OLD, &edit).is_err());
    }
    assert!(measure::trials(OLD, &NEW.lines().skip(1).collect::<Vec<_>>().join("\n")).is_err());
    for mode in ["destination", "modulate", "xor", "normal"] {
        assert!(measure::layers(&MODES.replacen("plus-darker", mode, 1)).is_err());
    }
    Ok(())
}

#[test]
fn independent_groups_and_repeat_recording_preserve_existing_owners() -> Result {
    let mut ledger = Proofs::default();
    ledger.cells.insert(
        "other style.left=inherit".into(),
        "no visible effect in a different view".into(),
    );
    add(&mut ledger)?;
    add(&mut ledger)?;
    assert_eq!(ledger.cells.len(), 36);
    assert_eq!(ledger.series.len(), 35);
    ledger.validate_series()?;
    for key in ledger.series.keys() {
        assert_eq!(ledger.series[key].len(), 4);
    }
    for p in [
        "edgeConstraint",
        "contentHuggingX",
        "contentResistanceX",
        "opticalInsetTop",
        "opticalInsetStart",
    ] {
        let cell = format!("style.{p}=inherit");
        let row = from_host(&cell, &ledger);
        assert_eq!(row.fixture.as_deref(), Some(FIXTURE));
        assert!(row.check.is_some_and(|s| s.ends_with(" -- apple-controls")));
    }
    for cell in [
        "style.fontLeading=inherit",
        "style.placementMarginTop=inherit",
        "style.materialUnionDistance=length:ch",
        "style.concentricCornerMinimum=none",
    ] {
        assert_eq!(from_host(cell, &ledger).status, "unsupported");
    }
    let web = json!({"status":"unsupported","reason":"assertion-failed"});
    let verdicts = Verdicts {
        chrome: String::new(),
        options: vec![],
        pictures: Default::default(),
    };
    for mode in measure::BLENDS {
        let cell = format!("style.blendMode={mode}");
        assert_eq!(from_host(&cell, &ledger).fixture.as_deref(), Some(BLENDS));
        assert_eq!(
            derive(&cell, &web, &verdicts, &ledger)?.status,
            "unsupported"
        );
    }
    Ok(())
}

#[test]
fn transferred_hosts_and_edited_series_fail_closed() -> Result {
    let required = expected();
    let key = format!("{APPKIT} style.edgeConstraint=inherit");
    for wrong in [
        "iphone-values",
        "uikit-values",
        "swiftui-corners",
        "automatic-placement",
    ] {
        let mut renamed = expected();
        renamed.hosts.get_mut(APPKIT).ok_or("host")?.host = wrong.into();
        assert!(check(&renamed, &required).is_err());
        let mut transfer = expected();
        transfer.cells.insert(
            format!("{wrong} style.edgeConstraint=inherit"),
            required.cells[&key].clone(),
        );
        assert!(check(&transfer, &required).is_err());
    }
    let mut warnings = expected();
    warnings
        .series
        .get_mut(&key)
        .ok_or("view")?
        .insert("390x844@1x".into(), "unequal".into());
    assert!(add(&mut warnings).is_err());
    let mut extra = expected();
    extra.cells.insert(
        format!("{APPKIT} style.fontLeading=inherit"),
        "shown in frame".into(),
    );
    assert!(check(&extra, &required).is_err());
    let mut missing = expected();
    missing.cells.remove(&key);
    assert!(add(&mut missing).is_err());
    Ok(())
}
