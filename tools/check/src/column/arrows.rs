//! An application draws the triangle in its own UIKit Background. The
//! directly set signed distance is the only model value this host proves.
use super::{Host, Proofs, Result, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    env, fs,
    path::Path,
    process::Command,
};

pub(crate) const HOST: &str = "mac-catalyst-detached-custom-background";
pub(crate) const FIXTURE: &str = ".github/pr-evidence/apple-arrows/captures/observations.json";
const DIR: &str = ".github/pr-evidence/apple-arrows";
const CELL: &str = "style.popoverArrowOffset=";
const DP: &str = "style.popoverArrowOffset=length:dp";
const PICTURE: &str = "top-given (light, detached custom UIKit Background, application triangle, directly set signed offset)";
const VIEWS: [&str; 4] = ["390x844-1", "390x844-2", "1440x920-1", "1440x920-2"];
const EDGES: [&str; 4] = ["top", "bottom", "left", "right"];
const SCORES: &str = include_str!("../../../../.github/pr-evidence/apple-arrows/forms.tsv");
type Findings = BTreeMap<String, String>;

fn host() -> Host {
    Host {
        host: HOST.into(),
        source: "Mac Catalyst detached custom UIKit Background, application-provided 24×12 pt white triangle on black, directly set signed arrowOffset (+14 and −18 pt), scripts/platforms/value-host/Popovers.swift".into(),
        options: Vec::new(),
    }
}

// Bind both parts of the compiled host, the comparison code and the
// negative controls. A new ledger alone cannot replace the measurements.
fn archive() -> Result {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let dir = root.join(DIR);
    let mut files = [
        "Arrows.swift",
        "capture.sh",
        "replay.sh",
        "inputs.mts",
        "render.mts",
        "direct.mts",
        "check.mts",
        "forms.mts",
        "forms.test.mts",
        "findings.json",
        "direct.tsv",
        "effects.tsv",
        "forms.tsv",
    ]
    .map(|name| dir.join(name))
    .to_vec();
    files.push(root.join("scripts/platforms/value-host/Popovers.swift"));
    files.push(root.join("adapters/render-gpui/fonts/DroidSansFallback.ttf"));
    for entry in fs::read_dir(dir.join("captures"))? {
        files.push(entry?.path());
    }
    files.sort_by(|a, b| a.file_name().cmp(&b.file_name()));
    let mut hash = Sha256::new();
    for path in files {
        hash.update(
            path.file_name()
                .ok_or("missing arrow file name")?
                .as_encoded_bytes(),
        );
        hash.update(Sha256::digest(fs::read(path)?));
    }
    if format!("{:x}", hash.finalize())
        != "9185b4fb8af3be8c30f208060e014f1e7e6e8ae619aa6e8dfe61877b792a8911"
    {
        return Err("changed detached custom Background evidence".into());
    }
    Ok(())
}

fn findings() -> Result<Findings> {
    let cells: Findings = serde_json::from_str(include_str!(
        "../../../../.github/pr-evidence/apple-arrows/findings.json"
    ))?;
    if cells.len() != 35 || !cells.contains_key(DP) {
        return Err("missing signed offset controls".into());
    }
    for (id, finding) in &cells {
        let expected = if id == DP {
            format!("shown in {PICTURE}")
        } else {
            format!("same picture as the proven {PICTURE} with 14 dp")
        };
        if !id.starts_with(CELL) || finding != &expected {
            return Err(format!("foreign arrow claim {id}").into());
        }
    }
    Ok(cells)
}

