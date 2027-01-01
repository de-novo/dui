//! Pure projection of ordered replay facts. No runtime handles.
pub mod recorded;
pub mod source;
pub mod viewer;

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// A selection supplied by the producer. A path runs from parent to child.
/// Multiple regions record simultaneous activity without asserting independence.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Selection {
    pub region: String,
    pub active_path: Option<Vec<String>>,
    pub origin: String,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Observation {
    pub revision: String,
    pub regions: Vec<Selection>,
    pub variables: BTreeMap<String, serde_json::Value>,
    pub available_actions: Vec<String>,
    pub origin: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Input {
    /// Reference to a controlled input, never raw credentials or session data.
    pub sample: String,
    pub origin: String,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Gap {
    Disabled,
    Unvisited,
    /// The step led to a page of another screen, which this replay does not show.
    Departed,
    MissingResponse(String),
    Failed(String),
}

#[derive(Debug, PartialEq, Eq)]
pub struct Step {
    pub action: String,
    pub inputs: Vec<Input>,
    pub origin: String,
    /// The resulting observation key within this replay, or a gap at the current node.
    pub outcome: Result<String, Gap>,
    /// Optional references to separately evidenced rules. None means unknown.
    pub guard: Option<String>,
    pub effects: Option<Vec<String>>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Replay {
    pub id: String,
    pub revision: String,
    pub environment: String,
    pub observations: BTreeMap<String, Observation>,
    pub initial: String,
    pub steps: Vec<Step>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Candidate {
    pub description: String,
    pub origin: String,
}

/// A visit is unique even when the same observation is reused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct ConfigurationId<'a> {
    pub replay: &'a str,
    pub visit: usize,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Configuration<'a> {
    pub environment: &'a str,
    pub observation_id: &'a str,
    pub observation: &'a Observation,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Edge<'a> {
    pub from: ConfigurationId<'a>,
    pub to: ConfigurationId<'a>,
    pub step: &'a Step,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Graph<'a> {
    pub revision: &'a str,
    pub candidates: &'a [Candidate],
    pub configurations: BTreeMap<ConfigurationId<'a>, Configuration<'a>>,
    pub edges: Vec<Edge<'a>>,
    pub gaps: Vec<(ConfigurationId<'a>, &'a Step)>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum ProjectionError<'a> {
    DuplicateReplay(&'a str),
    MixedRevision(&'a str),
    MissingObservation {
        replay: &'a str,
        key: &'a str,
    },
    InvalidSelection {
        replay: &'a str,
        key: &'a str,
        region: &'a str,
    },
}

pub fn project<'a>(
    revision: &'a str,
    candidates: &'a [Candidate],
    replays: &'a [Replay],
) -> Result<Graph<'a>, ProjectionError<'a>> {
    let mut graph = Graph {
        revision,
        candidates,
        configurations: BTreeMap::new(),
        edges: Vec::new(),
        gaps: Vec::new(),
    };
    let mut seen = BTreeSet::new();
    for replay in replays {
        let id = replay.id.as_str();
        if !seen.insert(id) {
            return Err(ProjectionError::DuplicateReplay(id));
        }
        if replay.revision != revision
            || replay.observations.values().any(|o| o.revision != revision)
        {
            return Err(ProjectionError::MixedRevision(id));
        }
        for (key, observation) in &replay.observations {
            let mut regions = BTreeSet::new();
            for selection in &observation.regions {
                let region = selection.region.as_str();
                if region.trim().is_empty()
                    || selection.origin.trim().is_empty()
                    || !regions.insert(region)
                    || selection.active_path.as_ref().is_some_and(|path| {
                        path.is_empty() || path.iter().any(|state| state.trim().is_empty())
                    })
                {
                    return Err(ProjectionError::InvalidSelection {
                        replay: id,
                        key,
                        region,
                    });
                }
            }
        }
        let resolve = |key: &'a str| {
            let observation = replay
                .observations
                .get(key)
                .ok_or(ProjectionError::MissingObservation { replay: id, key })?;
            Ok(Configuration {
                environment: &replay.environment,
                observation_id: key,
                observation,
            })
        };
        let mut from = ConfigurationId {
            replay: id,
            visit: 0,
        };
        graph.configurations.insert(from, resolve(&replay.initial)?);
        for step in &replay.steps {
            let Ok(key) = &step.outcome else {
                graph.gaps.push((from, step));
                continue;
            };
            let to = ConfigurationId {
                replay: id,
                visit: from.visit + 1,
            };
            graph.configurations.insert(to, resolve(key)?);
            graph.edges.push(Edge { from, to, step });
            from = to;
        }
    }
    Ok(graph)
}

#[cfg(test)]
mod tests;
