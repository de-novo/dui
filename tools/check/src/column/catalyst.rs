//! Only the attributed-string controls have this evidence. An ordinary
//! UILabel adds leading, and a Mac Catalyst capture cannot certify an iPhone.
use super::{Host, Proofs, Result, Value, apple::UNITS};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};

pub(crate) const HOST: &str = "mac-catalyst-attributed-text";
pub(super) const KEY: &str = "mac-catalyst-attributed-text@metrics";
pub(crate) const FIXTURE: &str = ".github/pr-evidence/apple-text-metrics/captures/samples.json";
const VIEWS: [&str; 4] = ["390x844-1", "390x844-2", "1440x920-1", "1440x920-2"];
const PROPERTIES: [(&str, u32); 2] = [("fixedGlyphAdvance", 24), ("paragraphSpacingBefore", 10)];

fn host() -> Host {
    const SOURCE: &str = "Mac Catalyst attributed text, TextKit offscreen, .github/pr-evidence/apple-text-metrics/Text.swift";
    Host {
        host: HOST.into(),
        source: SOURCE.into(),
        options: vec!["--metric-lengths".into()],
    }
}

// Cover the SDK program and its inputs, all 40 native windows, the
// comparator and its four reports. Never regenerate this pin from a ledger.
fn archive() -> Result {
    let dir =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.github/pr-evidence/apple-text-metrics");
    let mut paths = [
        "Text.swift",
        "capture.sh",
        "check.mts",
        "findings.json",
        "images.tsv",
        "fractions.tsv",
        "scores.tsv",
    ]
    .map(|name| dir.join(name))
    .to_vec();
    for entry in fs::read_dir(dir.join("captures"))? {
        paths.push(entry?.path());
    }
    paths.sort();
    let mut hash = Sha256::new();
    for path in paths {
        hash.update(
            path.file_name()
                .ok_or("missing capture name")?
                .as_encoded_bytes(),
        );
        hash.update(Sha256::digest(fs::read(path)?));
    }
    if format!("{:x}", hash.finalize())
        != "5599708ed119b164d477020f3a48f029e0607cf67f1bb46f94d3f7cc97564e1f"
    {
        return Err("changed Mac Catalyst attributed text evidence".into());
    }
    Ok(())
}

const SCORES: &str = include_str!("../../../../.github/pr-evidence/apple-text-metrics/scores.tsv");

fn scores(text: &str) -> Result {
    let mut lines = text.lines();
    if lines.next()
        != Some("viewport\tproperty\tunit\tbasis\tvalue\talternate\tomissionMarks\talternateMarks")
    {
        return Err("invalid attributed text score header".into());
    }
    let mut seen = BTreeSet::new();
    for line in lines {
        let fields: Vec<_> = line.split('\t').collect();
        let &[
            view,
            property,
            unit,
            basis,
            value,
            alternate,
            omission,
            effect,
        ] = fields.as_slice()
        else {
            return Err("invalid attributed text score".into());
        };
        let amount = PROPERTIES
            .iter()
            .find(|(name, _)| *name == property)
            .map(|(_, n)| f64::from(*n))
            .ok_or("foreign attributed text property")?;
        let basis = basis.parse::<f64>()?;
        if !VIEWS.contains(&view)
            || !UNITS.contains(&unit)
            || !seen.insert((view, property, unit))
            || !basis.is_finite()
            || basis <= 0.0
            || !(2.0 * amount / basis).is_finite()
            || value.parse::<f64>()? != amount / basis
            || alternate.parse::<f64>()? != 2.0 * amount / basis
            || omission.parse::<u64>()? <= 8
            || effect.parse::<u64>()? <= 8
        {
            return Err(format!(
                "invalid or duplicate attributed text score for {view} {property} {unit}"
            )
            .into());
        }
    }
    if seen.len() != VIEWS.len() * PROPERTIES.len() * UNITS.len() {
        return Err("incomplete attributed text scores".into());
    }
    Ok(())
}

fn expected() -> BTreeMap<String, String> {
    let mut cells = BTreeMap::new();
    for (name, amount) in PROPERTIES {
        for unit in UNITS {
            cells.insert(
                format!("style.{name}=length:{unit}"),
                format!("same picture as the proven {name} (light) with {amount} dp"),
            );
        }
    }
    cells
}