fn scores(text: &str, cells: &Findings) -> Result {
    let direct = include_str!("../../../../.github/pr-evidence/apple-arrows/direct.tsv");
    let mut equal = BTreeMap::new();
    for line in direct.lines().skip(1) {
        let fields: Vec<_> = line.split('\t').collect();
        if let &[view, key, "0", sdk, draw, "0"] = fields.as_slice()
            && sdk == draw
        {
            equal.insert((view, key), sdk);
        }
    }
    let mut seen = BTreeSet::new();
    for line in text.lines().skip(1) {
        let fields: Vec<_> = line.split('\t').collect();
        let &[view, edge, id, dp, value, basis, omit, other, hash, "equal"] = fields.as_slice()
        else {
            return Err("invalid or unequal custom arrow comparison".into());
        };
        let variant = match dp {
            "14" => "given",
            "-18" => "other",
            _ => return Err("unexpected arrow offset".into()),
        };
        let key = format!("{edge}-{variant}");
        if !VIEWS.contains(&view)
            || !EDGES.contains(&edge)
            || !cells.contains_key(id)
            || !seen.insert((view, edge, id, dp))
            || equal.get(&(view, key.as_str())) != Some(&hash)
            || !equal.contains_key(&(view, format!("{edge}-omitted").as_str()))
            || omit.parse::<usize>()? <= 8
            || other.parse::<usize>()? <= 8
        {
            return Err(format!("invalid signed offset {view} {edge} {id} {dp}").into());
        }
        if id
            .split_once(':')
            .is_some_and(|(_, unit)| super::apple::UNITS.contains(&unit))
        {
            let basis = basis.parse::<f64>()?;
            if !basis.is_finite()
                || basis <= 0.0
                || value.parse::<f64>()? != dp.parse::<f64>()? / basis
            {
                return Err("incorrect arrow font basis".into());
            }
        } else if !value.is_empty() || !basis.is_empty() {
            return Err("unexpected arrow font metric".into());
        }
    }
    if seen.len() != VIEWS.len() * EDGES.len() * 2 * cells.len() {
        return Err("missing signed offset comparison".into());
    }
    Ok(())
}

fn views() -> Findings {
    VIEWS
        .map(|view| (format!("{}x", view.replace('-', "@")), "equal".to_string()))
        .into()
}

fn check(proofs: &Proofs, gaps: &BTreeSet<&str>, cells: &Findings) -> Result {
    let prefix = format!("{HOST} ");
    let entry = host();
    if proofs.hosts.get(HOST) != Some(&entry)
        || proofs
            .hosts
            .iter()
            .any(|(k, h)| k != HOST && (h.host == HOST || h.source == entry.source))
        || proofs
            .cells
            .iter()
            .any(|(k, v)| !k.starts_with(&prefix) && v.contains(PICTURE))
        || proofs
            .cells
            .keys()
            .filter(|k| k.starts_with(&prefix))
            .count()
            != cells.len()
        || proofs
            .series
            .keys()
            .filter(|k| k.starts_with(&prefix))
            .count()
            != cells.len()
    {
        return Err("missing or misattributed custom Background evidence".into());
    }
    let required = views();
    for (id, finding) in cells {
        let key = format!("{prefix}{id}");
        if !gaps.contains(id.as_str())
            || proofs.cells.get(&key) != Some(finding)
            || proofs.series.get(&key) != Some(&required)
        {
            return Err(format!("unsupported detached Background claim {id}").into());
        }
    }
    Ok(())
}

pub(super) fn verify(proofs: &Proofs, web: &Value) -> Result {
    archive()?;
    let cells = findings()?;
    scores(SCORES, &cells)?;
    let gaps = super::inventory(web)?
        .into_iter()
        .filter(|(_, row)| row["status"] == "unsupported" && row["reason"] == super::NO_PROOF)
        .map(|(cell, _)| cell)
        .collect();
    check(proofs, &gaps, &cells)
}

fn add(proofs: &mut Proofs, cells: Findings) {
    proofs.hosts.insert(HOST.into(), host());
    for (cell, finding) in cells {
        let key = format!("{HOST} {cell}");
        proofs.cells.insert(key.clone(), finding);
        proofs.series.insert(key, views());
    }
}

