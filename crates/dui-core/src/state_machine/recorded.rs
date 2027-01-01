//! Translate checked model observations into the common projection.
//! This layer makes no inference about guards, effects or equivalence.
use super::{Gap, Input, Observation, Replay, Selection, Step};
pub const MAX_PATHS: usize = 64;
pub mod delivery;
mod target;
pub use target::{Access, Omission, OmittedTarget, TargetAccess};
mod trace;
use crate::action_replay::{ActionKind, ActionOutcome, ChoiceState, Stroke};
use std::collections::BTreeMap;
pub use trace::{
    Action, Control, ControlKind, GestureHint, MAX_CONTROLS, MAX_REQUESTS, Observation as Facts,
    Request, RequestOutcome, RequestSource, Trace,
};

pub struct Choice {
    pub action: Action,
    pub blocked: Option<&'static str>,
}

/// Stable order: activate buttons and choices, focus or edit text, then try focus.
/// Repeating an operation is meaningful even when the preceding markup did not change.
pub fn choices(facts: &Facts) -> Vec<Choice> {
    let mut buttons = Vec::new();
    let mut fields = Vec::new();
    let mut focus = Vec::new();
    let mut keys = Vec::new();
    let mut gestures = Vec::new();
    for control in &facts.controls {
        let choice = |kind| {
            let blocked = if control.disabled {
                Some("disabled")
            } else if control
                .access
                .as_ref()
                .is_some_and(|access| access.focus == Access::Invisible)
            {
                Some("invisible")
            } else if kind == ActionKind::Input && control.read_only {
                Some("read-only")
            } else {
                None
            };
            Choice {
                action: Action {
                    kind,
                    option_id: None,
                    stroke: None,
                    gesture: None,
                    target_id: control.target_id.clone(),
                    scoped: control.scoped,
                },
                blocked,
            }
        };
        for hint in &control.gestures {
            let mut next = choice(ActionKind::Gesture);
            next.action.gesture = Some(hint.gesture());
            if next.blocked.is_none() {
                next.blocked = match control.access.as_ref().map(|a| a.pointer) {
                    Some(Access::Eligible) => None,
                    Some(Access::Occluded) => Some("occluded"),
                    Some(Access::Clipped) => Some("clipped"),
                    Some(Access::Outside) => Some("outside"),
                    Some(Access::PointerEvents) => Some("pointer-events"),
                    Some(Access::Disabled) => Some("disabled"),
                    Some(Access::Invisible) => Some("invisible"),
                    Some(Access::Unknown) | None => Some("unknown-geometry"),
                };
            }
            gestures.push(next);
        }
        if control.focused && control.form_member && !control.scoped {
            let mut push = |key: &str, shift: bool| {
                let mut next = choice(ActionKind::Key);
                next.action.stroke = Some(Stroke {
                    key: key.into(),
                    shift,
                    ..Stroke::default()
                });
                keys.push(next);
            };
            push("Tab", false);
            push("Tab", true);
            if matches!(control.kind, ControlKind::Button | ControlKind::Text) {
                push("Enter", false);
            }
            if control.kind == ControlKind::Button
                || matches!(
                    control.selection,
                    Some(ChoiceState::Checkbox { .. } | ChoiceState::Radio { .. })
                )
            {
                push("Space", false);
            }
        }
        match control.kind {
            ControlKind::Region => {}
            ControlKind::Button | ControlKind::Link => {
                buttons.push(choice(ActionKind::Click));
                if !control.focused {
                    focus.push(choice(ActionKind::Focus));
                }
            }
            ControlKind::Choice => {
                match &control.selection {
                    Some(ChoiceState::Checkbox { .. } | ChoiceState::Radio { .. }) => {
                        buttons.push(choice(ActionKind::Click))
                    }
                    Some(ChoiceState::Select {
                        multiple, options, ..
                    }) => {
                        for option in options {
                            let mut next = choice(if *multiple && option.selected {
                                ActionKind::Deselect
                            } else {
                                ActionKind::Select
                            });
                            next.action.option_id = Some(option.target_id.clone());
                            if option.disabled && next.blocked.is_none() {
                                next.blocked = Some("disabled-option");
                            }
                            buttons.push(next);
                        }
                    }
                    None => continue,
                }
                if !control.focused {
                    focus.push(choice(ActionKind::Focus));
                }
            }
            ControlKind::Text => fields.push(choice(if control.focused {
                ActionKind::Input
            } else {
                ActionKind::Focus
            })),
        }
    }
    if let Some(history) = facts.history {
        for (kind, available) in [
            (ActionKind::Back, history.index > 0),
            (
                ActionKind::Forward,
                history.index < history.length.saturating_sub(1),
            ),
        ] {
            if available {
                buttons.push(Choice {
                    action: Action {
                        kind,
                        target_id: "history".into(),
                        scoped: false,
                        stroke: None,
                        gesture: None,
                        option_id: None,
                    },
                    blocked: None,
                });
            }
        }
    }
    buttons.extend(fields);
    buttons.extend(focus);
    buttons.extend(keys);
    buttons.extend(gestures);
    buttons
}