fn check(proofs: &Proofs, gaps: &BTreeSet<&str>) -> Result {
    let cells = expected();
    let (entry, registered) = super::apple::controls(include_str!(
        "../../../../adapters/render-gpui/scripts/metric-lengths/catalyst.json"
    ))?;
    if entry != host() || registered != cells {
        return Err("changed Mac Catalyst attributed text controls".into());
    }
    let prefix = format!("{KEY} ");
    let series = format!("{HOST} ");
    if proofs.hosts.get(KEY) != Some(&host())
        || proofs
            .hosts
            .iter()
            .any(|(key, item)| key != KEY && item.host == HOST)
        || proofs
            .cells
            .keys()
            .filter(|k| k.starts_with(&prefix))
            .count()
            != cells.len()
        || proofs
            .series
            .keys()
            .filter(|k| k.starts_with(&series))
            .count()
            != cells.len()
    {
        return Err("missing or foreign Mac Catalyst attributed text entry".into());
    }
    for (cell, finding) in cells {
        if !gaps.contains(cell.as_str())
            || proofs.cells.get(&format!("{prefix}{cell}")) != Some(&finding)
            || !proofs
                .series
                .get(&format!("{series}{cell}"))
                .is_some_and(|views| {
                    views.len() == VIEWS.len()
                        && VIEWS.iter().all(|view| {
                            views
                                .get(&format!("{}x", view.replace('-', "@")))
                                .is_some_and(|v| v == "equal")
                        })
                })
        {
            return Err(format!(
                "ineligible or incomplete Mac Catalyst attributed text proof for {cell}"
            )
            .into());
        }
    }
    Ok(())
}

pub(super) fn verify(proofs: &Proofs, web: &Value) -> Result {
    archive()?;
    scores(SCORES)?;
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

    fn complete() -> Proofs {
        let mut proofs = Proofs::default();
        proofs.hosts.insert(KEY.into(), host());
        for (cell, finding) in expected() {
            proofs.cells.insert(format!("{KEY} {cell}"), finding);
            proofs.series.insert(
                format!("{HOST} {cell}"),
                ["390x844@1x", "390x844@2x", "1440x920@1x", "1440x920@2x"]
                    .map(|view| (view.to_owned(), "equal".to_owned()))
                    .into(),
            );
        }
        proofs
    }

    #[test]
    fn only_exact_attributed_equivalences_in_all_four_views() -> Result {
        let cells = expected();
        let gaps = cells.keys().map(String::as_str).collect();
        let mut proofs = complete();
        assert_eq!(proofs.cells.len(), 20);
        check(&proofs, &gaps)?;
        let cell = "style.fixedGlyphAdvance=length:ch";
        let row = super::super::from_host(cell, &proofs);
        assert_eq!(row.fixture.as_deref(), Some(FIXTURE));
        assert!(row.check.is_some_and(|s| s.ends_with(
            "--host mac-catalyst-attributed-text --metric-lengths --filter fixedGlyphAdvance"
        )));
        assert!(check(&proofs, &BTreeSet::new()).is_err());
        let key = format!("{HOST} {cell}");
        for outcome in ["near", "different", "unrenderable"] {
            proofs
                .series
                .get_mut(&key)
                .ok_or("series")?
                .insert("390x844@1x".into(), outcome.into());
            assert!(check(&proofs, &gaps).is_err());
        }
        proofs
            .series
            .get_mut(&key)
            .ok_or("series")?
            .remove("390x844@1x");
        assert!(check(&proofs, &gaps).is_err());
        proofs
            .series
            .get_mut(&key)
            .ok_or("series")?
            .insert("390x844@3x".into(), "equal".into());
        assert!(check(&proofs, &gaps).is_err());
        proofs.series.remove(&key);
        assert!(check(&proofs, &gaps).is_err());
        Ok(())
    }

    #[test]
    fn rejects_wrong_hosts_direct_claims_and_substitution() -> Result {
        let cells = expected();
        let gaps = cells.keys().map(String::as_str).collect();
        for wrong in ["appkit-values", "iphone-values", "uikit-values"] {
            let mut proofs = complete();
            proofs.hosts.get_mut(KEY).ok_or("host")?.host = wrong.into();
            assert!(check(&proofs, &gaps).is_err());
        }
        let mut proofs = complete();
        proofs.hosts.insert("copy".into(), host());
        assert!(check(&proofs, &gaps).is_err());
        let mut proofs = complete();
        let key = format!("{KEY} style.paragraphSpacingBefore=length:rlh");
        proofs.cells.insert(
            key.clone(),
            "shown in paragraphSpacingBefore (light)".into(),
        );
        assert!(check(&proofs, &gaps).is_err());
        proofs.cells.remove(&key);
        assert!(check(&proofs, &gaps).is_err());
        proofs.cells.insert(
            format!("{KEY} style.fontLeading=length:rlh"),
            "shown in leading".into(),
        );
        assert!(check(&proofs, &gaps).is_err());
        Ok(())
    }

    #[test]
    fn missing_duplicate_or_ineffective_controls_do_not_count() -> Result {
        archive()?;
        scores(SCORES)?;
        let first = SCORES.lines().nth(1).ok_or("score")?;
        assert!(scores(&format!("{SCORES}{first}\n")).is_err());
        assert!(scores(&SCORES.replacen(&format!("{first}\n"), "", 1)).is_err());
        for (index, bad) in [
            (0, "390x844-3"),
            (1, "fontLeading"),
            (2, "em"),
            (3, "NaN"),
            (3, "0"),
            (4, "1"),
            (5, "1"),
            (6, "8"),
            (7, "0"),
        ] {
            let mut fields: Vec<_> = first.split('\t').collect();
            fields[index] = bad;
            assert!(scores(&SCORES.replacen(first, &fields.join("\t"), 1)).is_err());
        }
        Ok(())
    }
}
