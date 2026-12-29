//! Verify the reviewed Compose equivalences independently of the column writer.
//! The opt-in SDK replay measures the effects. A single matching image cannot
//! replace any of the four mandatory observations.
use super::{Host, Proofs, Result, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};

pub(crate) const FIXTURE: &str = ".github/pr-evidence/compose-style-controls/native/facts-0.json";
pub(super) const KEY: &str = "compose-styles@metrics";
const HOST: &str = "compose-styles";
const VIEWS: [&str; 4] = ["1440x920@1x", "1440x920@2x", "390x844@1x", "390x844@2x"];

fn archive() -> Result {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../.github/pr-evidence/compose-style-controls");
    let bytes = fs::read(dir.join("sha256.json"))?;
    if format!("{:x}", Sha256::digest(&bytes))
        != "fc119ffeaf80ed11714ed6a2f926a5856e3d64a17010381444c7504f6ccd2182"
    {
        return Err("changed Compose capture manifest".into());
    }
    let data: Value = serde_json::from_slice(&bytes)?;
    for (file, hash) in data["files"]
        .as_object()
        .ok_or("missing Compose captures")?
    {
        let input = fs::read(dir.join("native").join(file))?;
        if format!("{:x}", Sha256::digest(input))
            != hash.as_str().ok_or("invalid Compose digest")?
        {
            return Err(format!("changed Compose input {file}").into());
        }
    }
    Ok(())
}

fn findings() -> BTreeMap<String, String> {
    let mut expected = BTreeMap::new();
    let mut add = |property: &str, picture: &str, amount: &str, units: &str| {
        let finding = format!("same picture as the proven style.{picture} (light) with {amount}");
        for unit in units.split_whitespace() {
            let form = if unit == "clamp" {
                unit.to_string()
            } else {
                format!("length:{unit}")
            };
            expected.insert(format!("style.{property}={form}"), finding.clone());
        }
    };
    let metric = "cap ch ex ic lh rcap rch rex ric rlh";
    add(
        "listMarkerGap",
        "bullets_default",
        "0.25 em",
        "clamp cqb cqh cqi cqmax cqmin cqw dp dvh dvw lvh lvw pt px rem sp svh svw vh vmax vmin vw",
    );
    add(
        "listMarkerSize",
        "bullets_default",
        "0.25 em",
        "clamp cqmax dp dvh lvh pt px rem sp svh vh vmax",
    );
    add(
        "listMarkerGap",
        "bullets_fixture_default",
        "0.25 em",
        metric,
    );
    add(
        "listMarkerSize",
        "bullets_fixture_default",
        "0.25 em",
        "cap ic lh rcap rch rex ric rlh",
    );
    for (side, value) in [
        ("Start", "3 dp"),
        ("End", "3 dp"),
        ("Top", "2 dp"),
        ("Bottom", "2 dp"),
    ] {
        add(
            &format!("textBackgroundSpread{side}"),
            "text_background_word_border",
            value,
            metric,
        );
    }
    expected
}

fn check(proofs: &Proofs, gaps: &BTreeSet<&str>) -> Result {
    let base = proofs.hosts.get(HOST).ok_or("missing Compose host")?;
    let entry = Host {
        host: HOST.into(),
        source: base.source.clone(),
        options: vec!["--metric-lengths".into()],
    };
    let expected = findings();
    let prefix = format!("{KEY} ");
    if proofs.hosts.get(KEY) != Some(&entry)
        || proofs
            .cells
            .keys()
            .filter(|name| name.starts_with(&prefix))
            .count()
            != expected.len()
    {
        return Err("missing or foreign Compose length entry".into());
    }
    for (cell, finding) in expected {
        let observations = proofs.series.get(&format!("{HOST} {cell}"));
        if !gaps.contains(cell.as_str())
            || proofs.cells.get(&format!("{KEY} {cell}")) != Some(&finding)
            || !observations.is_some_and(|rows| {
                rows.len() == VIEWS.len()
                    && VIEWS
                        .iter()
                        .all(|v| rows.get(*v).is_some_and(|s| s == "equal"))
            })
        {
            return Err(format!("incomplete Compose length evidence for {cell}").into());
        }
    }
    Ok(())
}

pub(super) fn verify(proofs: &Proofs, web: &Value) -> Result {
    archive()?;
    let gaps = super::inventory(web)?
        .into_iter()
        .filter(|(_, row)| row["status"] == "unsupported" && row["reason"] == super::NO_PROOF)
        .map(|(cell, _)| cell)
        .collect();
    check(proofs, &gaps)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_missing_or_reclassified_and_foreign_controls() -> Result {
        let mut proofs = Proofs::default();
        for (key, options) in [(HOST, vec![]), (KEY, vec!["--metric-lengths".into()])] {
            proofs.hosts.insert(
                key.into(),
                Host {
                    host: HOST.into(),
                    source: "SDK".into(),
                    options,
                },
            );
        }
        let expected = findings();
        assert_eq!(expected.len(), 92);
        let gaps = expected.keys().map(String::as_str).collect();
        for (cell, finding) in &expected {
            proofs
                .cells
                .insert(format!("{KEY} {cell}"), finding.clone());
            proofs.series.insert(
                format!("{HOST} {cell}"),
                VIEWS.map(|v| (v.into(), "equal".into())).into(),
            );
        }
        check(&proofs, &gaps)?;
        let key = format!("{HOST} style.listMarkerGap=length:px");
        let rows = proofs.series.remove(&key).ok_or("missing test series")?;
        assert!(check(&proofs, &gaps).is_err());
        for change in [None, Some("near")] {
            let mut altered = rows.clone();
            altered.remove(VIEWS[0]);
            if let Some(value) = change {
                altered.insert(VIEWS[0].into(), value.into());
            }
            proofs.series.insert(key.clone(), altered);
            assert!(check(&proofs, &gaps).is_err());
        }
        proofs.series.insert(key, rows);
        let finding = format!("{KEY} style.listMarkerGap=length:px");
        let old = proofs
            .cells
            .remove(&finding)
            .ok_or("missing test finding")?;
        assert!(check(&proofs, &gaps).is_err());
        proofs.cells.insert(
            finding.clone(),
            "shown in style.bullets_default (light)".into(),
        );
        assert!(check(&proofs, &gaps).is_err());
        proofs.cells.insert(finding, old.clone());
        proofs
            .cells
            .insert(format!("{KEY} style.listMarkerSize=length:ch"), old);
        assert!(check(&proofs, &gaps).is_err());
        Ok(())
    }
}
