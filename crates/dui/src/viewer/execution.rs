//! Browserless expansion jobs for source-model cards. The viewer never waits for one of
//! these jobs before painting: requests are queued here, at most two sandboxed Node/jsdom
//! executions run at once, and a hot-reload generation change kills and forgets stale work.

use crate::{browserless_expand, expand_image_assets, os_language, source_inputs};
use dui_core::source_model::SourceModel;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, VecDeque},
    fs,
    path::PathBuf,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    thread,
};

const MAX_PARALLEL_EXECUTIONS: usize = 2;
const MAX_COMPLETED_RESULTS: usize = 16;

#[derive(Clone)]
pub(crate) struct ExecutionService {
    inner: Arc<ServiceInner>,
}

type Runner = Arc<dyn Fn(&ExecutionWork, &Arc<AtomicBool>) -> Value + Send + Sync>;

struct ServiceInner {
    state: Mutex<ServiceState>,
    generation: AtomicU64,
    runner: Runner,
}

#[derive(Default)]
struct ServiceState {
    jobs: BTreeMap<String, JobEntry>,
    queued: VecDeque<String>,
    running: usize,
    next_sequence: u64,
}

struct JobEntry {
    work: ExecutionWork,
    cancel: Arc<AtomicBool>,
    generation: u64,
    sequence: u64,
    running: bool,
    result: Option<Value>,
}

#[derive(Clone)]
pub(crate) struct ExecutionWork {
    pub archive_root: PathBuf,
    pub asset_root: PathBuf,
    pub model: Arc<SourceModel>,
    pub revision: u64,
    pub component: String,
    pub route: Option<String>,
    pub state: Option<String>,
    pub time: browserless_expand::ExecuteTimeSelection,
    pub width: f64,
    pub height: Option<f64>,
}

impl ExecutionService {
    pub(crate) fn new() -> Self {
        Self::with_runner(Arc::new(execute_work))
    }

    fn with_runner(runner: Runner) -> Self {
        Self {
            inner: Arc::new(ServiceInner {
                state: Mutex::new(ServiceState::default()),
                generation: AtomicU64::new(0),
                runner,
            }),
        }
    }

    /// Invalidate every result and ask running sandbox children to exit. The generation
    /// increments even when no work exists, so a late completion can never become current.
    pub(crate) fn cancel_stale(&self) {
        self.inner.generation.fetch_add(1, Ordering::SeqCst);
        if let Ok(mut state) = self.inner.state.lock() {
            state.queued.clear();
            state.jobs.retain(|_, job| {
                if job.result.is_some() {
                    return false;
                }
                job.cancel.store(true, Ordering::SeqCst);
                job.running
            });
        }
    }

    pub(crate) fn request(&self, work: ExecutionWork) -> Value {
        let key = job_key(&work);
        let (response, should_pump) = {
            let Ok(mut state) = self.inner.state.lock() else {
                return error_response(&work, "execution-state-poisoned");
            };
            if let Some(job) = state.jobs.get(&key) {
                let response = job
                    .result
                    .clone()
                    .unwrap_or_else(|| pending_response(&work));
                (response, false)
            } else {
                let generation = self.inner.generation.load(Ordering::SeqCst);
                state.next_sequence = state.next_sequence.saturating_add(1);
                let sequence = state.next_sequence;
                let cancel = Arc::new(AtomicBool::new(false));
                state.jobs.insert(
                    key.clone(),
                    JobEntry {
                        work: work.clone(),
                        cancel,
                        generation,
                        sequence,
                        running: false,
                        result: None,
                    },
                );
                state.queued.push_back(key);
                (pending_response(&work), true)
            }
        };
        if should_pump {
            self.pump();
        }
        response
    }

