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
    /// Their reference looks like its baseline, so they prove only that dui equals Chrome.
    equality_only: BTreeSet<String>,
    /// Properties without a cell that shows an effect, each with the test that proves it.
    proven_by_test: BTreeMap<String, Proof>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Failing {
    reason: String,
    issue: u32,
    cells: BTreeSet<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Proof {
    file: String,
    test: String,
    limit: Option<String>,
    #[serde(default)]
    not_run_by_ci: bool,
}

pub struct Verdicts(Lists);

/// A verdict other than `supported`: its status, its reason and what a reader needs to know.
pub struct Verdict {
    pub status: &'static str,
    pub reason: &'static str,
    pub detail: String,
}

impl Verdicts {
    pub fn load() -> Result<Self> {
        Ok(Self(serde_json::from_str(include_str!(
            "../picture-check.json"
        ))?))
    }

    /// `None` when dui's picture equals Chrome's and shows the value.
    pub fn of(&self, cell: &Cell) -> Option<Verdict> {
        let failing = self.0.failing.iter().find(|f| f.cells.contains(&cell.id));
        if let Some(Failing { reason, issue, .. }) = failing {
            return Some(Verdict {
                status: "unsupported",
                reason: "picture-check-failed",
                detail: format!("{reason} See #{issue}."),
            });
        }
        self.0.equality_only.contains(&cell.id).then(|| Verdict {
            status: "unverified",
            reason: "equality-only",
            detail: self.without_effect(cell),
        })
    }

    fn without_effect(&self, cell: &Cell) -> String {
        let mut text =
            "Equality only: dui's picture equals Chrome's, but the scene shows no effect \
                        of the value."
                .to_owned();
        let name = cell.id.split('=').next().unwrap_or(&cell.id);
        if let Some(proof) = self.0.proven_by_test.get(name) {
            text += &format!(
                " The test {} in {} proves the effect of the property.",
                proof.test, proof.file
            );
            if let Some(limit) = &proof.limit {
                text += &format!(" {limit}");
            }
            if proof.not_run_by_ci {
                text += " CI does not run this test.";
            }
        }
        text
    }

    /// The names of the lists that `cells` does not have.
    pub fn unknown(&self, cells: &[Cell]) -> Vec<&str> {
        let known: BTreeSet<_> = cells.iter().map(|cell| cell.id.as_str()).collect();
        let failing = self.0.failing.iter().flat_map(|group| &group.cells);
        failing
            .chain(&self.0.equality_only)
            .map(String::as_str)
            .filter(|cell| !known.contains(cell))
            .collect()
    }
}
