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
    /// Not proven: dui's picture is not Chrome's, or dui reports that it does not draw them.
    pub failing: Vec<Failing>,
    /// Drawn with the line height of the font. The others get 24px, and these would then hide
    /// a difference.
    pub normal_line_height: BTreeSet<String>,
    /// Values that change no pixel by definition, each with the test that shows it.
    pub cannot_show: BTreeMap<String, Proof>,
}

/// Cells that fail for one reason, and the issue that has them.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Failing {
    pub reason: String,
    pub issue: u32,
    pub cells: BTreeSet<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Proof {
    pub reason: String,
    file: String,
    test: String,
}

impl Known {
    pub fn read() -> Result<Self> {
        Ok(serde_json::from_str(include_str!(
            "../../../../../adapters/render-web/model-validator/picture-check.json"
        ))?)
    }

    pub fn failing(&self) -> impl Iterator<Item = &String> {
        self.failing.iter().flat_map(|group| &group.cells)
    }

    pub fn names(&self) -> impl Iterator<Item = &String> {
        let sets = self
            .normal_line_height
            .iter()
            .chain(self.cannot_show.keys());
        self.failing().chain(sets)
    }

    /// The cells whose named test is gone.
    pub fn without_test(&self, repo: &Path) -> Vec<String> {
        let has = |proof: &Proof| {
            let name = format!("fn {}(", proof.test);
            fs::read_to_string(repo.join(&proof.file)).is_ok_and(|source| {
                let mut tests = source.split("#[test]").skip(1);
                tests.any(|test| test.trim_start().starts_with(&name))
            })
        };
        let gone = self.cannot_show.iter().filter(|(_, proof)| !has(proof));
        gone.map(|(cell, proof)| format!("{cell}: {} in {}", proof.test, proof.file))
            .collect()
    }
}

/// `gained` cells have no proof in the column for another reason, such as a placeholder.
pub fn outcome(proven: bool, passes: bool, failing: bool) -> &'static str {
    match (proven, passes, failing) {
        (_, true, true) => "proven",
        (true, true, false) | (false, false, _) => "same",
        (true, false, _) => "lost",
        (false, true, false) => "gained",
    }
}

/// The cells of the column whose picture has to be equal to Chrome's.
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
        let shows = rows.iter().any(|row| row.shows());
        let cannot_show = known.cannot_show.get(cell);
        if faults.is_empty() && !shows && cannot_show.is_none() {
            faults.push("no size shows an effect of the value".to_owned());
        }
        let passes = faults.is_empty();
        let failing = known
            .failing
            .iter()
            .find(|group| group.cells.contains(cell));
        let entry = json!({
            "cell": cell,
            "passes": passes,
            "cannotShow": cannot_show.map(|proof| &proof.reason),
            "faults": faults,
            "reason": failing.map(|group| &group.reason),
            "issue": failing.map(|group| group.issue),
        });
        if shows && cannot_show.is_some() {
            table.entry("visible").or_default().push(entry.clone());
        }
        let place = outcome(supported.contains(cell), passes, failing.is_some());
        table.entry(place).or_default().push(entry);
    }
    table
}
