//! Pure projection of ordered replay facts. No wire format or runtime handles.
use std::collections::{BTreeMap, BTreeSet};

/// A selection supplied by the producer. A path runs from parent to child.
/// Multiple regions record simultaneous activity without asserting independence.
#[derive(Debug, PartialEq, Eq)]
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

#[derive(Debug, PartialEq, Eq)]
pub struct Input {
    /// Reference to a controlled input, never raw credentials or session data.
    pub sample: String,
    pub origin: String,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Gap {
    Disabled,
    Unvisited,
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

#[derive(Debug, PartialEq, Eq)]
pub struct Candidate {
    pub description: String,
    pub origin: String,
}

/// A visit is unique even when the same observation is reused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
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
    MissingObservation { replay: &'a str, key: &'a str },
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
