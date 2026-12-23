//! Plans, captures and judges every state of a run and writes its report.
//!
//! `scenario_queue` says which screen comes next and `state_fill` which of its states. `capturer`
//! asks the cache or the renderer for a `planned_state`, and `evidence` judges the answer, with
//! `visual_witness` for changes only the image shows. `rounds`, `screen_discovery` and `report`
//! write down what the run did. Everything reads `run_inputs`, which does not change.

mod capturer;
mod evidence;
mod planned_state;
mod report;
mod rounds;
mod run_inputs;
mod scenario_queue;
mod screen_discovery;
mod state_fill;
mod visual_witness;

pub(super) use run_inputs::CaptureRequest;

use super::overlays::{clicked_overlay_cells, present_fact_overlay};
use crate::{Reply, cache::CellCache, ports::Renderer};
use capturer::Capturer;
use dui_core::discovery::{FillTermination, assertions};
use evidence::{EvidenceCollector, RunEvidence, ScenarioEvidence, StateCapture};
use planned_state::{CaptureSubject, CellLabels, StateRequest};
use report::FinishedRun;
use rounds::Rounds;
use run_inputs::RunInputs;
use scenario_queue::{Scenario, ScenarioQueue};
use serde_json::Value;
use state_fill::StateFill;
use std::{
    collections::{BTreeMap, BTreeSet},
    time::Instant,
};

/// Captures every scenario of the request, following links as they appear, and writes the run.
pub(super) fn execute(
    renderer: Option<&mut dyn Renderer>,
    request: &CaptureRequest<'_>,
    browser_version: Option<Value>,
    cache: Option<&mut CellCache>,
) -> Reply {
    let started = Instant::now();
    let inputs = RunInputs::new(request)?;
    let mut queue = ScenarioQueue::new(&inputs)?;
    let cache = cache.filter(|_| !queue.is_recheck());
    // The run borrows the renderer for less time than the caller does.
    let renderer = renderer.map(|renderer| renderer as &mut dyn Renderer);
    let mut run = CaptureRun {
        capturer: Capturer::new(renderer, cache, inputs.out),
        inputs,
        evidence: RunEvidence::default(),
        cells: Vec::new(),
        rounds: Rounds::default(),
        seen_slots: BTreeSet::new(),
        rendered_overlays: BTreeSet::new(),
        opened_overlays: BTreeMap::new(),
    };
    while let Some(scenario) = queue.next(&run.inputs) {
        run.capture_scenario(&scenario, &mut queue)?;
    }
    let promoted = clicked_overlay_cells(&run.cells, &run.inputs.languages);
    run.evidence.verified += promoted.len();
    run.cells.extend(promoted);
    FinishedRun {
        inputs: run.inputs,
        evidence: run.evidence,
        cells: run.cells,
        rounds: run.rounds,
        links: queue.into_links(),
        seen_slots: run.seen_slots,
        rendered_overlays: run.rendered_overlays.len(),
        browser_version,
        started,
    }
    .write(&mut run.capturer)
}

struct CaptureRun<'a, 'r> {
    inputs: RunInputs<'a>,
    capturer: Capturer<'r>,
    evidence: RunEvidence,
    cells: Vec<Value>,
    rounds: Rounds,
    seen_slots: BTreeSet<String>,
    rendered_overlays: BTreeSet<String>,
    /// Compiler-found dialogs that were opened, by the language the route is bound to: a dialog
    /// captured on a bound route cannot stand in for another language.
    opened_overlays: BTreeMap<Option<&'a str>, BTreeSet<String>>,
}

impl CaptureRun<'_, '_> {
    fn capture_scenario(
        &mut self,
        scenario: &Scenario,
        queue: &mut ScenarioQueue,
    ) -> Result<(), (u8, Value)> {
        if scenario.target.is_none() {
            self.capturer
                .prefetch(&self.inputs, scenario, queue.waiting())?;
        }
        self.evidence.visual.enter_scenario(&scenario.name);
        let mut seen = ScenarioEvidence::default();
        let mut fill = StateFill::new(scenario, self.inputs.facts)?;
        let termination = self.capture_states(scenario, &mut fill, &mut seen)?;
        queue.follow_links(scenario, &self.cells);
        self.plan_unattempted(scenario, &fill);
        self.rounds.record(scenario, &fill, termination);
        self.seen_slots.extend(seen.active_slots);
        Ok(())
    }