pub(super) fn label(action: &Action) -> String {
    let kind = match action.kind {
        ActionKind::Click => "click",
        ActionKind::Back => return "back".into(),
        ActionKind::Forward => return "forward".into(),
        ActionKind::Focus => "focus",
        ActionKind::Input => "input",
        ActionKind::Gesture => {
            return action
                .gesture
                .as_ref()
                .map(|g| g.describe(&action.target_id))
                .unwrap_or_default();
        }
        ActionKind::Key => {
            return format!(
                "key {} {}",
                action.target_id,
                action.stroke.as_ref().map(Stroke::name).unwrap_or_default()
            );
        }
        ActionKind::Select | ActionKind::Deselect => {
            return format!(
                "{} {} {}",
                if action.kind == ActionKind::Select {
                    "select"
                } else {
                    "deselect"
                },
                action.target_id,
                action.option_id.as_deref().unwrap_or_default()
            );
        }
    };
    format!("{kind} {}", action.target_id)
}

/// These paths describe the native control's own mode. They say nothing
/// about the app's internal hierarchy or independence of two controls.
fn selections(facts: &Facts, origin: &str) -> Vec<Selection> {
    let mut regions = Vec::with_capacity(facts.controls.len() + 1);
    let mut focus = None;
    for (index, control) in facts.controls.iter().enumerate() {
        if control.focused {
            focus = Some(vec![control.target_id.clone()]);
        }
        let kind = match control.kind {
            ControlKind::Button => "button",
            ControlKind::Link => "link",
            ControlKind::Region => "region",
            ControlKind::Text => "text",
            ControlKind::Choice => match &control.selection {
                Some(ChoiceState::Checkbox { .. }) => "checkbox",
                Some(ChoiceState::Radio { .. }) => "radio",
                Some(ChoiceState::Select { multiple: true, .. }) => "multiple",
                Some(ChoiceState::Select {
                    multiple: false, ..
                }) => "select",
                None => continue,
            },
        };
        let mut path = vec![kind.into()];
        if control.disabled {
            path.push("disabled".into());
        } else {
            path.push("enabled".into());
            if control.kind == ControlKind::Text {
                path.push(
                    if control.read_only {
                        "readOnly"
                    } else {
                        "editable"
                    }
                    .into(),
                );
            }
        }
        match &control.selection {
            Some(ChoiceState::Checkbox { checked, .. } | ChoiceState::Radio { checked }) => {
                path.push(if *checked { "checked" } else { "unchecked" }.into());
                if matches!(
                    control.selection,
                    Some(ChoiceState::Checkbox {
                        indeterminate: true,
                        ..
                    })
                ) {
                    path.push("indeterminate".into());
                }
            }
            Some(ChoiceState::Select { options, .. }) => {
                for (n, option) in options.iter().enumerate() {
                    regions.push(Selection {
                        region: format!("option {} {}", control.target_id, option.target_id),
                        active_path: Some(vec![
                            if option.disabled {
                                "disabled"
                            } else {
                                "enabled"
                            }
                            .into(),
                            if option.selected {
                                "selected"
                            } else {
                                "unselected"
                            }
                            .into(),
                        ]),
                        origin: format!("{origin}/controls/{index}/selection/options/{n}"),
                    });
                }
            }
            None => {}
        }
        regions.push(Selection {
            region: format!("control {}", control.target_id),
            active_path: Some(path),
            origin: format!("{origin}/controls/{index}"),
        });
    }
    if let Some(history) = facts.history {
        regions.push(Selection {
            region: "history".into(),
            active_path: Some(vec![
                format!("document {}", history.document),
                format!("entry {}", history.entry),
                format!("index {} of {}", history.index, history.length),
            ]),
            origin: format!("{origin}/history"),
        });
    }
    // The actual focus may be outside the observed set. Do not guess a target.
    regions.push(Selection {
        region: "focus".into(),
        active_path: focus,
        origin: format!("{origin}/controls"),
    });
    regions
}

