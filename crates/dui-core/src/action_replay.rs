//! Ordered actions supplied with an execution. Values live only in the input.
//! The model records references and the outcomes observed after each action.

mod selection;
pub use selection::{ChoiceChange, ChoiceOption, ChoiceState, MAX_OPTIONS};
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const MAX_STEPS: usize = 16;
const MAX_LABEL: usize = 128;
const MAX_SAMPLE_UNITS: usize = 512;

/// A target is a literal document ID. It is never interpreted as a selector.
pub(crate) fn label(s: &str) -> bool {
    !s.is_empty()
        && s.chars().count() <= MAX_LABEL
        && !s.chars().any(|c| c.is_whitespace() || c.is_control())
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ActionKind {
    Focus,
    Input,
    Click,
    Select,
    Deselect,
}

// An optional key can be omitted. A supplied key must carry its declared
// value, so explicit null never masks an invalid sample or observation.
fn present<'de, T: Deserialize<'de>, D: serde::Deserializer<'de>>(
    input: D,
) -> Result<Option<T>, D::Error> {
    T::deserialize(input).map(Some)
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Action {
    kind: ActionKind,
    target_id: String,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    option_id: Option<String>,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    sample_id: Option<String>,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    value: Option<String>,
}

/// This includes the sample text. Never serialize it into evidence or an error.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ReplayPlan {
    id: String,
    steps: Vec<Action>,
}

impl ReplayPlan {
    pub fn parse(raw: &Value) -> Result<Self, &'static str> {
        check_length(
            raw.get("steps")
                .and_then(Value::as_array)
                .map_or(0, Vec::len),
        )?;
        let plan = Self::deserialize(raw).map_err(|_| "invalid replay plan or action")?;
        if !label(&plan.id) {
            return Err("replay requires a case id");
        }
        for step in &plan.steps {
            if !label(&step.target_id) {
                return Err("replay requires a literal target id");
            }
            if !valid_option(step.kind, step.option_id.as_deref()) {
                return Err("select requires a literal option id and only select accepts one");
            }
            match step.kind {
                ActionKind::Input => {
                    if !step.sample_id.as_deref().is_some_and(label)
                        || !step
                            .value
                            .as_ref()
                            .is_some_and(|s| s.encode_utf16().count() <= MAX_SAMPLE_UNITS)
                    {
                        return Err("input requires a sample id and at most 512 UTF-16 units");
                    }
                }
                ActionKind::Focus
                | ActionKind::Click
                | ActionKind::Select
                | ActionKind::Deselect => {
                    if step.sample_id.is_some() || step.value.is_some() {
                        return Err("only input accepts a sample");
                    }
                }
            }
        }
        Ok(plan)
    }

    /// Join host facts to the original plan by ordinal. A missing observation
    /// is never proof of an unchanged screen. A blocked prefix leaves a tail
    /// of unvisited actions whose order and references are still useful.
    pub fn observe(
        &self,
        initial_state: &str,
        facts: &Value,
    ) -> Result<ReplayEvidence, &'static str> {
        let facts = facts.as_array().ok_or("missing replay observations")?;
        if facts.len() > self.steps.len() {
            return Err("unexpected replay observations");
        }
        let mut steps = Vec::with_capacity(self.steps.len());
        let mut stopped = false;
        for (index, action) in self.steps.iter().enumerate() {
            let (outcome, effects, selection) = match (stopped, facts.get(index)) {
                (true, None) => (ActionOutcome::Unvisited, None, None),
                (true, Some(_)) => return Err("observation after replay stopped"),
                (false, None) => return Err("incomplete replay observations"),
                (false, Some(fact)) => {
                    let fact =
                        HostFact::deserialize(fact).map_err(|_| "invalid replay observation")?;
                    if fact.index != index {
                        return Err("replay order mismatch");
                    }
                    let outcome = match fact.result {
                        HostResult::Dispatched => {
                            if fact.effects.ok_or("missing replay effects")?.changed() {
                                ActionOutcome::Changed
                            } else {
                                ActionOutcome::Unchanged
                            }
                        }
                        HostResult::Disabled => ActionOutcome::Disabled,
                        HostResult::ReadOnly => ActionOutcome::ReadOnly,
                        HostResult::Missing => ActionOutcome::Missing,
                        HostResult::Ambiguous => ActionOutcome::Ambiguous,
                        HostResult::Unsupported => ActionOutcome::Unsupported,
                    };
                    (outcome, fact.effects, fact.selection)
                }
            };
            stopped = outcome.stops();
            steps.push(ReplayStep {
                kind: action.kind,
                target_id: action.target_id.clone(),
                option_id: action.option_id.clone(),
                selection,
                sample_id: action.sample_id.clone(),
                outcome,
                effects,
            });
        }
        let trace = ReplayEvidence {
            id: self.id.clone(),
            initial_state: initial_state.to_owned(),
            steps,
        };
        trace.validate()?;
        Ok(trace)
    }
}

