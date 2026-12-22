//! Owns which scenarios a run still has to capture: configured cases, query variants, rechecks
//! and routes found by following links.

use super::run_inputs::RunInputs;
use crate::{
    analysis::scenario_case::{
        case_defaults, has_authentication_material, linked_spec, merge_scenario_case,
    },
    recheck::Target,
};
use dui_core::discovery::{query_candidates, route_pattern, with_query};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// One screen with its settings; `target` narrows a recheck to a single cell.
pub(super) struct Scenario {
    pub name: String,
    pub spec: Value,
    pub target: Option<Target>,
}

impl Scenario {
    pub fn path(&self) -> &str {
        self.spec["path"].as_str().unwrap_or_default()
    }

    /// The screen needs a login and the manifest supplies none.
    pub fn lacks_authentication(&self) -> bool {
        self.spec["requiresAuthentication"] == true && !has_authentication_material(&self.spec)
    }
}

pub(super) struct ScenarioQueue {
    rechecks: Option<std::vec::IntoIter<Scenario>>,
    waiting: VecDeque<(String, Value)>,
    known_paths: BTreeSet<String>,
    visited_patterns: BTreeSet<String>,
    /// Where `/` redirects to, once every baseline of the entry agreed on it.
    entry_destination: Option<String>,
    links: LinkedRoutes,
}

/// Routes found on captured screens, in the order they were found, and the screen each came from.
#[derive(Default)]
pub(super) struct LinkedRoutes {
    pub paths: Vec<String>,
    pub origins: BTreeMap<String, String>,
}

impl ScenarioQueue {
    pub fn new(inputs: &RunInputs<'_>) -> Result<Self, (u8, Value)> {
        let spec = inputs.spec;
        let defaults = case_defaults(spec);
        let mut waiting = VecDeque::from([("default".to_owned(), defaults.clone())]);
        for (i, overrides) in spec["scenarios"]
            .as_array()
            .into_iter()
            .flatten()
            .enumerate()
        {
            let case = merge_scenario_case(&defaults, overrides)?;
            waiting.push_back((format!("case-{}", i + 1), case));
        }
        let known_paths: BTreeSet<String> = waiting
            .iter()
            .filter_map(|(_, s)| s["path"].as_str().map(str::to_owned))
            .collect();
        let mut queue = Self {
            rechecks: None,
            waiting,
            visited_patterns: known_paths.iter().map(|p| route_pattern(p)).collect(),
            known_paths,
            entry_destination: None,
            links: LinkedRoutes::default(),
        };
        queue.push_query_cases(inputs, &defaults);
        if let Some(targets) = crate::recheck::targets(inputs.out)? {
            let planned = std::mem::take(&mut queue.waiting);
            let rechecks: Vec<Scenario> = targets
                .into_iter()
                .filter_map(|target| {
                    Some(Scenario {
                        name: target.scenario.clone(),
                        spec: crate::recheck::current_spec(spec, &planned, &target)?,
                        target: Some(target),
                    })
                })
                .collect();
            queue.rechecks = Some(rechecks.into_iter());
        }
        Ok(queue)
    }

    fn push_query_cases(&mut self, inputs: &RunInputs<'_>, defaults: &Value) {
        if inputs.spec.get("screenDiscovery").is_some() {
            return;
        }
        let Some(base_path) = inputs.spec["path"].as_str().filter(|p| !p.is_empty()) else {
            return;
        };
        for (i, query) in query_candidates(inputs.facts).into_iter().enumerate() {
            let path = with_query(base_path, &query);
            if self.known_paths.insert(path.clone()) {
                let mut case = defaults.clone();
                case["path"] = json!(path);
                case["queryParams"] = json!(query);
                self.waiting.push_back((format!("query-{}", i + 1), case));
            }
        }
    }

    pub fn is_recheck(&self) -> bool {
        self.rechecks.is_some()
    }

    /// The scenarios after the current one, by name, before they are prepared.
    pub fn waiting(&self) -> &VecDeque<(String, Value)> {
        &self.waiting
    }

    pub fn next(&mut self, inputs: &RunInputs<'_>) -> Option<Scenario> {
        let recheck = self.rechecks.as_mut().and_then(Iterator::next);
        let mut scenario = recheck.or_else(|| {
            let (name, spec) = self.waiting.pop_front()?;
            Some(Scenario {
                name,
                spec,
                target: None,
            })
        })?;
        inputs.prepare_case(&mut scenario.spec);
        Some(scenario)
    }

    /// Queues the routes that the scenario's captured baselines link to.
    pub fn follow_links(&mut self, scenario: &Scenario, cells: &[Value]) {
        let spec = &scenario.spec;
        if !spec["routeSelector"].is_string() {
            return;
        }
        let from_path = spec["path"].as_str().unwrap_or("/");
        let baselines: Vec<&Value> = cells
            .iter()
            .filter(|cell| cell["scenario"] == scenario.name && cell["planIndex"] == 0)
            .collect();
        // A direct destination remains independently capturable when a manifest requests it.
        // For link discovery, the entry already covers it if every baseline agrees.
        if scenario.name == "default"
            && from_path == "/"
            && let Some(destination) = agreed_destination(&baselines)
        {
            self.entry_destination = Some(destination.to_owned());
        }
        let paths: BTreeSet<&str> = baselines
            .iter()
            .filter(|cell| cell["observation"]["ready"] == true)
            .flat_map(|cell| {
                cell["observation"]["links"]
                    .as_array()
                    .into_iter()
                    .flatten()
            })
            .filter_map(Value::as_str)
            .collect();
        let max_routes = spec["maxRoutes"].as_u64().map(|n| n as usize);
        for path in paths {
            if self.entry_destination.as_deref() == Some(path) {
                continue;
            }
            if max_routes.is_some_and(|limit| self.known_paths.len() >= limit) {
                break;
            }
            if self.known_paths.insert(path.to_owned())
                && self.visited_patterns.insert(route_pattern(path))
            {
                self.links
                    .origins
                    .insert(path.to_owned(), from_path.to_owned());
                let name = format!("link-{}", self.links.paths.len());
                self.links.paths.push(path.to_owned());
                self.waiting.push_back((name, linked_spec(spec, path)));
            }
        }
    }

    pub fn into_links(self) -> LinkedRoutes {
        self.links
    }
}

/// The path every verified baseline was redirected to.
fn agreed_destination<'c>(baselines: &[&'c Value]) -> Option<&'c str> {
    let destination = baselines.first()?["observation"]["redirectedTo"].as_str()?;
    baselines
        .iter()
        .all(|cell| {
            cell["status"] == "verified" && cell["observation"]["redirectedTo"] == destination
        })
        .then_some(destination)
}
