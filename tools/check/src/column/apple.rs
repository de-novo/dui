//! The SDK fixture lives outside the ordinary appkit-values host. Its
//! equivalences are eligible only as a complete set of measured controls.
use super::{Host, Proofs, Result, Value};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

pub(crate) const FIXTURE: &str = ".github/pr-evidence/apple-metrics/captures/samples.json";
pub(super) const KEY: &str = "appkit-values@metrics";
const VIEWS: [&str; 4] = ["1440x920@1x", "1440x920@2x", "390x844@1x", "390x844@2x"];
pub(super) const UNITS: [&str; 10] = [
    "ch", "ex", "cap", "ic", "lh", "rch", "rex", "rcap", "ric", "rlh",
];

#[derive(Deserialize)]
struct Manifest {
    host: String,
    source: String,
    options: Vec<String>,
    groups: Vec<Group>,
}
#[derive(Deserialize)]
struct Group {
    picture: String,
    controls: BTreeMap<String, u32>,
}

fn expected() -> Result<(Host, BTreeMap<String, String>)> {
    controls(include_str!(
        "../../../../adapters/render-gpui/scripts/metric-lengths/apple.json"
    ))
}

pub(super) fn controls(text: &str) -> Result<(Host, BTreeMap<String, String>)> {
    let manifest: Manifest = serde_json::from_str(text)?;
    let mut cells = BTreeMap::new();
    for group in manifest.groups {
        for (property, amount) in group.controls {
            for unit in UNITS {
                let cell = format!("style.{property}=length:{unit}");
                let finding = format!(
                    "same picture as the proven {} (light) with {amount} dp",
                    group.picture
                );
                if cells.insert(cell, finding).is_some() {
                    return Err("duplicate Apple metric control".into());
                }
            }
        }
    }
    let host = Host {
        host: manifest.host,
        source: manifest.source,
        options: manifest.options,
    };
    Ok((host, cells))
}

// The four-edge equivalences alone cannot certify a fixed alignment size.
// Reject an older ledger when the independently captured size control fails.
fn fixed_sizes(report: &str) -> Result {
    let mut remaining = BTreeSet::from(VIEWS);
    for line in report.lines().skip(1) {
        let fields: Vec<_> = line.split('\t').collect();
        if fields.get(1) != Some(&"dimensions") {
            continue;
        }
        let [size, _, "0", sdk, frame] = fields.as_slice() else {
            return Err("failed fixed alignment comparison".into());
        };
        let (window, scale) = size.rsplit_once('-').ok_or("invalid alignment size")?;
        let view = format!("{window}@{scale}x");
        if !remaining.remove(view.as_str()) || sdk != frame || *sdk != "26,36,110,70" {
            return Err(format!("unexpected alignment comparison for {view}").into());
        }
    }
    if !remaining.is_empty() {
        return Err("missing fixed alignment comparison".into());
    }
    Ok(())
}

