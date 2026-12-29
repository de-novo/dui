//! Only the opt-in recording step needs the integration parent. Ordinary
//! column checks also run in source archives and shallow clones.
use super::{Proofs, Result};
use crate::column::{LEDGER, Verdicts};
use serde::de::DeserializeOwned;
use std::{collections::BTreeMap, process::Command};

const BASE: &str = "6b86e4edc378d6654d97176974695d4b051c2ca0";
const PICTURES: &str = "adapters/render-gpui/fixtures/picture-verdicts.json";

fn baseline<T: DeserializeOwned>(base: &str, path: &str) -> Result<T> {
    let output = Command::new("git")
        .args(["show", &format!("{base}:{path}")])
        .output()?;
    if !output.status.success() {
        return Err(format!("unavailable integration parent {base} for {path}").into());
    }
    Ok(serde_json::from_slice(&output.stdout)?)
}

fn keep<T: PartialEq>(base: &BTreeMap<String, T>, now: &BTreeMap<String, T>) -> Result {
    for (key, value) in base {
        if now.get(key) != Some(value) {
            return Err(format!("changed historical comparison {key}").into());
        }
    }
    Ok(())
}

pub(super) fn preserved(now: &Proofs) -> Result {
    preserve(now, BASE, (40, 2452, 211, 6042))
}

pub(in crate::column) fn preserve(
    now: &Proofs,
    base: &str,
    counts: (usize, usize, usize, usize),
) -> Result {
    let prior: Proofs = baseline(base, LEDGER)?;
    let web: Verdicts = baseline(base, PICTURES)?;
    if (
        prior.hosts.len(),
        prior.cells.len(),
        prior.series.len(),
        web.pictures.len(),
    ) != counts
    {
        return Err("unexpected integration snapshot".into());
    }
    keep(&prior.hosts, &now.hosts)?;
    keep(&prior.cells, &now.cells)?;
    keep(&prior.series, &now.series)?;
    keep(&web.pictures, &crate::column::verdicts()?.pictures)
}

#[test]
fn new_groups_do_not_replace_old_warnings() -> Result {
    let before = BTreeMap::from([("first".into(), "unequal")]);
    let mut after = before.clone();
    after.insert("later".into(), "equal");
    keep(&before, &after)?;
    after.insert("first".into(), "equal");
    assert!(keep(&before, &after).is_err());
    after.remove("first");
    assert!(keep(&before, &after).is_err());
    Ok(())
}
