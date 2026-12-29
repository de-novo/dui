//! The CLI writer and reader use the same projection. A saved list of
//! transitions alone is never sufficient to make a visit selectable.
use super::{
    Address, Branch, Gap, GraphView, INVALID, MAX_PATHS, SampleOrigin, Transition, Unresolved,
    Visit,
};
use crate::state_machine::{
    Candidate, ConfigurationId, Gap as Reason, project,
    recorded::{self, RequestOutcome, Trace},
};
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeMap;

impl From<ConfigurationId<'_>> for Address {
    fn from(id: ConfigurationId<'_>) -> Self {
        Self {
            replay: id.replay.into(),
            visit: id.visit,
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Path {
    id: String,
    verification: String,
    explicit_steps: usize,
    trace: Trace,
}

impl GraphView {
    pub fn project(
        component: &str,
        revision: &str,
        candidates: Vec<Candidate>,
        paths: &[&Trace],
        explicit: usize,
        failed: Vec<Branch>,
        unvisited: Vec<Branch>,
    ) -> Result<Self, &'static str> {
        if paths.is_empty() || paths.len() > MAX_PATHS || component.is_empty() {
            return Err(INVALID);
        }
        let replays = paths
            .iter()
            .enumerate()
            .map(|(index, trace)| {
                if trace.steps().len() < explicit {
                    return Err(INVALID);
                }
                recorded::replay(format!("r{index}"), revision, "environment", trace)
            })
            .collect::<Result<Vec<_>, _>>()?;
        let graph = project(revision, &candidates, &replays).map_err(|_| INVALID)?;
        let traces: BTreeMap<_, _> = replays
            .iter()
            .zip(paths)
            .map(|(r, p)| (r.id.as_str(), *p))
            .collect();
        let mut configurations = Vec::new();
        let mut unresolved = Vec::new();
        for (replay, path) in replays.iter().zip(paths) {
            for (visit, page) in path.pages.iter().enumerate() {
                let key = ConfigurationId {
                    replay: &replay.id,
                    visit,
                };
                let config = graph.configurations.get(&key).ok_or(INVALID)?;
                configurations.push(Visit {
                    id: key.into(),
                    observation: config.observation_id.into(),
                    available_actions: config.observation.available_actions.clone(),
                    regions: config.observation.regions.clone(),
                });
                if page.omitted_controls > 0 {
                    unresolved.push(Unresolved {
                        at: key.into(),
                        reason: "omitted-controls".into(),
                        count: Some(page.omitted_controls),
                        request: None,
                    });
                }
                for (index, request) in page.requests.iter().enumerate() {
                    if request.outcome == RequestOutcome::Pending {
                        unresolved.push(Unresolved {
                            at: key.into(),
                            reason: "pending-response".into(),
                            count: None,
                            request: Some(index),
                        });
                    }
                }
            }
        }
        let mut transitions = Vec::new();
        for edge in &graph.edges {
            let from = graph.configurations[&edge.from].observation;
            let to = graph.configurations[&edge.to].observation;
            let trace = traces[edge.from.replay];
            let before = trace.pages.get(edge.from.visit).ok_or(INVALID)?;
            let after = trace.pages.get(edge.to.visit).ok_or(INVALID)?;
            let (index, step) = trace
                .steps()
                .iter()
                .enumerate()
                .filter(|(index, _)| trace.has_page(*index))
                .nth(edge.from.visit)
                .ok_or(INVALID)?;
            transitions.push(Transition {
                from: edge.from.into(),
                to: edge.to.into(),
                action: edge.step.action.clone(),
                step: edge.step.origin.clone(),
                sample_ref: step.sample_id.clone(),
                sample_origin: step.sample_id.as_ref().map(|_| {
                    if index < explicit {
                        SampleOrigin::Declared
                    } else {
                        SampleOrigin::Generated
                    }
                }),
                inputs: edge.step.inputs.clone(),
                markup_changed: before.markup_sha256 != after.markup_sha256,
                available_actions_changed: from.available_actions != to.available_actions,
                guard: edge.step.guard.clone(),
                effects: edge.step.effects.clone(),
            });
        }
        let mut gaps = Vec::new();
        for (at, step) in &graph.gaps {
            use super::GapKind;
            let (kind, reason) = match &step.outcome {
                Err(Reason::Disabled) => (GapKind::Disabled, "disabled"),
                Err(Reason::Unvisited) => (GapKind::Unvisited, "unvisited"),
                Err(Reason::Departed) => (GapKind::Unvisited, "departure"),
                Err(Reason::MissingResponse(_)) => (GapKind::MissingResponse, "missing-response"),
                Err(Reason::Failed(reason)) => (GapKind::Failed, reason.as_str()),
                Ok(_) => return Err(INVALID),
            };
            gaps.push(Gap {
                kind,
                at: (*at).into(),
                step: step.origin.clone(),
                action: step.action.clone(),
                reason: reason.into(),
            });
        }
        for branch in failed.iter().chain(&unvisited) {
            let path = traces.get(branch.at.replay.as_str()).ok_or(INVALID)?;
            if branch.at.visit != path.pages.len() - 1 || branch.reason.is_empty() {
                return Err(INVALID);
            }
        }
        Ok(Self {
            schema_version: 1,
            component: component.to_owned(),
            revision: revision.to_owned(),
            candidates,
            configurations,
            transitions,
            gaps,
            unresolved,
            failed,
            unvisited,
        })
    }

    pub fn from_graph(graph: &Value) -> Result<Self, &'static str> {
        let raw = graph["replays"]
            .as_array()
            .filter(|r| (1..=MAX_PATHS).contains(&r.len()))
            .ok_or(INVALID)?;
        let view = Self::deserialize(graph).map_err(|_| INVALID)?;
        let paths = Vec::<Path>::deserialize(&graph["replays"]).map_err(|_| INVALID)?;
        let explicit = paths[0].explicit_steps;
        if view.schema_version != 1
            || paths.iter().enumerate().any(|(i, r)| {
                r.id != format!("r{i}")
                    || r.verification != "matched"
                    || r.explicit_steps != explicit
                    || raw[i]["artifactsSha256"]
                        .as_str()
                        .is_none_or(|s| !super::digest(s))
            })
        {
            return Err(INVALID);
        }
        if !super::digest(&view.revision)
            || !graph["sourceModelSha256"]
                .as_str()
                .is_some_and(super::digest)
            || !graph["inputsSha256"].as_str().is_some_and(super::digest)
        {
            return Err(INVALID);
        }
        let traces = paths.iter().map(|p| &p.trace).collect::<Vec<_>>();
        let expected = Self::project(
            &view.component,
            &view.revision,
            view.candidates.clone(),
            &traces,
            explicit,
            view.failed.clone(),
            view.unvisited.clone(),
        )?;
        if expected != view {
            return Err(INVALID);
        }
        Ok(view)
    }
}