fn valid_option(kind: ActionKind, id: Option<&str>) -> bool {
    match kind {
        ActionKind::Select | ActionKind::Deselect => id.is_some_and(label),
        ActionKind::Input | ActionKind::Focus | ActionKind::Click => id.is_none(),
    }
}

fn check_length(count: usize) -> Result<(), &'static str> {
    if (1..=MAX_STEPS).contains(&count) {
        Ok(())
    } else {
        Err("replay requires 1 to 16 ordered steps")
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
enum HostResult {
    Dispatched,
    Disabled,
    ReadOnly,
    Missing,
    Ambiguous,
    Unsupported,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct HostFact {
    index: usize,
    result: HostResult,
    #[serde(default, deserialize_with = "present")]
    effects: Option<ActionEffects>,
    #[serde(default, deserialize_with = "present")]
    selection: Option<ChoiceChange>,
}

/// The observed differences are scoped to these reads in the live document.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ActionEffects {
    pub markup: bool,
    pub focus: bool,
    pub control: bool,
    pub requests: bool,
}

impl ActionEffects {
    fn changed(self) -> bool {
        self.markup || self.focus || self.control || self.requests
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ActionOutcome {
    Changed,
    Unchanged,
    Disabled,
    ReadOnly,
    Missing,
    Ambiguous,
    Unsupported,
    Unvisited,
}

impl ActionOutcome {
    pub fn stops(self) -> bool {
        matches!(
            self,
            Self::Missing | Self::Ambiguous | Self::Unsupported | Self::Unvisited
        )
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReplayStep {
    pub kind: ActionKind,
    pub target_id: String,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    pub option_id: Option<String>,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    pub selection: Option<ChoiceChange>,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    pub sample_id: Option<String>,
    pub outcome: ActionOutcome,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    pub effects: Option<ActionEffects>,
}

/// The initial state, case ID and ordered prefix identify a result even when
/// the same DOM appears at several steps or in two distinct starting states.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReplayEvidence {
    pub id: String,
    pub initial_state: String,
    pub steps: Vec<ReplayStep>,
}

impl ReplayEvidence {
    pub fn validate(&self) -> Result<(), &'static str> {
        check_length(self.steps.len())?;
        if !label(&self.id) || self.initial_state.trim().is_empty() {
            return Err("missing case or initial state");
        }
        let mut stopped = false;
        for step in &self.steps {
            if !label(&step.target_id)
                || !valid_option(step.kind, step.option_id.as_deref())
                || match step.kind {
                    ActionKind::Input => !step.sample_id.as_deref().is_some_and(label),
                    ActionKind::Focus
                    | ActionKind::Click
                    | ActionKind::Select
                    | ActionKind::Deselect => step.sample_id.is_some(),
                }
            {
                return Err("invalid action or sample reference");
            }
            if stopped != (step.outcome == ActionOutcome::Unvisited) {
                return Err("invalid unvisited action");
            }
            let valid = match step.outcome {
                ActionOutcome::Changed => step.effects.is_some_and(ActionEffects::changed),
                ActionOutcome::Unchanged => step.effects.is_some_and(|e| !e.changed()),
                ActionOutcome::ReadOnly => step.effects.is_none() && step.kind == ActionKind::Input,
                ActionOutcome::Disabled
                | ActionOutcome::Missing
                | ActionOutcome::Ambiguous
                | ActionOutcome::Unsupported
                | ActionOutcome::Unvisited => step.effects.is_none(),
            };
            if step.selection.as_ref().is_some_and(|c| {
                step.effects.is_none() || !c.valid(&step.target_id, step.option_id.as_deref())
            }) || matches!(step.kind, ActionKind::Select | ActionKind::Deselect)
                && step.effects.is_some()
                && step.selection.is_none()
            {
                return Err("inconsistent native choice observation");
            }
            if step.kind == ActionKind::Deselect
                && step.selection.as_ref().is_some_and(|s| {
                    !matches!(s.before, ChoiceState::Select { multiple: true, .. })
                })
            {
                return Err("deselect requires a multiple select");
            }
            if !valid {
                return Err("inconsistent replay outcome");
            }
            stopped = step.outcome.stops();
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