    fn pump(&self) {
        let mut selected = Vec::new();
        if let Ok(mut state) = self.inner.state.lock() {
            while state.running < MAX_PARALLEL_EXECUTIONS {
                let Some(next) = take_next(&mut state) else {
                    break;
                };
                selected.push(next);
            }
        }
        for (key, work, cancel, generation) in selected {
            let inner = Arc::clone(&self.inner);
            thread::spawn(move || {
                let result = (inner.runner)(&work, &cancel);
                if let Ok(mut state) = inner.state.lock() {
                    state.running = state.running.saturating_sub(1);
                    let current = inner.generation.load(Ordering::SeqCst) == generation
                        && !cancel.load(Ordering::SeqCst);
                    if current && let Some(job) = state.jobs.get_mut(&key) {
                        job.result = Some(result);
                        job.running = false;
                    } else {
                        state.jobs.remove(&key);
                    }
                    trim_completed(&mut state);
                }
                ExecutionService { inner }.pump();
            });
        }
    }
}

fn take_next(state: &mut ServiceState) -> Option<(String, ExecutionWork, Arc<AtomicBool>, u64)> {
    while let Some(key) = state.queued.pop_front() {
        enum Action {
            Remove,
            Start(String, ExecutionWork, Arc<AtomicBool>, u64),
        }
        let action = if let Some(job) = state.jobs.get_mut(&key) {
            if job.result.is_some() || job.cancel.load(Ordering::SeqCst) {
                Action::Remove
            } else {
                job.running = true;
                Action::Start(
                    key.clone(),
                    job.work.clone(),
                    Arc::clone(&job.cancel),
                    job.generation,
                )
            }
        } else {
            Action::Remove
        };
        match action {
            Action::Remove => {
                if state.jobs.get(&key).is_some_and(|job| !job.running) {
                    state.jobs.remove(&key);
                }
            }
            Action::Start(key, work, cancel, generation) => {
                state.running = state.running.saturating_add(1);
                return Some((key, work, cancel, generation));
            }
        }
    }
    None
}

fn trim_completed(state: &mut ServiceState) {
    let completed = state
        .jobs
        .values()
        .filter(|job| job.result.is_some())
        .count();
    if completed <= MAX_COMPLETED_RESULTS {
        return;
    }
    let mut completed_keys: Vec<(u64, String)> = state
        .jobs
        .iter()
        .filter(|(_, job)| job.result.is_some())
        .map(|(key, job)| (job.sequence, key.clone()))
        .collect();
    completed_keys.sort();
    for (_, key) in completed_keys
        .into_iter()
        .take(completed - MAX_COMPLETED_RESULTS)
    {
        state.jobs.remove(&key);
    }
}

fn job_key(work: &ExecutionWork) -> String {
    let time = match work.time {
        browserless_expand::ExecuteTimeSelection::Combined => Value::Null,
        browserless_expand::ExecuteTimeSelection::Settle => json!("settle"),
        browserless_expand::ExecuteTimeSelection::TimeMs(time_ms) => json!(time_ms),
    };
    json!([
        work.revision,
        work.component,
        work.route,
        work.state,
        time,
        work.width,
        work.height,
    ])
    .to_string()
}

fn pending_response(work: &ExecutionWork) -> Value {
    json!({
        "status":"ok",
        "execution":{
            "status":"pending",
            "result":"static",
            "reason":"execution-running-in-background",
            "modelRevision":work.revision,
        }
    })
}

fn error_response(work: &ExecutionWork, reason: &str) -> Value {
    json!({
        "status":"ok",
        "execution":{
            "status":"execution-failed",
            "result":"static",
            "reason":reason,
            "resourceLimit":dui_render_browserless::budget::resource_limit_of(reason),
            "modelRevision":work.revision,
        }
    })
}