    fn capture_states(
        &mut self,
        scenario: &Scenario,
        fill: &mut StateFill<'_>,
        seen: &mut ScenarioEvidence,
    ) -> Result<FillTermination, (u8, Value)> {
        let mut scenario_overlays = BTreeSet::new();
        while let Some(row) = fill.next() {
            let plan_index = scenario
                .target
                .as_ref()
                .map_or(fill.done(), |target| target.plan_index);
            let known = (self.evidence.hits.len(), seen.active_slots.len());
            fill.begin(&row)?;
            let checks = assertions(self.inputs.facts, &row, &scenario.spec);
            let state = StateRequest {
                row: &row,
                checks: &checks,
                plan_index,
                opens_overlay: !row.is_empty()
                    && row
                        .keys()
                        .all(|slot| self.inputs.overlay_facts.contains_key(slot)),
            };
            for locale in self.locales(scenario) {
                self.capture_state(scenario, state, locale, seen)?;
            }
            if scenario.target.is_some() {
                fill.finish();
                break;
            }
            self.note_overlays(scenario, state, &mut scenario_overlays);
            let opened = self
                .opened_overlays
                .entry(self.inputs.languages.bound(scenario.path()))
                .or_default();
            fill.plan(
                seen,
                scenario_overlays.difference(opened),
                &self.evidence.hits,
            );
            let improved = self.evidence.hits.len() > known.0 || seen.active_slots.len() > known.1;
            if plan_index > 0
                && let Some(termination) = fill.stop_after(improved)
            {
                return Ok(termination);
            }
        }
        Ok(FillTermination::Exhausted)
    }

    fn locales<'s>(&self, scenario: &'s Scenario) -> Vec<Option<&'s str>>
    where
        Self: 's,
    {
        match &scenario.target {
            Some(target) => vec![target.locale.as_deref()],
            None => self.inputs.languages.of(scenario.path()),
        }
    }

    /// Captures one state in one language at every width.
    fn capture_state(
        &mut self,
        scenario: &Scenario,
        state: StateRequest<'_>,
        locale: Option<&str>,
        seen: &mut ScenarioEvidence,
    ) -> Result<(), (u8, Value)> {
        let target_width = scenario
            .target
            .as_ref()
            .map(|target| BTreeSet::from([target.width]));
        let widths = target_width.as_ref().unwrap_or(self.inputs.widths);
        let capture = StateCapture {
            scenario,
            state,
            locale,
            subject: CaptureSubject::new(scenario, state, locale),
            labels: CellLabels::new(scenario, state.row, state.plan_index, locale),
        };
        let mut ready = BTreeMap::new();
        if state.plan_index == 0 && scenario.target.is_none() {
            ready = self.capturer.take_prefetched(scenario, locale, widths);
        }
        if !self.inputs.plan_only {
            self.capturer
                .capture_widths(&capture.subject, widths, &mut ready)?;
        }
        let mut collector = EvidenceCollector {
            inputs: &self.inputs,
            capturer: &mut self.capturer,
            run: &mut self.evidence,
            scenario: seen,
        };
        for &width in widths {
            self.cells
                .push(collector.cell(&capture, width, &mut ready)?);
        }
        Ok(())
    }

    /// Notes which compiler-found dialogs the baseline rendered, and presents the ones this state
    /// opened as screens of their own.
    fn note_overlays(
        &mut self,
        scenario: &Scenario,
        state: StateRequest<'_>,
        scenario_overlays: &mut BTreeSet<String>,
    ) {
        // This state's cells are the most recent ones.
        let of_this_state =
            |c: &&mut Value| c["scenario"] == scenario.name && c["planIndex"] == state.plan_index;
        let facts = &self.inputs.overlay_facts;
        if state.opens_overlay {
            self.opened_overlays
                .entry(self.inputs.languages.bound(scenario.path()))
                .or_default()
                .extend(state.row.keys().cloned());
        }
        for cell in self.cells.iter_mut().rev().take_while(of_this_state) {
            if state.plan_index == 0 {
                scenario_overlays.extend(
                    cell["observation"]["overlaySlots"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(Value::as_str)
                        .filter(|id| facts.contains_key(*id))
                        .map(str::to_owned),
                );
            }
            if state.opens_overlay {
                present_fact_overlay(cell, state.row, facts);
            }
        }
        if state.plan_index == 0 {
            self.rendered_overlays
                .extend(scenario_overlays.iter().cloned());
        }
    }

    /// Keeps every planned state that was not attempted in the report.
    fn plan_unattempted(&mut self, scenario: &Scenario, fill: &StateFill<'_>) {
        for (offset, row) in fill.pending().iter().enumerate() {
            for locale in self.locales(scenario) {
                let labels = CellLabels::new(scenario, row, fill.done() + offset, locale);
                let cells = self
                    .inputs
                    .widths
                    .iter()
                    .map(|&width| labels.not_rendered(width));
                self.cells.extend(cells);
            }
        }
    }
}