pub(super) fn verify(proofs: &Proofs, web: &Value) -> Result {
    fixed_sizes(include_str!(
        "../../../../.github/pr-evidence/apple-metrics/after.tsv"
    ))?;
    let (host, cells) = expected()?;
    let prefix = format!("{KEY} ");
    if proofs.hosts.get(KEY) != Some(&host)
        || proofs
            .cells
            .keys()
            .filter(|key| key.starts_with(&prefix))
            .count()
            != cells.len()
    {
        return Err("missing or foreign Apple metric entry".into());
    }

    let gaps: BTreeSet<_> = super::inventory(web)?
        .into_iter()
        .filter(|(_, item)| item["status"] == "unsupported" && item["reason"] == super::NO_PROOF)
        .map(|(cell, _)| cell)
        .collect();
    for (cell, finding) in cells {
        let series = proofs.series.get(&format!("{} {cell}", host.host));
        if !gaps.contains(cell.as_str())
            || proofs.cells.get(&format!("{KEY} {cell}")) != Some(&finding)
            || !series.is_some_and(|rows| {
                rows.len() == VIEWS.len()
                    && VIEWS
                        .iter()
                        .all(|view| rows.get(*view).is_some_and(|v| v == "equal"))
            })
        {
            return Err(
                format!("ineligible or incomplete Apple metric evidence for {cell}").into(),
            );
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::column::{NO_PROOF, from_host};
    use serde_json::json;

    const CELL: &str = "style.opticalInsetStart=length:rch";
    const ROW: &str = "appkit-values style.opticalInsetStart=length:rch";

    fn complete() -> Result<(Proofs, Value)> {
        let (host, cells) = expected()?;
        let mut proofs = Proofs::default();
        let mut web = vec![];
        for (cell, finding) in cells {
            web.push(json!({"cell":cell, "status":"unsupported","reason":NO_PROOF}));
            proofs.cells.insert(format!("{KEY} {cell}"), finding);
            proofs.series.insert(
                format!("{} {cell}", host.host),
                VIEWS.map(|k| (k.to_owned(), "equal".to_owned())).into(),
            );
        }
        proofs.hosts.insert(KEY.into(), host);
        Ok((proofs, json!({"cells":web})))
    }

    #[test]
    fn an_equivalence_requires_all_four_specific_views() -> Result {
        let (mut proofs, web) = complete()?;
        verify(&proofs, &web)?;
        assert_eq!(proofs.cells.len(), 60);
        let row = from_host(CELL, &proofs);
        assert_eq!(row.fixture.as_deref(), Some(FIXTURE));
        assert!(row.check.is_some_and(|s| {
            s.ends_with("--host appkit-values --metric-lengths --filter alignment")
        }));
        let mut views = proofs.series.remove(ROW).ok_or("missing test series")?;
        assert!(verify(&proofs, &web).is_err());
        views.remove(VIEWS[2]);
        proofs.series.insert(ROW.into(), views.clone());
        assert!(verify(&proofs, &web).is_err());
        views.insert("390x844@3x".into(), "equal".into());
        proofs.series.insert(ROW.into(), views.clone());
        assert!(verify(&proofs, &web).is_err());
        views.remove("390x844@3x");
        views.insert(VIEWS[2].into(), "near".into());
        proofs.series.insert(ROW.into(), views);
        assert!(verify(&proofs, &web).is_err());
        Ok(())
    }

    #[test]
    fn a_stale_claim_cannot_survive_a_changed_web_result_or_foreign_finding() -> Result {
        let (mut proofs, mut web) = complete()?;
        verify(&proofs, &web)?;
        web["cells"][0]["reason"] = json!("placeholder-only");
        assert!(verify(&proofs, &web).is_err());
        web["cells"][0]["reason"] = json!(NO_PROOF);
        web["cells"][0]["status"] = json!("supported");
        assert!(verify(&proofs, &web).is_err());
        web["cells"][0]["status"] = json!("unsupported");
        let key = format!("{KEY} {CELL}");
        let prior = proofs
            .cells
            .insert(key.clone(), "shown in alignment".into())
            .ok_or("cell")?;
        assert!(verify(&proofs, &web).is_err());
        proofs.cells.remove(&key);
        proofs
            .cells
            .insert(format!("{KEY} style.width=length:ch"), prior);
        assert!(verify(&proofs, &web).is_err());
        Ok(())
    }

    #[test]
    fn failed_fixed_dimensions_cannot_reuse_four_edge_credit() {
        let before = include_str!("../../../../.github/pr-evidence/apple-metrics/exceptions.tsv");
        assert!(fixed_sizes(before).is_err());
        let after = include_str!("../../../../.github/pr-evidence/apple-metrics/after.tsv");
        assert!(fixed_sizes(&after.replacen("110,70", "96,64", 1)).is_err());
        assert!(fixed_sizes(&after.replacen("dimensions", "missing", 1)).is_err());
    }

    #[test]
    fn duplicate_comparisons_cannot_overwrite_failures() -> Result {
        let (proofs, _) = complete()?;
        let json = serde_json::to_string(&proofs)?;
        let view = r#""1440x920@1x":"equal""#;
        let duplicate = json.replacen(view, &format!(r#""1440x920@1x":"near",{view}"#), 1);
        assert!(serde_json::from_str::<Proofs>(&duplicate).is_err());
        Ok(())
    }
}