fn execute_work(work: &ExecutionWork, cancel: &Arc<AtomicBool>) -> Value {
    let model_path = work.archive_root.join("source-model.json");
    let inputs_path = work.archive_root.join(source_inputs::ARCHIVE_FILE);
    let mut input_error = None;
    let inputs_json = if inputs_path.is_file() {
        match fs::read(&inputs_path)
            .map_err(|error| error.to_string())
            .and_then(|bytes| {
                serde_json::from_slice::<Value>(&bytes).map_err(|error| error.to_string())
            })
            .and_then(|mut inputs| {
                source_inputs::hydrate_archive_assets(&inputs_path, &mut inputs).map_err(
                    |(_, error)| {
                        error["reason"]
                            .as_str()
                            .unwrap_or("invalid sourceInputs")
                            .to_owned()
                    },
                )?;
                Ok(inputs)
            }) {
            Ok(inputs) => Some(inputs),
            Err(error) => {
                input_error = Some(format!("execution-input-missing: {error}"));
                None
            }
        }
    } else {
        None
    };

    let mut values = inputs_json
        .as_ref()
        .and_then(|inputs| dui_expand::input_values(inputs, work.state.as_deref()).ok())
        .unwrap_or_default();
    if values.environment.language_source != dui_core::source_model::LanguageSource::State {
        if let Some(language) = os_language::preferred_language() {
            values.environment.language = Some(language);
            values.environment.language_source = dui_core::source_model::LanguageSource::Os;
        } else {
            values.environment.language = None;
            values.environment.language_source = dui_core::source_model::LanguageSource::Unknown;
        }
    }
    if values.environment.font_minimums.is_none() {
        values.environment.font_minimums = dui_expand::chromium_font_size_minimums(
            std::env::consts::OS,
            values.environment.language.as_deref(),
        );
    }
    let expand_options = dui_expand::ExpandOptions {
        component: work.component.clone(),
        values,
        viewport: Some(dui_expand::Viewport {
            width: work.width,
            height: work.height,
            initial_font_size: 16.0,
            color_scheme: None,
            media: dui_expand::MediaEnvironment::default(),
        }),
        root_font_size: None,
        settled_execution: false,
    };
    let execute = browserless_expand::ExecuteOptions {
        enabled: true,
        route: work.route.clone(),
        execute_time: work.time,
        language: expand_options.values.environment.language.clone(),
        cancellation: Some(cancel.clone()),
        ..browserless_expand::ExecuteOptions::default()
    };
    let model_bytes = match serde_json::to_vec(work.model.as_ref()) {
        Ok(bytes) => bytes,
        Err(error) => {
            return error_response(work, &format!("execution-output-invalid: {error}"));
        }
    };
    let model_sha256 = format!("{:x}", Sha256::digest(&model_bytes));
    if cancel.load(Ordering::SeqCst) {
        return error_response(work, "execution-cancelled: stale hot-reload generation");
    }
    let preparation = browserless_expand::prepare_model(
        work.model.as_ref(),
        &model_path,
        &work.component,
        inputs_json.as_ref(),
        work.state.as_deref(),
        Some(work.width),
        work.height,
        Some(&model_sha256),
        &execute,
        Some(&expand_options),
    );
    if cancel.load(Ordering::SeqCst) {
        return error_response(work, "execution-cancelled: stale hot-reload generation");
    }
    let mut preparation = match preparation {
        Ok(preparation) => preparation,
        Err((_, error)) => {
            let reason = error["reason"]
                .as_str()
                .or_else(|| error["message"].as_str())
                .unwrap_or("execution preparation failed");
            return error_response(work, reason);
        }
    };
    if let Some(error) = input_error
        && preparation.failure.is_none()
    {
        preparation.failure = Some(error);
    }

    let prepared = preparation.expanded.take();
    let expanded = match prepared {
        Some(browserless_expand::PreparedExpansion::Expanded(expanded)) => {
            serde_json::to_value(&expanded.model).ok()
        }
        Some(browserless_expand::PreparedExpansion::Cached { model, .. }) => Some(model),
        None => dui_expand::expand_model(&preparation.model, &expand_options)
            .ok()
            .and_then(|expanded| serde_json::to_value(&expanded.model).ok()),
    };
    let Some(mut expanded_model) = expanded else {
        return error_response(
            work,
            "expansion-unavailable: the static expansion could not be produced",
        );
    };
    let failed = preparation.failure.as_deref();
    if let Some(reason) = failed {
        browserless_expand::label_fallback(&mut expanded_model, reason);
    } else {
        browserless_expand::label_success(&mut expanded_model, preparation.evidence.as_ref());
    }
    let materialized = expand_image_assets::materialize_expanded_model_into(
        &mut expanded_model,
        &model_path,
        &work.asset_root,
    );
    let verification = if failed.is_some() {
        None
    } else {
        browserless_expand::executed_verification(&expanded_model)
    };
    let language = expand_options.values.environment.language.clone();
    let language_source = expand_options.values.environment.language_source;
    json!({
        "status":"ok",
        "execution":{
            "status":if failed.is_some() { "execution-failed" } else { "executed" },
            "result":if failed.is_some() { "static" } else { "executed" },
            "reason":failed,
            "resourceLimit":failed.and_then(dui_render_browserless::budget::resource_limit_of),
            "verification":verification,
            "modelRevision":work.revision,
            "language":language,
            "languageSource":language_source,
            "evidence":preparation.evidence,
            "materializedImages":{
                "linked":materialized.linked,
                "copied":materialized.copied,
                "bytes":materialized.bytes,
            },
        },
        "model":expanded_model,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    fn test_model() -> SourceModel {
        serde_json::from_value(json!({
            "schemaVersion":1,
            "extractor":{"name":"test","version":"0"},
            "files":[{"path":"src/test.tsx","language":"typescript","sha256":"0000000000000000000000000000000000000000000000000000000000000000"}],
            "components":[{
                "id":"root",
                "name":"root",
                "location":{"file":"src/test.tsx","line":1,"column":1,"start":0,"end":1},
                "root":{"kind":"text","id":"root@0","parts":[{"kind":"literal","value":"test"}],"location":{"file":"src/test.tsx","line":1,"column":1,"start":0,"end":1}}
            }]
        }))
        .expect("valid test source model")
    }

    fn work(revision: u64, component: &str) -> ExecutionWork {
        ExecutionWork {
            archive_root: PathBuf::new(),
            asset_root: PathBuf::new(),
            model: Arc::new(test_model()),
            revision,
            component: component.to_owned(),
            route: None,
            state: None,
            time: browserless_expand::ExecuteTimeSelection::Combined,
            width: 390.0,
            height: Some(844.0),
        }
    }

    fn shared_route_model() -> SourceModel {
        let mut model = test_model();
        let location = model.components[0].location.clone();
        model.screens = ["/alpha", "/beta"]
            .into_iter()
            .map(|route| dui_core::source_model::Screen {
                id: format!("route:{route}"),
                name: route.trim_start_matches('/').to_owned(),
                route: Some(route.to_owned()),
                route_template: None,
                component: "root".to_owned(),
                layout_chain: Vec::new(),
                origin: dui_core::source_model::Origin::Syntax,
                location: location.clone(),
            })
            .collect();
        model
    }

    #[test]
    fn screen_route_is_part_of_the_job_key_and_reaches_preparation() {
        let cancel = Arc::new(AtomicBool::new(false));
        let mut alpha = work(0, "root");
        alpha.model = Arc::new(shared_route_model());
        alpha.route = Some("/alpha".to_owned());
        let mut beta = alpha.clone();
        beta.route = Some("/beta".to_owned());
        assert_ne!(job_key(&alpha), job_key(&beta));

        let directory = tempfile::tempdir().expect("tempdir");
        let project = directory.path().join("project");
        let archive = directory.path().join("archive");
        fs::create_dir_all(&project).expect("project");
        fs::create_dir_all(&archive).expect("archive");
        fs::write(
            archive.join("snapshot.json"),
            serde_json::to_vec(&json!({"projectRoot": project})).expect("snapshot json"),
        )
        .expect("snapshot");
        alpha.archive_root = archive.clone();
        beta.archive_root = archive;

        let mut unrouted = alpha.clone();
        unrouted.route = None;
        let unrouted_response = execute_work(&unrouted, &cancel);
        let unrouted_reason = unrouted_response["execution"]["reason"]
            .as_str()
            .unwrap_or_default();
        assert!(
            unrouted_reason.contains("screen of 2 routes"),
            "component-only work must still fail closed: {unrouted_reason}"
        );

        let routed_response = execute_work(&alpha, &cancel);
        let routed_reason = routed_response["execution"]["reason"]
            .as_str()
            .unwrap_or_default();
        assert!(
            !routed_reason.contains("screen of 2 routes"),
            "the screen route must reach execution preparation: {routed_reason}"
        );
    }

    #[test]
    fn stale_cancellation_reaches_the_running_job() {
        let entered = Arc::new(AtomicUsize::new(0));
        let cancelled = Arc::new(AtomicBool::new(false));
        let entered_runner = Arc::clone(&entered);
        let cancelled_runner = Arc::clone(&cancelled);
        let service = ExecutionService::with_runner(Arc::new(move |_, cancel| {
            entered_runner.fetch_add(1, Ordering::SeqCst);
            while !cancel.load(Ordering::SeqCst) {
                thread::sleep(std::time::Duration::from_millis(1));
            }
            cancelled_runner.store(true, Ordering::SeqCst);
            json!({"status":"ok"})
        }));
        let first = service.request(work(0, "one"));
        assert_eq!(first["execution"]["status"], "pending");
        for _ in 0..100 {
            if entered.load(Ordering::SeqCst) > 0 {
                break;
            }
            thread::sleep(std::time::Duration::from_millis(1));
        }
        service.cancel_stale();
        for _ in 0..100 {
            if cancelled.load(Ordering::SeqCst) {
                break;
            }
            thread::sleep(std::time::Duration::from_millis(1));
        }
        assert!(cancelled.load(Ordering::SeqCst));
    }

    #[test]
    fn a_completed_job_is_served_for_the_same_key() {
        let service = ExecutionService::with_runner(Arc::new(|_, _| {
            json!({
                "status":"ok",
                "execution":{"status":"executed","result":"executed"},
                "model":{"schemaVersion":1}
            })
        }));
        let first = service.request(work(3, "same"));
        assert_eq!(first["execution"]["status"], "pending");
        for _ in 0..100 {
            let next = service.request(work(3, "same"));
            if next["execution"]["status"] == "executed" {
                assert_eq!(next["model"]["schemaVersion"], 1);
                return;
            }
            thread::sleep(std::time::Duration::from_millis(1));
        }
        panic!("execution result was not stored");
    }

    #[test]
    fn at_most_two_jobs_run_in_parallel() {
        let running = Arc::new(AtomicUsize::new(0));
        let maximum = Arc::new(AtomicUsize::new(0));
        let running_runner = Arc::clone(&running);
        let maximum_runner = Arc::clone(&maximum);
        let service = ExecutionService::with_runner(Arc::new(move |_, _| {
            let now = running_runner.fetch_add(1, Ordering::SeqCst) + 1;
            loop {
                let seen = maximum_runner.load(Ordering::SeqCst);
                if now <= seen
                    || maximum_runner
                        .compare_exchange(seen, now, Ordering::SeqCst, Ordering::SeqCst)
                        .is_ok()
                {
                    break;
                }
            }
            thread::sleep(std::time::Duration::from_millis(5));
            running_runner.fetch_sub(1, Ordering::SeqCst);
            json!({"status":"ok"})
        }));
        for index in 0..5 {
            service.request(work(0, &format!("c{index}")));
        }
        for _ in 0..200 {
            if service
                .inner
                .state
                .lock()
                .map(|state| state.running == 0)
                .unwrap_or(false)
            {
                break;
            }
            thread::sleep(std::time::Duration::from_millis(1));
        }
        assert!(maximum.load(Ordering::SeqCst) <= MAX_PARALLEL_EXECUTIONS);
    }
}