/// Runs without languages or a cache, for tests of the planner.
#[cfg(test)]
pub(crate) fn execute_with(
    renderer: Option<&mut dyn Renderer>,
    analysis: &Value,
    spec: &Value,
    out: &std::path::Path,
    widths: &BTreeSet<u32>,
    browser_version: Option<Value>,
) -> Reply {
    let request = CaptureRequest {
        analysis,
        spec,
        out,
        widths,
        locales: &Default::default(),
    };
    execute(renderer, &request, browser_version, None)
}

#[cfg(test)]
mod tests {
    use super::{CaptureRequest, execute, execute_with};
    use crate::{analysis::json_store::store, ports::Renderer};
    use dui_core::{discovery::key, model::RunAggregate, storage::RunRepository};
    use serde_json::{Value, json};
    use std::{
        collections::{BTreeMap, BTreeSet},
        fs,
        path::Path,
    };

    struct StaticPage;
    impl Renderer for StaticPage {
        fn capture(
            &mut self,
            _: &Value,
            _: &Value,
            width: u32,
            image: &Path,
        ) -> Result<Value, Box<dyn std::error::Error>> {
            fs::write(image, b"test renderer artifact")?;
            Ok(
                json!({"ready":true,"path":"/","width":width,"assertions":[],"responseChecks":{},"slots":{"file#1:2:slot":false},"hits":[]}),
            )
        }
    }

    #[test]
    fn route_locales_bind_query_candidates_even_without_global_locales() {
        let dir = tempfile::tempdir().expect("locale fixture");
        let facts = json!({
            "facts": [{"kind":"searchParam","label":"compact","presence":true}],
            "diagnostics": []
        });
        let spec = json!({
            "path":"/products","scenarios":[{"path":"/other"}],
            "capture":false,"routeLocales":{"/products":"fr-CA"}
        });
        let report = execute_with(
            None,
            &facts,
            &spec,
            dir.path(),
            &BTreeSet::from([390]),
            None,
        )
        .expect("locale fixture");
        let cells = report["cells"].as_array().expect("locale fixture");
        assert_eq!(cells.len(), 3);
        assert_eq!(report["locales"]["fr-CA"]["cells"], 2);
        assert_eq!(cells[0]["locale"], "fr-CA");
        assert!(cells[1].get("locale").is_none());
        assert_eq!(cells[2]["path"], "/products?compact=1");
        assert_eq!(cells[2]["locale"], "fr-CA");
    }

    #[test]
    fn route_locales_follow_prefetched_cases_discovered_links_and_header_overlays() {
        struct Page(Vec<(String, String)>);
        impl Renderer for Page {
            fn capture(
                &mut self,
                spec: &Value,
                _: &Value,
                width: u32,
                image: &Path,
            ) -> Result<Value, Box<dyn std::error::Error>> {
                fs::write(image, b"test")?;
                let path = spec["path"].as_str().expect("locale fixture");
                let locale = spec["locale"].as_str().expect("locale fixture");
                self.0.push((path.to_owned(), locale.to_owned()));
                Ok(json!({
                    "ready":true,"settled":true,"width":width,"path":path,
                    "hits":[],"assertions":[],"slots":{},"links":["/other"],"responseChecks":{},
                    "overlays":[{"slug":"help","scope":"header","image":"help.png"}]
                }))
            }
        }
        let dir = tempfile::tempdir().expect("locale fixture");
        let mut page = Page(Vec::new());
        let spec = json!({
            "path":"/one","scenarios":[{"path":"/two"}],"concurrency":2,
            "routeSelector":"a[href]","hasScreenAssertion":true,
            "routeLocales":{"/one":"ko","/two":"en","/other":"ko"}
        });
        let report = execute(
            Some(&mut page),
            &CaptureRequest {
                analysis: &json!({"facts":[],"diagnostics":[]}),
                spec: &spec,
                out: dir.path(),
                widths: &BTreeSet::from([390]),
                locales: &(vec!["en".into(), "ko".into()], BTreeMap::new()),
            },
            None,
            None,
        )
        .expect("locale fixture");
        assert_eq!(
            page.0,
            [("/one", "ko"), ("/two", "en"), ("/other", "ko")]
                .map(|(path, tag)| (path.to_owned(), tag.to_owned()))
        );
        let cells = report["cells"].as_array().expect("locale fixture");
        assert_eq!(cells.len(), 5);
        let overlays: Vec<_> = cells
            .iter()
            .filter(|cell| cell["overlay"].is_object())
            .map(|cell| (&cell["overlay"]["parentPath"], &cell["locale"]))
            .collect();
        assert_eq!(json!(overlays), json!([["/one", "ko"], ["/two", "en"]]));
        assert_eq!(report["locales"]["ko"]["cells"], 3);
        assert_eq!(report["locales"]["en"]["cells"], 2);
    }

