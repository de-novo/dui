//! What the check says about a cell beside the verdict that `rules/render/web.json` has.

use super::Row;
use crate::Result;
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};

/// The cells that the check treats in their own way. A cell leaves a list when it no longer
/// needs it, which the check demands. It joins one only by a decision.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Known {
    /// Their difference has no explanation yet, so they keep the verdict they have.
    pub undecided: BTreeMap<String, String>,
    /// Drawn with the line height of the font. The others get 24px, and these would then hide
    /// a difference.
    pub normal_line_height: BTreeSet<String>,
    /// Their reference looks like its baseline, so they prove only that dui equals Chrome.
    pub equality_only: BTreeSet<String>,
    /// Properties without a cell that shows an effect, each with the test that proves it.
    pub proven_by_test: BTreeMap<String, Proof>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Proof {
    file: String,
    test: String,
    /// What the test leaves open.
    #[serde(default, rename = "limit")]
    _limit: Option<String>,
}

impl Known {
    pub fn read() -> Result<Self> {
        Ok(serde_json::from_str(include_str!("known.json"))?)
    }

    pub fn names(&self) -> impl Iterator<Item = &String> {
        let sets = self.normal_line_height.iter().chain(&self.equality_only);
        self.undecided.keys().chain(sets)
    }

    /// The properties whose named test is gone.
    pub fn without_test(&self, repo: &Path) -> Vec<String> {
        let has = |proof: &Proof| {
            let name = format!("fn {}(", proof.test);
            fs::read_to_string(repo.join(&proof.file)).is_ok_and(|source| {
                let mut tests = source.split("#[test]").skip(1);
                tests.any(|test| test.trim_start().starts_with(&name))
            })
        };
        let gone = self.proven_by_test.iter().filter(|(_, proof)| !has(proof));
        gone.map(|(property, proof)| format!("{property}: {} in {}", proof.test, proof.file))
            .collect()
    }
}

pub fn outcome(supported: bool, passes: bool, undecided: bool) -> &'static str {
    match (supported, passes, undecided) {
        (_, false, true) => "undecided",
        (_, true, true) => "decided",
        (true, true, false) | (false, false, false) => "same",
        (true, false, false) => "lost",
        (false, true, false) => "gained",
    }
}

pub fn supported(repo: &Path) -> Result<BTreeSet<String>> {
    let rules: Value = serde_json::from_slice(&fs::read(repo.join("rules/render/web.json"))?)?;
    let cells = rules["cells"].as_array().ok_or("missing cells")?;
    let supported = cells.iter().filter(|cell| cell["status"] == "supported");
    Ok(supported
        .filter_map(|cell| cell["cell"].as_str().map(str::to_owned))
        .collect())
}

pub fn table(repo: &Path, rows: &[Row]) -> Result<BTreeMap<&'static str, Vec<Value>>> {
    Ok(sorted(&supported(repo)?, &Known::read()?, rows))
}

pub fn sorted(
    supported: &BTreeSet<String>,
    known: &Known,
    rows: &[Row],
) -> BTreeMap<&'static str, Vec<Value>> {
    let mut cells = BTreeMap::<&str, Vec<&Row>>::new();
    for row in rows.iter().filter(|row| !row.control) {
        cells.entry(&row.cell).or_default().push(row);
    }
    let mut table = BTreeMap::<_, Vec<_>>::new();
    for (cell, rows) in cells {
        let mut faults: Vec<_> = rows.iter().flat_map(|row| row.faults.clone()).collect();
        let shows = rows.iter().any(|row| row.shown > 0);
        let equality_only = known.equality_only.contains(cell);
        if faults.is_empty() && !shows && !equality_only {
            faults.push("the reference looks like its baseline at every size".to_owned());
        }
        let passes = faults.is_empty();
        let reason = known.undecided.get(cell);
        let entry = json!({
            "cell": cell,
            "passes": passes,
            "equalityOnly": equality_only,
            "faults": faults,
            "reason": reason,
        });
        if shows && equality_only {
            table.entry("visible").or_default().push(entry.clone());
        }
        let place = outcome(supported.contains(cell), passes, reason.is_some());
        table.entry(place).or_default().push(entry);
    }
    table
}
