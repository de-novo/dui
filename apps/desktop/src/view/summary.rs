//! The counts `--snapshot-out` reports about the saved runs and the cards of a frame.
use super::DuiDesktopView;
use crate::model_card::CardModel;
use serde_json::{Value, json};
use std::collections::BTreeMap;

impl DuiDesktopView {
    pub fn summary(&self) -> Value {
        let runs = &self.workspace.runs;
        let screens = || runs.iter().flat_map(|run| &run.screens);
        json!({
            "runs": runs.len(),
            "screens": screens().count(),
            "cells": screens().map(|screen| screen.cells.len()).sum::<usize>(),
            "comments": self.workspace.comments.len(),
            "modelCards": self.card_summary(),
        })
    }

    /// The cards laid out so far, by the archived model that painted them.
    fn card_summary(&self) -> Value {
        let mut painted_from: BTreeMap<&'static str, usize> = BTreeMap::new();
        let mut unrenderable = Vec::new();
        let mut unverified = 0usize;
        let mut report_issues = 0usize;
        let mut cards = Vec::new();
        for ((_, screen_id, width, height), card) in &self.model_cards {
            match card {
                CardModel::Painted(painted) => {
                    // The card made it when it was laid out.
                    let report = painted.card.known_report().unwrap_or_default();
                    *painted_from.entry(painted.origin.label()).or_insert(0) += 1;
                    report_issues += report.unresolved.len() + report.unrenderable.len();
                    unverified += usize::from(!painted.unverified.is_empty());
                    cards.push(json!({
                        "screen": screen_id,
                        "viewport": [width, height],
                        "model": painted.origin.label(),
                        "report": *report,
                        "unverified": painted.unverified,
                    }));
                }
                CardModel::Unrenderable(reason) => {
                    unrenderable.push(json!({"screen": screen_id, "reason": reason.to_string()}));
                }
            }
        }
        json!({
            "paintedFrom": painted_from,
            "unverified": unverified,
            "unrenderable": unrenderable,
            "reportIssues": report_issues,
            "cards": cards,
        })
    }
}