    #[test]
    fn route_locales_keep_an_explicit_recheck_target() {
        let dir = tempfile::tempdir().expect("locale fixture");
        let selected = json!([{
            "scenario":"default", "path":"/one", "width":390,
            "locale":"en", "state":"prior", "input":{}
        }]);
        store(&dir.path().join("recheck-plan.json"), &selected).expect("locale fixture");
        let report = execute_with(
            None,
            &json!({"facts":[],"diagnostics":[]}),
            &json!({"path":"/one","capture":false,"routeLocales":{"/one":"ko"}}),
            dir.path(),
            &BTreeSet::from([390, 1440]),
            None,
        )
        .expect("locale fixture");
        assert_eq!(report["cells"].as_array().expect("locale fixture").len(), 1);
        assert_eq!(report["cells"][0]["locale"], "en");
        assert_eq!(report["locales"]["en"]["cells"], 1);
    }

    #[test]
    fn captured_map_without_content_assertion_remains_unverified() {
        let dir = tempfile::tempdir().unwrap();
        let (_, report) = execute_with(
            Some(&mut StaticPage),
            &json!({"facts": [], "diagnostics": []}),
            &json!({"path": "/", "screenDiscovery": {"sources": {}}, "hasScreenAssertion": false}),
            dir.path(),
            &BTreeSet::from([375]),
            None,
        )
        .unwrap_err();
        assert_eq!(report["screenDiscovery"]["capturedCells"], 1);
        assert_eq!(report["coverage"]["verified"], 0);
        assert_eq!(
            report["cells"][0]["reason"],
            "missing-screen-assertion: no configured or derivable source-model assertion"
        );
    }

    /// Counts the widths it is asked to render.
    struct CountingPage(Vec<u32>);
    impl Renderer for CountingPage {
        fn plans_without_heavy_runtime(&self) -> bool {
            true
        }

        fn capture(
            &mut self,
            spec: &Value,
            input: &Value,
            width: u32,
            image: &Path,
        ) -> Result<Value, Box<dyn std::error::Error>> {
            self.0.push(width);
            StaticPage.capture(spec, input, width, image)
        }
    }

    #[test]
    fn a_map_without_capture_plans_cells_and_loads_each_screen_once() {
        let dir = tempfile::tempdir().unwrap();
        let facts = json!({"facts":[{"file":"file","start":1,"end":2,"kind":"slot","owner":"Screen","shape":{"kind":"boolean"},"after":3,"init":[1,2]}],"diagnostics":[]});
        let mut page = CountingPage(Vec::new());
        // Planned cells are not failures: the map succeeds.
        let report = execute_with(
            Some(&mut page),
            &facts,
            &json!({"path": "/", "capture": false, "maxNoImprovementRounds": 1}),
            dir.path(),
            &BTreeSet::from([375, 1280]),
            None,
        )
        .expect("a map without capture succeeds");
        // The first state, once, at the widest width, to read the screen's links.
        assert_eq!(page.0, vec![1280]);
        let cells = report["cells"].as_array().unwrap();
        assert!(cells.len() >= 2, "{cells:?}");
        assert!(
            cells
                .iter()
                .all(|c| c["reason"] == "not-rendered" && c.get("image").is_none())
        );
        assert_eq!(report["coverage"]["attempted"], 0);
        assert_eq!(report["coverage"]["verified"], 0);
        // No evidence is written.
        assert!(
            fs::read_dir(dir.path())
                .unwrap()
                .filter_map(Result::ok)
                .all(|e| !e.file_name().to_string_lossy().ends_with(".png"))
        );
    }

    #[test]
    fn a_map_without_capture_never_calls_a_rendering_renderer() {
        struct HeavyRenderer;
        impl Renderer for HeavyRenderer {
            fn capture(
                &mut self,
                _: &Value,
                _: &Value,
                _: u32,
                _: &Path,
            ) -> Result<Value, Box<dyn std::error::Error>> {
                panic!("a heavy renderer must not launch without capture")
            }
        }

        let dir = tempfile::tempdir().unwrap();
        let mut heavy = HeavyRenderer;
        let report = execute_with(
            Some(&mut heavy),
            &json!({"facts": [], "diagnostics": []}),
            &json!({"path": "/", "capture": false, "routeSelector": "a[href]"}),
            dir.path(),
            &BTreeSet::from([375, 1280]),
            None,
        )
        .expect("a map without capture still plans its cells");
        assert_eq!(report["browser"], Value::Null);
        assert_eq!(report["coverage"]["captured"], 0);
        assert!(
            report["cells"]
                .as_array()
                .unwrap()
                .iter()
                .all(|c| c["status"] == "unverified" && c["reason"] == "not-rendered")
        );
    }