pub(crate) fn run(record: bool) -> Result {
    archive()?;
    let tool = env::var_os("DUI_DRAW_MODELS").unwrap_or_else(|| {
        "adapters/render-gpui/tools/draw-models/target/debug/draw-models".into()
    });
    if !Command::new("bash")
        .arg(format!("{DIR}/replay.sh"))
        .arg(tool)
        .status()?
        .success()
    {
        return Err("detached custom Background replay failed".into());
    }
    let mut proofs: Proofs = serde_json::from_slice(&fs::read(super::LEDGER)?)?;
    if record && !proofs.hosts.contains_key(HOST) {
        if proofs
            .cells
            .keys()
            .chain(proofs.series.keys())
            .any(|key| key.split_once(' ').is_some_and(|(name, _)| name == HOST))
        {
            return Err("orphaned custom Background findings".into());
        }
        add(&mut proofs, findings()?);
        super::validate_proofs(&proofs)?;
        fs::write(
            super::LEDGER,
            format!("{}\n", serde_json::to_string_pretty(&proofs)?),
        )?;
    } else {
        super::validate_proofs(&proofs)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn complete() -> Result<Proofs> {
        let mut proofs = Proofs::default();
        add(&mut proofs, findings()?);
        Ok(proofs)
    }

    #[test]
    fn only_the_detached_background_can_claim_these_offsets() -> Result {
        let cells = findings()?;
        let gaps = cells.keys().map(String::as_str).collect();
        let mut proofs = complete()?;
        check(&proofs, &gaps, &cells)?;
        let row = super::super::from_host(DP, &proofs);
        assert_eq!(row.fixture.as_deref(), Some(FIXTURE));
        assert!(row.check.is_some_and(|s| s.ends_with(" -- custom-arrows")));
        assert!(row.detail.is_some_and(|s| s.contains(PICTURE)));
        assert!(check(&proofs, &BTreeSet::new(), &cells).is_err());
        for wrong in [
            "iphone-values",
            "appkit-values",
            "uikit-values",
            "stock-popover",
        ] {
            let mut copy = complete()?;
            copy.hosts.get_mut(HOST).ok_or("host")?.host = wrong.into();
            assert!(check(&copy, &gaps, &cells).is_err());
            let mut transfer = complete()?;
            transfer
                .cells
                .insert(format!("{wrong} {DP}"), cells[DP].clone());
            assert!(check(&transfer, &gaps, &cells).is_err());
        }
        proofs.hosts.get_mut(HOST).ok_or("host")?.source = "System placement".into();
        assert!(check(&proofs, &gaps, &cells).is_err());
        Ok(())
    }

    #[test]
    fn no_size_edge_margin_or_partial_series_credit() -> Result {
        let cells = findings()?;
        let gaps = cells.keys().map(String::as_str).collect();
        for other in [
            "popoverArrowWidth=length:dp",
            "popoverArrowHeight=length:dp",
            "popoverArrowEdge=top",
            "popoverArrowEdge=auto",
            "placementMarginTop=length:dp",
        ] {
            let mut proofs = complete()?;
            proofs
                .cells
                .insert(format!("{HOST} style.{other}"), cells[DP].clone());
            assert!(check(&proofs, &gaps, &cells).is_err());
        }
        let mut proofs = complete()?;
        let key = format!("{HOST} {CELL}length:ic");
        proofs.cells.insert(key.clone(), cells[DP].clone());
        assert!(check(&proofs, &gaps, &cells).is_err());
        for outcome in ["near", "different", "unrenderable"] {
            let mut proofs = complete()?;
            proofs
                .series
                .get_mut(&key)
                .ok_or("series")?
                .insert("1440x920@2x".into(), outcome.into());
            assert!(check(&proofs, &gaps, &cells).is_err());
        }
        let mut proofs = complete()?;
        proofs.series.remove(&key);
        assert!(check(&proofs, &gaps, &cells).is_err());
        Ok(())
    }

    #[test]
    fn both_signs_need_every_edge_hash_and_visible_controls() -> Result {
        archive()?;
        let cells = findings()?;
        scores(SCORES, &cells)?;
        let row = SCORES.lines().nth(1).ok_or("no sample")?;
        assert!(scores(&SCORES.replacen(&format!("{row}\n"), "", 1), &cells).is_err());
        assert!(scores(&format!("{SCORES}{row}\n"), &cells).is_err());
        for (index, bad) in [
            (0, "390x844-3"),
            (1, "auto"),
            (2, "style.popoverArrowEdge=left"),
            (3, "0"),
            (6, "8"),
            (7, "0"),
            (8, "unrelated"),
            (9, "near"),
        ] {
            let mut fields: Vec<_> = row.split('\t').collect();
            fields[index] = bad;
            assert!(scores(&SCORES.replacen(row, &fields.join("\t"), 1), &cells).is_err());
        }
        assert!(scores(&SCORES.replace("\t-18\t", "\t14\t"), &cells).is_err());
        Ok(())
    }
}
