//! Checked boundaries of one execution. An action that was not dispatched
//! does not produce a visit. Its reason remains in the original replay.
use super::{OmittedTarget, TargetAccess};
use crate::action_replay::{
    ActionKind, ChoiceState, Gesture, HistoryPosition, MAX_OPTIONS, ReplayEvidence, ReplayStep,
    Stroke, valid_target,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

pub const MAX_CONTROLS: usize = 128;
pub const MAX_REQUESTS: usize = 1024;

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Action {
    pub kind: ActionKind,
    pub target_id: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub scoped: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub option_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stroke: Option<Stroke>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gesture: Option<Gesture>,
}

impl From<&ReplayStep> for Action {
    fn from(step: &ReplayStep) -> Self {
        Self {
            kind: step.kind,
            scoped: step.scoped,
            target_id: step.target_id.clone(),
            option_id: step.option_id.clone(),
            stroke: step.stroke.clone(),
            gesture: step.gesture.clone(),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ControlKind {
    Button,
    Link,
    Text,
    Choice,
    Region,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum GestureHint {
    Hover,
    Leave,
    Press,
    Release,
    Cancel,
    Touch,
}

impl GestureHint {
    pub(super) fn gesture(self) -> Gesture {
        match self {
            Self::Hover => Gesture::Hover {},
            Self::Leave => Gesture::Leave {},
            Self::Press => Gesture::Press {},
            Self::Release => Gesture::Release {},
            Self::Cancel => Gesture::Cancel {},
            Self::Touch => Gesture::Touch {},
        }
    }
}

/// Exact document IDs or scoped live instances. Hit testing is an independent observation.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Control {
    pub target_id: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub scoped: bool,
    pub kind: ControlKind,
    pub focused: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub access: Option<TargetAccess>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub gestures: BTreeSet<GestureHint>,
    pub disabled: bool,
    pub read_only: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub form_member: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub selection: Option<ChoiceState>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RequestOutcome {
    Answered,
    Failed,
    Pending,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RequestSource {
    Declared,
    State,
    LocalFile,
    Other,
}

/// One request observed since the preceding boundary. No URL, headers or body.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Request {
    pub outcome: RequestOutcome,
    pub source: RequestSource,
    /// Zero-based index in the worker report’s answered or failed ledger. Pending entries may be withdrawn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ledger_index: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub http_status: Option<u16>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Observation {
    /// Change evidence only. Equal markup does not establish state equivalence.
    pub markup_sha256: String,
    pub time_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub history: Option<HistoryPosition>,
    pub controls: Vec<Control>,
    pub omitted_controls: usize,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub omissions: Vec<OmittedTarget>,
    pub requests: Vec<Request>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deliveries: Option<super::delivery::Batch>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Trace {
    /// No fabricated action is needed to inspect the starting page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replay: Option<ReplayEvidence>,
    /// The initial page, then one per dispatched action, in order.
    pub pages: Vec<Observation>,
}

impl Observation {
    fn validate(&self) -> Result<(), &'static str> {
        if self.history.is_some_and(|entry| !entry.valid()) {
            return Err("invalid history position");
        }
        if self.markup_sha256.len() != 64
            || !self
                .markup_sha256
                .bytes()
                .all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f'))
        {
            return Err("expected a lowercase markup digest");
        }
        let mut reasons = BTreeSet::new();
        if !self.omissions.is_empty()
            && self.omissions.iter().try_fold(0usize, |n, item| {
                if item.count == 0 || !reasons.insert(item.reason) {
                    return None;
                }
                n.checked_add(item.count)
            }) != Some(self.omitted_controls)
        {
            return Err("inconsistent target omissions");
        }
        let mut ids = BTreeSet::new();
        let mut scoped_options = BTreeSet::new();
        let mut remaining = MAX_OPTIONS;
        if self.controls.len() > MAX_CONTROLS
            || self.controls.iter().any(|c| {
                !valid_target(&c.target_id, c.scoped)
                    || c.access
                        .as_ref()
                        .is_some_and(|access| !access.valid(c.disabled))
                    || !ids.insert(&c.target_id)
                    || (c.read_only && c.kind != ControlKind::Text)
                    || c.selection.is_some() != (c.kind == ControlKind::Choice)
                    || c.selection.as_ref().is_some_and(|state| {
                        if !state.valid(&c.target_id) {
                            return true;
                        }
                        if let ChoiceState::Select { options, .. } = state {
                            let Some(left) = remaining.checked_sub(options.len()) else {
                                return true;
                            };
                            remaining = left;
                            // Option IDs share a namespace only within a tree.
                            // A scoped select can also be in the light document.
                            let boundary = c
                                .scoped
                                .then(|| {
                                    [".s.", ".f."]
                                        .into_iter()
                                        .filter_map(|marker| c.target_id.rfind(marker))
                                        .max()
                                })
                                .flatten();
                            if options.iter().any(|o| match boundary {
                                Some(at) => {
                                    !scoped_options.insert((&c.target_id[..at + 2], &o.target_id))
                                }
                                None => !ids.insert(&o.target_id),
                            }) {
                                return true;
                            }
                        }
                        false
                    })
            })
            || self.controls.iter().filter(|c| c.focused).count() > 1
        {
            return Err("invalid control list");
        }
        if self.requests.len() > MAX_REQUESTS
            || self.requests.iter().any(|r| {
                r.ledger_index.is_none() != (r.outcome == RequestOutcome::Pending)
                    || r.http_status.is_some_and(|s| {
                        r.outcome != RequestOutcome::Answered || !(100..=599).contains(&s)
                    })
            })
        {
            return Err("inconsistent request ledger reference");
        }
        Ok(())
    }
}

impl Trace {
    /// Only dispatched actions produce visits. A trailing blocked command
    /// belongs to the report, never to a screen reached by the previous step.
    pub fn through_visit(&self, visit: usize) -> Result<Self, &'static str> {
        let count = if visit == 0 {
            0
        } else {
            self.steps()
                .iter()
                .enumerate()
                .filter(|(index, _)| self.has_page(*index))
                .nth(visit - 1)
                .map(|(index, _)| index + 1)
                .ok_or("no recorded visit")?
        };
        let mut part = self.clone();
        part.pages.truncate(visit + 1);
        if count == 0 {
            part.replay = None;
        } else if let Some(replay) = &mut part.replay {
            replay.steps.truncate(count);
            replay.departure = replay.departure.take().filter(|one| one.step < count);
        }
        part.validate()?;
        Ok(part)
    }

    pub fn steps(&self) -> &[ReplayStep] {
        self.replay.as_ref().map_or(&[], |r| r.steps.as_slice())
    }

    /// Whether the step at `index` led to a page of this trace. A dispatched one did, unless it
    /// left the screen: what it led to is a page of another one.
    pub(in crate::state_machine) fn has_page(&self, index: usize) -> bool {
        self.steps()
            .get(index)
            .is_some_and(|step| step.effects.is_some())
            && !self.departs_at(index)
    }

    pub(super) fn departs_at(&self, index: usize) -> bool {
        self.replay.as_ref().is_some_and(|r| r.departs_at(index))
    }

    pub fn validate(&self) -> Result<(), &'static str> {
        if let Some(replay) = &self.replay {
            replay.validate()?;
        }
        let steps = self.steps().iter().enumerate();
        let shown = || steps.clone().filter(|(index, _)| self.has_page(*index));
        if self.pages.len() != shown().count() + 1 {
            return Err("expected one initial page and one page per dispatched action");
        }
        for (pair, (_, step)) in self.pages.windows(2).zip(shown()) {
            let mut position = pair[0].history;
            for event in &step.navigation {
                if position.is_some_and(|prior| prior != event.from)
                    || (position.is_none() && event.from != HistoryPosition::initial())
                {
                    return Err("history disagrees with replay start");
                }
                position = Some(event.to);
            }
            if position != pair[1].history
                && !(position.is_none() && pair[1].history == Some(HistoryPosition::initial()))
            {
                return Err("history disagrees with replay destination");
            }
            if step.scoped
                && !pair[0]
                    .controls
                    .iter()
                    .any(|c| c.scoped && c.target_id == step.target_id)
            {
                return Err("scoped target was not observed on this visit");
            }
            if let Some(motion) = &step.motion {
                let check_point = |id: &str, point: Option<[i32; 2]>| {
                    pair[0]
                        .controls
                        .iter()
                        .find(|c| c.target_id == id)
                        .is_none_or(|c| {
                            c.access.as_ref().is_some_and(|a| {
                                a.pointer == super::Access::Eligible && a.point == point
                            })
                        })
                };
                if !matches!(step.gesture, Some(Gesture::Resize { .. }))
                    && !check_point(&step.target_id, motion.events[0].point)
                {
                    return Err("gesture did not hit the observed target");
                }
                if let Some(Gesture::Drag { to, .. }) = &step.gesture
                    && motion
                        .events
                        .iter()
                        .any(|e| e.target_id == *to && !check_point(to, e.point))
                {
                    return Err("drop misses the observed destination");
                }
            }
            let Some(change) = &step.selection else {
                continue;
            };
            for (page, state) in [
                (&pair[0], Some(&change.before)),
                (&pair[1], change.after.as_ref()),
            ] {
                if let Some(observed) = page.controls.iter().find(|c| c.target_id == step.target_id)
                    && match (&observed.selection, state) {
                        (Some(known), Some(value)) => !value.agrees_with(known),
                        (None, None) => false,
                        (None, Some(_)) | (Some(_), None) => true,
                    }
                {
                    return Err("choice state disagrees with its replay page");
                }
            }
        }
        super::delivery::validate(&self.pages)?;
        let mut last = 0;
        let (mut answered, mut failed) = (None, None);
        for page in &self.pages {
            page.validate()?;
            if page.time_ms < last {
                return Err("replay time moved backwards");
            }
            last = page.time_ms;
            for request in &page.requests {
                let prior = match request.outcome {
                    RequestOutcome::Answered => &mut answered,
                    RequestOutcome::Failed => &mut failed,
                    RequestOutcome::Pending => continue,
                };
                let i = request.ledger_index.ok_or("missing ledger index")?;
                if prior.replace(i).is_some_and(|p| p >= i) {
                    return Err("replay ledger out of order");
                }
            }
        }
        Ok(())
    }

    pub fn can_continue(&self) -> bool {
        self.replay.as_ref().is_none_or(|r| r.departure.is_none())
            && self.steps().last().is_none_or(|s| !s.outcome.stops())
    }

    /// A fresh sibling run must reproduce the complete prefix, even when
    /// repeated commands visit pages with identical markup.
    pub fn extends(&self, parent: &Self, action: &Action) -> bool {
        if let Some(previous) = &parent.replay
            && !self
                .replay
                .as_ref()
                .is_some_and(|r| r.id == previous.id && r.initial_state == previous.initial_state)
        {
            return false;
        }
        self.pages.starts_with(&parent.pages)
            && self.steps().len() == parent.steps().len() + 1
            && self.steps().starts_with(parent.steps())
            && self.steps().last().is_some_and(|step| {
                step.kind == action.kind
                    && step.target_id == action.target_id
                    && step.option_id == action.option_id
                    && step.stroke == action.stroke
            })
    }
}