    #[test]
    fn stagnation_preserves_unattempted_cells_in_the_graph_and_denominator() {
        let dir = tempfile::tempdir().unwrap();
        let facts = json!({"facts":[{"file":"file","start":1,"end":2,"kind":"slot","owner":"Screen","shape":{"kind":"boolean"},"after":3,"init":[1,2]}],"diagnostics":[]});
        let widths = BTreeSet::from([375, 768]);
        let (code, report) = execute_with(
            Some(&mut StaticPage),
            &facts,
            &json!({"path":"/","maxNoImprovementRounds":1}),
            dir.path(),
            &widths,
            None,
        )
        .unwrap_err();
        assert_eq!(code, 5);
        assert_eq!(report["scenarios"][0]["termination"], "no-improvement");
        assert_eq!(report["coverage"]["attempted"], 4);
        assert_eq!(report["coverage"]["verified"], 4);
        assert_eq!(report["coverage"]["renderable"], 6);
        assert_eq!(
            report["cells"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|c| c["reason"] == "not-rendered")
                .count(),
            2
        );
        let graph: Value =
            serde_json::from_slice(&fs::read(dir.path().join("graph.json")).unwrap()).unwrap();
        assert_eq!(
            graph["nodes"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|n| n["kind"] == "cell")
                .count(),
            6
        );
    }

    #[test]
    fn default_run_exhausts_every_planned_state() {
        let dir = tempfile::tempdir().unwrap();
        let facts = json!({"facts":[{"file":"file","start":1,"end":2,"kind":"slot","owner":"Screen","shape":{"kind":"boolean"},"after":3,"init":[1,2]}],"diagnostics":[]});
        let widths = BTreeSet::from([375, 768]);
        let report = match execute_with(
            Some(&mut StaticPage),
            &facts,
            &json!({"path":"/"}),
            dir.path(),
            &widths,
            None,
        ) {
            Ok(body) | Err((_, body)) => body,
        };
        assert_eq!(report["remainingPlans"], 0);
        assert_eq!(report["scenarios"][0]["termination"], "exhausted");
        assert_eq!(
            report["coverage"]["attempted"],
            report["coverage"]["renderable"]
        );
    }

