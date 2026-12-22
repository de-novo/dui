//! Names one state of a scenario in one language: what the renderer is asked for and how its
//! cells are labelled.

use super::{run_inputs::SlotValues, scenario_queue::Scenario};
use crate::analysis::scenario_case::state_id;
use serde_json::{Value, json};

/// What the renderer and the cell cache are asked for; the same at every width.
pub(super) struct CaptureSubject<'a> {
    pub scenario: &'a str,
    pub row: &'a SlotValues,
    pub locale: Option<&'a str>,
    pub spec: Value,
}

/// How a state is reached in its scenario, before a language is chosen.
#[derive(Clone, Copy)]
pub(super) struct StateRequest<'a> {
    pub row: &'a SlotValues,
    pub checks: &'a Value,
    pub plan_index: usize,
    /// The state opens compiler-found dialogs: the capture reports the open dialog.
    pub opens_overlay: bool,
}

impl<'a> CaptureSubject<'a> {
    pub fn new(scenario: &'a Scenario, state: StateRequest<'a>, locale: Option<&'a str>) -> Self {
        let mut spec = localized(&scenario.spec, locale);
        spec["assertions"] = state.checks.clone();
        if state.opens_overlay {
            spec["forcedOverlay"] = json!(true);
        }
        if state.plan_index != 0
            && let Some(fields) = spec.as_object_mut()
        {
            fields.remove("routeSelector");
        }
        Self {
            scenario: &scenario.name,
            row: state.row,
            locale,
            spec,
        }
    }
}

/// The labels every cell of one state in one language carries.
pub(super) struct CellLabels<'a> {
    scenario: &'a Scenario,
    row: &'a SlotValues,
    locale: Option<&'a str>,
    plan_index: usize,
    state: String,
}

impl<'a> CellLabels<'a> {
    pub fn new(
        scenario: &'a Scenario,
        row: &'a SlotValues,
        plan_index: usize,
        locale: Option<&'a str>,
    ) -> Self {
        Self {
            state: state_id(&scenario.name, &localized(&scenario.spec, locale), row),
            scenario,
            row,
            locale,
            plan_index,
        }
    }

    /// The labels alone, for a cell whose outcome the caller adds.
    pub fn cell(&self, width: u32) -> Value {
        json!({
            "scenario": self.scenario.name,
            "path": self.scenario.spec["path"],
            "width": width,
            "input": self.row,
            "state": self.state,
            "planIndex": self.plan_index,
        })
    }

    pub fn not_rendered(&self, width: u32) -> Value {
        self.without_capture(width, "unverified", "not-rendered")
    }

    pub fn unrenderable(&self, width: u32, reason: &str) -> Value {
        self.without_capture(width, "unrenderable", reason)
    }

    fn without_capture(&self, width: u32, status: &str, reason: &str) -> Value {
        let mut cell = self.cell(width);
        cell["status"] = json!(status);
        cell["reason"] = json!(reason);
        self.add_locale(&mut cell);
        cell
    }

    pub fn add_locale(&self, cell: &mut Value) {
        if let Some(locale) = self.locale {
            cell["locale"] = json!(locale);
        }
    }
}

fn localized(spec: &Value, locale: Option<&str>) -> Value {
    let mut spec = spec.clone();
    if let Some(locale) = locale {
        spec["locale"] = json!(locale);
    }
    spec
}