fn page(revision: &str, facts: &Facts, origin: String) -> Observation {
    let available_actions = choices(facts)
        .into_iter()
        .filter(|choice| choice.blocked.is_none())
        .map(|choice| label(&choice.action))
        .collect();
    Observation {
        revision: revision.to_owned(),
        regions: selections(facts, &origin),
        variables: BTreeMap::new(),
        available_actions,
        origin,
    }
}

fn inputs(facts: &Facts, origin: &str) -> Vec<Input> {
    facts
        .requests
        .iter()
        .enumerate()
        .map(|(position, request)| {
            let ledger = match request.outcome {
                RequestOutcome::Answered => "answered",
                RequestOutcome::Failed => "failed",
                RequestOutcome::Pending => "pending",
            };
            Input {
                sample: format!("{origin}/requests/{position}"),
                origin: request
                    .ledger_index
                    .map_or_else(|| ledger.to_owned(), |i| format!("network/{ledger}/{i}")),
            }
        })
        .collect()
}

/// The common edge references the step. The model retains the typed action,
/// the response details and the observation at each end.
pub fn replay(
    id: String,
    revision: &str,
    environment: &str,
    trace: &Trace,
) -> Result<Replay, &'static str> {
    trace.validate()?;
    let mut observations = BTreeMap::new();
    for (index, facts) in trace.pages.iter().enumerate() {
        let key = format!("pages/{index}");
        observations.insert(key.clone(), page(revision, facts, key));
    }
    let initial = "pages/0".to_owned();
    let mut steps = Vec::with_capacity(trace.steps().len());
    let mut visit = 0;
    for (index, step) in trace.steps().iter().enumerate() {
        let origin = format!("replay/steps/{index}");
        let mut external = Vec::new();
        let outcome = match step.outcome {
            ActionOutcome::Changed if trace.departs_at(index) => Err(Gap::Departed),
            ActionOutcome::Changed | ActionOutcome::Unchanged => {
                visit += 1;
                let key = format!("pages/{visit}");
                external = inputs(&trace.pages[visit], &key);
                Ok(key)
            }
            ActionOutcome::Disabled => Err(Gap::Disabled),
            ActionOutcome::Unvisited => Err(Gap::Unvisited),
            ActionOutcome::Missed => Err(Gap::Failed("missed".into())),
            ActionOutcome::BlockedNavigation => Err(Gap::Failed("blocked-navigation".into())),
            ActionOutcome::DocumentUnavailable => Err(Gap::Failed("document-unavailable".into())),
            ActionOutcome::HistoryUnavailable => Err(Gap::Failed("history-unavailable".into())),
            ActionOutcome::NotFocused => Err(Gap::Failed("notFocused".into())),
            ActionOutcome::Missing => Err(Gap::Failed("missing".into())),
            ActionOutcome::Ambiguous => Err(Gap::Failed("ambiguous".into())),
            ActionOutcome::Unsupported => Err(Gap::Failed("unsupported".into())),
            ActionOutcome::ReadOnly => Err(Gap::Failed("readOnly".into())),
        };
        steps.push(Step {
            action: label(&step.into()),
            inputs: external,
            origin,
            outcome,
            guard: None,
            effects: None,
        });
    }
    Ok(Replay {
        id,
        revision: revision.to_owned(),
        environment: environment.to_owned(),
        observations,
        initial,
        steps,
    })
}

#[cfg(test)]
mod tests;