    #[test]
    fn bfs_discovers_multi_hop_routes_without_cycles_or_dynamic_id_explosion() {
        struct MultiHopSite;
        impl Renderer for MultiHopSite {
            fn capture(
                &mut self,
                spec: &Value,
                _inputs: &Value,
                width: u32,
                image: &Path,
            ) -> Result<Value, Box<dyn std::error::Error>> {
                fs::write(image, [width as u8])?;
                let path = spec["path"].as_str().unwrap_or("/");
                let links = match path {
                    "/" => json!(["/settings", "/orders/1", "/orders/2", "/orders/3"]),
                    "/settings" => json!(["/", "/settings/keys"]),
                    "/settings/keys" => json!(["/", "/settings", "/orders/4"]),
                    _ => json!(["/"]),
                };
                Ok(json!({
                    "ready": true,
                    "settled": true,
                    "width": width,
                    "path": path,
                    "hits": [],
                    "assertions": [],
                    "slots": {},
                    "instances": {},
                    "links": links,
                }))
            }
        }
        let dir = tempfile::tempdir().unwrap();
        let report = match execute_with(
            Some(&mut MultiHopSite),
            &json!({"facts": [], "diagnostics": []}),
            &json!({"path": "/", "routeSelector": "a[href]", "hasScreenAssertion": true}),
            dir.path(),
            &BTreeSet::from([1280]),
            None,
        ) {
            Ok(body) | Err((_, body)) => body,
        };
        let discovered: Vec<&str> = report["discoveredRoutes"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(Value::as_str)
            .collect();
        // Discovers depth-1 (`/settings`, `/orders/1`) AND depth-2 (`/settings/keys`),
        // ignores cyclic `/` & `/settings`, and collapses `/orders/2`, `/orders/3`, `/orders/4`.
        assert_eq!(discovered, vec!["/orders/1", "/settings", "/settings/keys"]);
        assert_eq!(report["cells"].as_array().unwrap().len(), 4);
    }

    #[test]
    fn visual_witness_verifies_non_branch_theme_slot_and_rejects_noop_slot() {
        let theme_slot = json!({
            "file": "rail.tsx",
            "owner": "Rail",
            "start": 1,
            "end": 10,
            "kind": "slot",
            "binding": 1,
            "init": [1, 2],
            "after": 3,
            "shape": {"kind": "union", "members": [{"kind": "literal", "value": "dark"}, {"kind": "literal", "value": "light"}]}
        });
        let noop_slot = json!({
            "file": "rail.tsx",
            "owner": "Rail",
            "start": 20,
            "end": 30,
            "kind": "slot",
            "binding": 2,
            "init": [20, 21],
            "after": 22,
            "shape": {"kind": "boolean"}
        });
        let theme_key = key(&theme_slot);
        let noop_key = key(&noop_slot);

        struct ThemeRenderer {
            theme_key: String,
            noop_key: String,
        }
        impl Renderer for ThemeRenderer {
            fn capture(
                &mut self,
                _spec: &Value,
                inputs: &Value,
                width: u32,
                image: &Path,
            ) -> Result<Value, Box<dyn std::error::Error>> {
                let theme = inputs
                    .get(&self.theme_key)
                    .and_then(Value::as_str)
                    .unwrap_or("dark");
                let noop = inputs
                    .get(&self.noop_key)
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                // Changing `theme` visibly changes the rendered pixels; `noop` does not.
                let pixel_byte = if theme == "light" { 240u8 } else { 20u8 };
                fs::write(image, [pixel_byte, width as u8])?;
                Ok(json!({
                    "ready": true,
                    "settled": true,
                    "width": width,
                    "path": "/",
                    "hits": [],
                    "assertions": [],
                    "responseChecks": {},
                    "responses": {"/": 200},
                    "slots": {
                        &self.theme_key: theme,
                        &self.noop_key: noop,
                    },
                }))
            }
        }

        let dir = tempfile::tempdir().unwrap();
        let mut renderer = ThemeRenderer {
            theme_key: theme_key.clone(),
            noop_key: noop_key.clone(),
        };
        let report = match execute_with(
            Some(&mut renderer),
            &json!({"facts": [theme_slot, noop_slot], "diagnostics": []}),
            &json!({"path": "/"}),
            dir.path(),
            &BTreeSet::from([1280]),
            None,
        ) {
            Ok(body) | Err((_, body)) => body,
        };
        let cells = report["cells"].as_array().unwrap();
        let theme_light = cells
            .iter()
            .find(|c| c["input"] == json!({&theme_key: "light"}))
            .expect("theme=light cell");
        assert_eq!(theme_light["status"], "verified");
        assert_eq!(
            theme_light["observation"]["visualWitness"][&theme_key],
            "visible-change"
        );
        let noop_true = cells
            .iter()
            .find(|c| c["input"] == json!({&noop_key: true}))
            .expect("noop=true cell");
        assert_eq!(noop_true["status"], "unverified");
        assert_eq!(noop_true["reason"], "missing-state-assertion");
    }

    #[test]
    fn capture_error_preserves_every_planned_cell_in_report_and_graph() {
        struct FailingWidth;
        impl Renderer for FailingWidth {
            fn capture(
                &mut self,
                spec: &Value,
                inputs: &Value,
                width: u32,
                image: &Path,
            ) -> Result<Value, Box<dyn std::error::Error>> {
                if width == 768 {
                    return Err("capture interrupted".into());
                }
                StaticPage.capture(spec, inputs, width, image)
            }
        }

        let dir = tempfile::tempdir().unwrap();
        let facts = json!({"facts":[],"diagnostics":[]});
        let spec = json!({"path":"/","scenarios":[{"name":"two"},{"name":"three"},{"name":"four"},{"name":"five"}]});
        let widths = BTreeSet::from([375, 768, 1280]);
        let run = |renderer: &mut dyn Renderer| {
            execute_with(Some(renderer), &facts, &spec, dir.path(), &widths, None)
        };
        let ids = |report: &Value| -> BTreeSet<(String, u32)> {
            report["cells"]
                .as_array()
                .unwrap()
                .iter()
                .map(|cell| {
                    (
                        cell["state"].as_str().unwrap().to_owned(),
                        cell["width"].as_u64().unwrap() as u32,
                    )
                })
                .collect()
        };
        let graph_ids = || -> BTreeSet<String> {
            let graph: Value =
                serde_json::from_reader(fs::File::open(dir.path().join("graph.json")).unwrap())
                    .unwrap();
            graph["nodes"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|node| node["kind"] == "cell")
                .map(|node| node["id"].as_str().unwrap().to_owned())
                .collect()
        };
        let expected = ids(&run(&mut StaticPage).unwrap());
        let expected_graph = graph_ids();
        assert_eq!(expected.len(), 15);
        assert_eq!(expected_graph.len(), 15);

        let (code, report) = run(&mut FailingWidth).unwrap_err();
        assert_eq!(code, 5);
        let saved: Value =
            serde_json::from_reader(fs::File::open(dir.path().join("report.json")).unwrap())
                .unwrap();
        assert_eq!(saved, report);
        assert_eq!(ids(&saved), expected);
        assert_eq!(graph_ids(), expected_graph);
        assert_eq!(saved["coverage"]["verified"], 10);
        assert_eq!(saved["coverage"]["renderable"], 15);
        for cell in saved["cells"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|c| c["width"] == 768)
        {
            assert_eq!(cell["status"], "unverified");
            assert_eq!(cell["reason"], "capture interrupted");
            assert!(cell.get("image").is_none());
        }
        let graph: Value =
            serde_json::from_slice(&fs::read(dir.path().join("graph.json")).unwrap()).unwrap();
        let snap = json!({"id":"run-partial","projectRoot":"/tmp/demo","projectName":"demo","timestampMs":1});
        let imported = imported_run(&snap, &saved, &graph);
        let summary = imported.coverage();
        assert_eq!(summary.verified, 10);
        assert_eq!(summary.unverified, 5);
        assert_eq!(summary.renderable, 15);
        assert_eq!(summary.unrenderable, 0);
    }

    fn imported_run(snapshot: &Value, report: &Value, graph: &Value) -> RunAggregate {
        let home = tempfile::tempdir().unwrap();
        let (mut store, _) = dui_storage::SqliteStore::open(home.path()).unwrap();
        let run = crate::archive::import_run(&mut store, snapshot, report, graph);
        store.load_run(&run).unwrap().expect("imported run")
    }

    #[test]
    fn missing_environment_is_counted_separately() {
        let dir = tempfile::tempdir().unwrap();
        let (_, report) = execute_with(
            None,
            &json!({"facts":[],"diagnostics":[]}),
            &json!({"path":"/"}),
            dir.path(),
            &BTreeSet::from([375]),
            None,
        )
        .unwrap_err();
        assert_eq!(report["coverage"]["renderable"], 0);
        assert_eq!(report["coverage"]["unrenderable"], 1);
        assert_eq!(report["cells"][0]["reason"], "no-render-env");
        let graph: Value =
            serde_json::from_slice(&fs::read(dir.path().join("graph.json")).unwrap()).unwrap();
        let snap = json!({"id":"run-unrenderable","projectRoot":"/tmp/demo","projectName":"demo","timestampMs":1});
        let imported = imported_run(&snap, &report, &graph);
        let summary = imported.coverage();
        assert_eq!(summary.renderable, 0);
        assert_eq!(summary.unrenderable, 1);
        assert_eq!(
            imported.cells()[0].status(),
            &dui_core::model::CellStatus::unrenderable("no-render-env").unwrap()
        );
    }

    #[test]
    fn runtime_only_branches_and_stagnation_termination_are_reported_separately() {
        let slot_a = json!({"file":"screen.tsx","owner":"Panel","start":1,"end":2,"kind":"slot","binding":1,"init":[1,2],"after":3,"shape":{"kind":"boolean"}});
        let slot_b = json!({"file":"screen.tsx","owner":"Panel","start":4,"end":5,"kind":"slot","binding":2,"init":[4,5],"after":6,"shape":{"kind":"boolean"}});
        let branch_a = json!({"file":"screen.tsx","owner":"Panel","start":10,"end":20,"kind":"branch","predicate":{"binding":1,"operator":"truthy"},"textWhenTrue":"On","textWhenFalse":"Off"});
        let key_a = key(&slot_a);
        let key_b = key(&slot_b);
        let branch_key = key(&branch_a);

        struct RuntimeBranchRenderer {
            key_a: String,
            key_b: String,
            branch_key: String,
        }
        impl Renderer for RuntimeBranchRenderer {
            fn capture(
                &mut self,
                spec: &Value,
                inputs: &Value,
                width: u32,
                image: &Path,
            ) -> Result<Value, Box<dyn std::error::Error>> {
                fs::write(image, format!("{inputs}-{width}"))?;
                let a = inputs
                    .get(&self.key_a)
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                let b = inputs
                    .get(&self.key_b)
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                let assertions: Vec<bool> = spec["assertions"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|_| true)
                    .collect();
                Ok(json!({
                    "ready": true,
                    "settled": true,
                    "width": width,
                    "path": spec["path"],
                    "assertions": assertions,
                    "slots": { &self.key_a: a, &self.key_b: b },
                    "responses": {},
                    "responseChecks": {},
                    "hits": [
                        format!("{}:{a}", self.branch_key),
                        "runtime-only.tsx#1:2:branch:true"
                    ]
                }))
            }
        }

        let dir_fwd = tempfile::tempdir().unwrap();
        let dir_rev = tempfile::tempdir().unwrap();
        let fwd_facts =
            json!({"facts":[slot_a.clone(), slot_b.clone(), branch_a.clone()],"diagnostics":[]});
        let rev_facts = json!({"facts":[branch_a, slot_b, slot_a],"diagnostics":[]});
        let spec = json!({"path":"/","maxNoImprovementRounds":1});
        let widths = BTreeSet::from([375]);

        let mut r1 = RuntimeBranchRenderer {
            key_a: key_a.clone(),
            key_b: key_b.clone(),
            branch_key: branch_key.clone(),
        };
        let (code_fwd, report_fwd) = execute_with(
            Some(&mut r1),
            &fwd_facts,
            &spec,
            dir_fwd.path(),
            &widths,
            None,
        )
        .unwrap_err();
        assert_eq!(code_fwd, 5, "unexpected error: {report_fwd}");

        let mut r2 = RuntimeBranchRenderer {
            key_a,
            key_b,
            branch_key,
        };
        let (_, report_rev) = execute_with(
            Some(&mut r2),
            &rev_facts,
            &spec,
            dir_rev.path(),
            &widths,
            None,
        )
        .unwrap_err();

        // Identical plans, cell IDs, verdicts, and coverage regardless of fact ordering.
        assert_eq!(report_fwd["cells"], report_rev["cells"]);
        assert_eq!(report_fwd["coverage"], report_rev["coverage"]);
        assert_eq!(
            report_fwd["runtimeOnlyInstrumentedBranches"],
            json!(["runtime-only.tsx#1:2:branch:true"])
        );
        assert_eq!(report_fwd["coverage"]["branchOutcomes"], 2);
        assert_eq!(report_fwd["coverage"]["observedBranchOutcomes"], 2);
        assert_eq!(report_fwd["scenarios"][0]["termination"], "no-improvement");
        assert!(report_fwd["remainingPlans"].as_u64().unwrap() > 0);
        // Every remaining planned state is preserved as an explicit unverified cell.
        assert!(
            report_fwd["cells"]
                .as_array()
                .unwrap()
                .iter()
                .any(|c| c["status"] == "unverified" && c["reason"] == "not-rendered")
        );
    }

    #[test]
    fn screen_discovery_surfaces_mock_diagnostics_in_report_and_limitations() {
        let dir = tempfile::tempdir().expect("tempdir");
        let (_, report) = execute_with(
            Some(&mut StaticPage),
            &json!({
                "compiler": "none",
                "sourceFiles": ["dist/index.html"],
                "facts": [],
                "diagnostics": [],
                "autoMocks": {}
            }),
            &json!({
                "host": "static",
                "surface": "universal-web",
                "path": "/",
                "requiredRequests": ["/api/shelf"],
                "readySelector": "main",
                "hasScreenAssertion": true,
                "screenDiscovery": {"mode": "links", "sources": {"/": {"kind": "entry"}}}
            }),
            dir.path(),
            &BTreeSet::from([768]),
            None,
        )
        .expect_err("unmocked required request must fail verification");
        assert_eq!(
            report["mockDiagnostics"][0]["code"],
            "compiler-mocks-unavailable"
        );
        assert_eq!(report["mockDiagnostics"][0]["paths"], json!(["/api/shelf"]));
        let limitations = report["screenDiscovery"]["limitations"]
            .as_array()
            .expect("screenDiscovery.limitations array");
        assert!(
            limitations
                .iter()
                .any(|l| l.as_str().is_some_and(|s| s.contains("/api/shelf"))),
            "expected /api/shelf diagnostic in limitations: {limitations:?}"
        );
    }

    #[test]
    fn screen_discovery_branchless_route_does_not_fail_expects_probe_for_other_route_branch() {
        let dir = tempfile::tempdir().expect("tempdir");
        let other_route_branch = json!({
            "file": "other.tsx",
            "owner": "Other",
            "start": 1,
            "end": 10,
            "kind": "branch",
            "predicate": {"binding": 1, "operator": "truthy"},
        });
        let report = execute_with(
            Some(&mut StaticPage),
            &json!({
                "compiler": "7.0.2",
                "sourceFiles": ["home.tsx", "other.tsx"],
                "facts": [other_route_branch],
                "diagnostics": [],
                "autoMocks": {"generated": {}, "unresolved": []},
            }),
            &json!({
                "path": "/",
                "readySelector": "main",
                "hasScreenAssertion": true,
                "screenDiscovery": {"mode": "router", "sources": {"/": "home.tsx"}}
            }),
            dir.path(),
            &BTreeSet::from([768]),
            None,
        )
        .expect("branchless route on multi-route map must verify without unrelated branch hit");
        assert_eq!(report["coverage"]["verified"], 1);
        assert_eq!(report["cells"][0]["status"], "verified");
    }
}
