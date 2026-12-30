//! What the picture check found for the cells that have a fixture (`picture-check.json`).
//!
//! `gpui-pictures cells` compares dui's picture of each cell with the reference page in Chrome.
//! It decides the verdicts: it fails when this list and its pictures do not agree, in both
//! directions. The list is kept by hand, because every group needs its reason and an issue.
use crate::{Result, cells::Cell};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Lists {
    /// Their picture is not Chrome's, or dui reports that it does not draw them.
    failing: Vec<Failing>,
    /// Only the check reads this one.
    #[serde(rename = "normalLineHeight")]
    _normal_line_height: BTreeSet<String>,
    /// Values that change no pixel by definition, each with the test that shows it.
    cannot_show: BTreeMap<String, Proof>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Failing {
    reason: String,
    issue: u32,
    cells: BTreeSet<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Proof {
    reason: String,
    file: String,
    test: String,
}

pub struct Verdicts(Lists);

impl Verdicts {
    pub fn load() -> Result<Self> {
        Ok(Self(serde_json::from_str(include_str!(
            "../picture-check.json"
        ))?))
    }

    /// Why the cell is not supported. `None` when its picture proves it.
    pub fn failure(&self, cell: &Cell) -> Option<String> {
        let failing = self.0.failing.iter().find(|f| f.cells.contains(&cell.id))?;
        Some(format!("{} See #{}.", failing.reason, failing.issue))
    }

    /// Why a supported cell shows nothing.
    pub fn cannot_show(&self, cell: &Cell) -> Option<String> {
        let proof = self.0.cannot_show.get(&cell.id)?;
        Some(format!(
            "Changes no pixel by definition. {} The test {} in {} shows it.",
            proof.reason, proof.test, proof.file
        ))
    }

    /// The names of the lists that `cells` does not have.
    pub fn unknown(&self, cells: &[Cell]) -> Vec<&str> {
        let known: BTreeSet<_> = cells.iter().map(|cell| cell.id.as_str()).collect();
        let failing = self.0.failing.iter().flat_map(|group| &group.cells);
        failing
            .chain(self.0.cannot_show.keys())
            .map(String::as_str)
            .filter(|cell| !known.contains(cell))
            .collect()
    }
}
