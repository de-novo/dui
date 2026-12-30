//! Browserless expansion jobs for source-model cards. The viewer never waits for one of
//! these jobs before painting: requests are queued here, at most two sandboxed Node/jsdom
//! executions run at once, and a hot-reload generation change kills and forgets stale work.

use super::executed_card::{ExecutedCard, archive_inputs, executed_card, expansion_request};
use crate::browserless_expand;
use crate::browserless_expand::build_evidence::{self, Hashes};
use dui_core::source_model::{ScrollbarEnvironment, SourceModel};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, VecDeque},
    path::PathBuf,
    sync::{
        Arc, Condvar, Mutex, OnceLock,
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

type Runner = Arc<dyn Fn(&ExecutionWork, &Arc<AtomicBool>, &mut Hashes) -> Value + Send + Sync>;

struct ServiceInner {
    state: Mutex<ServiceState>,
    changed: Condvar,
    generation: AtomicU64,
    runner: Runner,
}

#[derive(Default)]
struct ServiceState {
    completions: u64,
    jobs: BTreeMap<String, JobEntry>,
    queued: VecDeque<String>,
    background_running: bool,
    running: usize,
    next_sequence: u64,
}

struct JobEntry {
    work: ExecutionWork,
    cancel: Arc<AtomicBool>,
    generation: u64,
    sequence: u64,
    running: bool,
    result: Option<(Arc<Value>, Arc<Hashes>)>,
}

/// The digest belongs to these immutable bytes, never to a path or a
/// revision number shared by unrelated maps. Hash lazily off the viewer lock.
pub(crate) struct ExecutionModel {
    source: Arc<SourceModel>,
    digest: OnceLock<Result<String, String>>,
}

impl ExecutionModel {
    pub(super) fn new(source: Arc<SourceModel>) -> Arc<Self> {
        Arc::new(Self {
            source,
            digest: OnceLock::new(),
        })
    }

    pub(super) fn source(&self) -> &SourceModel {
        &self.source
    }

    fn sha256(&self) -> Result<&str, &str> {
        self.digest
            .get_or_init(|| {
                let mut hasher = Sha256::new();
                serde_json::to_writer(&mut hasher, self.source())
                    .map_err(|error| error.to_string())?;
                Ok(format!("{:x}", hasher.finalize()))
            })
            .as_deref()
            .map_err(String::as_str)
    }
}

#[derive(Clone)]
pub(crate) struct ExecutionWork {
    /// Scheduling hint only. Selecting a queued card must reuse its execution key.
    pub background: bool,
    pub archive_root: PathBuf,
    pub asset_root: PathBuf,
    pub model: Arc<ExecutionModel>,
    pub revision: u64,
    pub source_edit_ns: u128,
    pub host_language: Option<String>,
    pub host_scrollbar: Option<ScrollbarEnvironment>,
    pub inputs_hash: Option<[u8; 32]>,
    pub component: String,
    /// The screen in the model. The component can be that of several.
    pub screen: Option<String>,
    pub route: Option<String>,
    pub state: Option<String>,
    pub time: browserless_expand::ExecuteTimeSelection,
    pub width: f64,
    pub height: Option<f64>,
}

impl ExecutionWork {
    /// Binds the work to the inputs that the archive has now.
    pub(super) fn fix_inputs(&mut self) -> Result<(), &'static str> {
        self.inputs_hash = archive_inputs(self)?.1;
        Ok(())
    }
}

impl ExecutionService {
    pub(crate) fn new() -> Self {
        Self::with_runner(Arc::new(execute_work))
    }

    fn with_runner(runner: Runner) -> Self {
        Self {
            inner: Arc::new(ServiceInner {
                state: Mutex::new(ServiceState::default()),
                changed: Condvar::new(),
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
            self.inner.wake_viewers(&mut state);
        }
    }

    /// Whether a page is being executed or waits for it.
    pub(super) fn is_busy(&self) -> bool {
        let state = self.inner.state.lock();
        state.is_ok_and(|state| state.running > 0 || !state.queued.is_empty())
    }

    pub(super) fn completions(&self) -> Option<u64> {
        self.inner.state.lock().ok().map(|state| state.completions)
    }

    /// Long polls can wait for the worker instead of rehashing a whole
    /// project repeatedly. A completion just before the wait also counts.
    pub(super) fn wait_for_result(&self, before: u64, limit: std::time::Duration) {
        if let Ok(state) = self.inner.state.lock() {
            drop(
                self.inner
                    .changed
                    .wait_timeout_while(state, limit, |state| state.completions == before),
            );
        }
    }

    pub(crate) fn request(&self, mut work: ExecutionWork) -> Value {
        if let Err(reason) = work.fix_inputs() {
            return error_response(&work, reason);
        }
        (*self.request_prepared(work)).clone()
    }

    /// ScreenSource already bound the archived inputs. Share the finished
    /// model with the viewer without copying it on each poll.
    pub(super) fn request_prepared(&self, work: ExecutionWork) -> Arc<Value> {
        let key = job_key(&work);
        // File reads must not hold the scheduler lock. Check the sequence again
        // before using the result in case a rebuild cancelled it meanwhile.
        let cached_generation = self.inner.generation.load(Ordering::SeqCst);
        let cached = {
            let Ok(state) = self.inner.state.lock() else {
                return Arc::new(error_response(&work, "execution-state-poisoned"));
            };
            state.jobs.get(&key).and_then(|job| {
                job.result
                    .as_ref()
                    .map(|(_, files)| (job.sequence, Arc::clone(files)))
            })
        };
        let checked = cached.map(|(seq, files)| (seq, build_evidence::current(&files)));
        {
            let Ok(mut state) = self.inner.state.lock() else {
                return Arc::new(error_response(&work, "execution-state-poisoned"));
            };
            if let Some(job) = state.jobs.get_mut(&key) {
                if !work.background && job.work.background && !job.running && job.result.is_none() {
                    // A new foreground poll can start a queued card immediately.
                    // Never restart a running job or change its worker accounting.
                    job.work.background = false;
                    drop(state);
                    self.pump();
                    return Arc::new(pending_response(&work));
                }
                match (&job.result, checked) {
                    (Some((value, _)), Some((seq, true))) if seq == job.sequence => {
                        return Arc::clone(value);
                    }
                    (Some(_), Some((seq, false))) if seq == job.sequence => {
                        state.jobs.remove(&key);
                    }
                    _ => return Arc::new(pending_response(&work)),
                }
            } else if cached_generation != self.inner.generation.load(Ordering::SeqCst) {
                return Arc::new(error_response(
                    &work,
                    "execution-cancelled: stale hot-reload generation",
                ));
            }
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
        }
        self.pump();
        Arc::new(pending_response(&work))
    }

    /// A numbered result must still belong to the current generation and its
    /// archived inputs and built files must still be the ones that were read.
    /// Looking up an expired picture never schedules a replacement job.
    pub(super) fn current_picture(&self, picture: &Arc<Value>) -> bool {
        let job = self.inner.state.lock().ok().and_then(|state| {
            state.jobs.values().find_map(|job| {
                let (result, files) = job.result.as_ref()?;
                Arc::ptr_eq(result, picture)
                    .then(|| (job.work.clone(), Arc::clone(files), job.generation))
            })
        });
        let Some((work, files, generation)) = job else {
            return false;
        };
        build_evidence::current(&files)
            && archive_inputs(&work).is_ok_and(|(_, hash)| hash == work.inputs_hash)
            && self.inner.state.lock().is_ok_and(|state| {
                generation == self.inner.generation.load(Ordering::SeqCst)
                    && state.jobs.get(&job_key(&work)).is_some_and(|job| {
                        job.result
                            .as_ref()
                            .is_some_and(|(current, _)| Arc::ptr_eq(current, picture))
                    })
            })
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
                let mut files = Hashes::new();
                let result = (inner.runner)(&work, &cancel, &mut files);
                if let Ok(mut state) = inner.state.lock() {
                    state.running = state.running.saturating_sub(1);
                    if work.background {
                        state.background_running = false;
                    }
                    let current = inner.generation.load(Ordering::SeqCst) == generation
                        && !cancel.load(Ordering::SeqCst);
                    // The service bound inputs A before queueing. If the worker
                    // observed B, its failure is not evidence about A.
                    if current
                        && result["execution"]["reason"] != super::executed_card::CHANGED_INPUTS
                        && let Some(job) = state.jobs.get_mut(&key)
                    {
                        job.result = Some((Arc::new(result), Arc::new(files)));
                        job.running = false;
                    } else {
                        state.jobs.remove(&key);
                    }
                    trim_completed(&mut state);
                    inner.wake_viewers(&mut state);
                }
                ExecutionService { inner }.pump();
            });
        }
    }
}

impl ServiceInner {
    fn wake_viewers(&self, state: &mut ServiceState) {
        state.completions = state.completions.wrapping_add(1);
        self.changed.notify_all();
    }
}

fn take_next(state: &mut ServiceState) -> Option<(String, ExecutionWork, Arc<AtomicBool>, u64)> {
    while !state.queued.is_empty() {
        // One worker drains the background queue continuously, even while the
        // tab is between polls. Only foreground requests may overlap that job.
        let index = if state.background_running {
            state
                .queued
                .iter()
                .position(|key| state.jobs.get(key).is_none_or(|job| !job.work.background))?
        } else {
            0
        };
        let key = state.queued.remove(index)?;
        enum Action {
            Remove,
            Start(String, Box<ExecutionWork>, Arc<AtomicBool>, u64),
        }
        let action = if let Some(job) = state.jobs.get_mut(&key) {
            if job.result.is_some() || job.cancel.load(Ordering::SeqCst) {
                Action::Remove
            } else {
                job.running = true;
                Action::Start(
                    key.clone(),
                    Box::new(job.work.clone()),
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
                state.background_running |= work.background;
                state.running = state.running.saturating_add(1);
                return Some((key, *work, cancel, generation));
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
        browserless_expand::ExecuteTimeSelection::Shown => Value::Null,
        browserless_expand::ExecuteTimeSelection::Combined => json!("combined"),
        browserless_expand::ExecuteTimeSelection::Settle => json!("settle"),
        browserless_expand::ExecuteTimeSelection::TimeMs(time_ms) => json!(time_ms),
    };
    json!([
        work.revision,
        work.source_edit_ns.to_string(),
        work.host_language,
        work.host_scrollbar,
        work.inputs_hash,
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

fn stop_when_cancelled(cancel: &AtomicBool) -> Result<(), String> {
    if cancel.load(Ordering::SeqCst) {
        return Err("execution-cancelled: stale hot-reload generation".to_owned());
    }
    Ok(())
}

fn execute_work(work: &ExecutionWork, cancel: &Arc<AtomicBool>, files: &mut Hashes) -> Value {
    run_work(work, cancel, files).unwrap_or_else(|reason| error_response(work, &reason))
}

fn run_work(
    work: &ExecutionWork,
    cancel: &Arc<AtomicBool>,
    files: &mut Hashes,
) -> Result<Value, String> {
    let model_path = work.archive_root.join("source-model.json");
    let (inputs, expand_options) = expansion_request(work)?;
    let execute = browserless_expand::ExecuteOptions {
        archive_navigation: true,
        needs_picture: true,
        enabled: true,
        source_edit_ns: work.source_edit_ns,
        route: work.route.clone(),
        execute_time: work.time,
        language: expand_options.values.environment.language.clone(),
        cancellation: Some(cancel.clone()),
        ..browserless_expand::ExecuteOptions::default()
    };
    let model_sha256 = work
        .model
        .sha256()
        .map_err(|error| format!("execution-output-invalid: {error}"))?;
    stop_when_cancelled(cancel)?;
    let preparation = browserless_expand::prepare_model(
        work.model.source(),
        &browserless_expand::PrepareModelRequest {
            model_path: &model_path,
            component: &work.component,
            inputs: inputs.as_ref(),
            state: work.state.as_deref(),
            width: Some(work.width),
            height: work.height,
            model_sha256: Some(model_sha256),
            options: &execute,
            expand_options: Some(&expand_options),
        },
    );
    stop_when_cancelled(cancel)?;
    let mut preparation = preparation.map_err(|(_, error)| {
        error["reason"]
            .as_str()
            .or_else(|| error["message"].as_str())
            .unwrap_or("execution preparation failed")
            .to_owned()
    })?;
    *files = std::mem::take(&mut preparation.dependencies);
    let origin = match (&preparation.failure, &preparation.expanded) {
        (Some(_), _) => None,
        (None, Some(browserless_expand::PreparedExpansion::Cached { .. })) => Some("cache"),
        (None, _) => Some("run"),
    };
    let ExecutedCard {
        model,
        images,
        failure,
        evidence,
    } = executed_card(preparation, &model_path, &work.asset_root, &expand_options)?;
    let failed = failure.as_deref();
    let verification = failed
        .is_none()
        .then(|| browserless_expand::executed_verification(&model))
        .flatten();
    let environment = &expand_options.values.environment;
    let mut response = json!({
        "status":"ok",
        "execution":{
            "status":if failed.is_some() { "execution-failed" } else { "executed" },
            "result":if failed.is_some() { "static" } else { "executed" },
            "reason":failed,
            "resourceLimit":failed.and_then(dui_render_browserless::budget::resource_limit_of),
            "verification":verification,
            "origin": origin,
            "mocked": model["mockValues"].as_array().is_some_and(|values| !values.is_empty()),
            "modelRevision":work.revision,
            "language":environment.language,
            "languageSource":environment.language_source,
            "evidence":evidence,
            "materializedImages":{
                "linked":images.linked,
                "copied":images.copied,
                "bytes":images.bytes,
            },
        },
    });
    response["model"] = model;
    Ok(response)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::source_inputs;
    use std::{fs, sync::atomic::AtomicUsize};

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

    #[test]
    fn immutable_jobs_share_the_exact_digest_until_the_model_changes() {
        let snapshot = ExecutionModel::new(Arc::new(test_model()));
        assert!(snapshot.digest.get().is_none());
        let expected = format!(
            "{:x}",
            Sha256::digest(serde_json::to_vec(snapshot.source()).expect("serialize"))
        );
        thread::scope(|scope| {
            let first = scope.spawn(|| snapshot.sha256().expect("first worker"));
            let second = snapshot.sha256().expect("second worker");
            assert_eq!(second, expected);
            assert!(std::ptr::eq(first.join().expect("joined"), second));
        });
        let mut changed = test_model();
        changed.components[0].name.push_str(" changed");
        let next = ExecutionModel::new(Arc::new(changed));
        assert!(next.digest.get().is_none());
        assert_ne!(next.sha256().expect("updated"), expected);
        assert_eq!(snapshot.sha256().expect("original"), expected);
    }

    #[test]
    fn unchanged_preparations_borrow_the_exact_input_tree() {
        let model = test_model();
        for enabled in [false, true] {
            let options = browserless_expand::ExecuteOptions {
                enabled,
                ..Default::default()
            };
            let preparation = browserless_expand::prepare_model(
                &model,
                &browserless_expand::PrepareModelRequest {
                    model_path: std::path::Path::new("unused"),
                    component: "root",
                    inputs: None,
                    state: Some("missing"),
                    width: None,
                    height: None,
                    model_sha256: None,
                    options: &options,
                    expand_options: None,
                },
            )
            .expect("prepare");
            assert_eq!(preparation.failure.is_some(), enabled);
            assert!(std::ptr::eq(preparation.model.as_ref(), &model));
        }
    }

    fn work(revision: u64, component: &str) -> ExecutionWork {
        ExecutionWork {
            background: false,
            archive_root: PathBuf::new(),
            asset_root: PathBuf::new(),
            model: ExecutionModel::new(Arc::new(test_model())),
            revision,
            source_edit_ns: 0,
            host_language: None,
            host_scrollbar: None,
            inputs_hash: None,
            component: component.to_owned(),
            screen: None,
            route: None,
            state: None,
            time: browserless_expand::ExecuteTimeSelection::default(),
            width: 390.0,
            height: Some(844.0),
        }
    }

    #[test]
    fn selected_state_is_required_before_any_execution() {
        let dir = tempfile::tempdir().expect("archive");
        let mut job = work(0, "root");
        job.archive_root = dir.path().to_owned();
        job.state = Some("unknown".into());
        let cancel = Arc::new(AtomicBool::new(false));
        let path = dir.path().join(source_inputs::ARCHIVE_FILE);
        for data in [
            None,
            Some(r#"{"states":{"default":{}}}"#),
            Some(r#"{"states":{"unknown":{"slots":2}}}"#),
        ] {
            if let Some(data) = data {
                fs::write(&path, data).expect("inputs");
            }
            job.inputs_hash = archive_inputs(&job).expect("read").1;
            let response = execute_work(&job, &cancel, &mut Hashes::new());
            assert_eq!(response["execution"]["result"], "static");
            assert_eq!(
                response["execution"]["reason"],
                "execution-input-missing: invalid or missing selected state"
            );
            assert!(response.get("model").is_none());
        }
        fs::write(&path, "{").expect("invalid");
        assert!(archive_inputs(&job).is_err());
        assert!(source_inputs::selected_values(None, Some("default")).is_ok());
        assert!(
            source_inputs::selected_values(
                Some(&json!({"states":{"signed":{}},"defaultState":"signed"})),
                Some("default")
            )
            .is_ok()
        );
    }

    #[test]
    fn job_identity_includes_language_and_hydrated_assets_and_checks_queue_races() {
        let dir = tempfile::tempdir().expect("archive");
        let mut job = work(0, "root");
        job.archive_root = dir.path().to_owned();
        let key = job_key(&job);
        job.host_language = Some("ko".into());
        assert_ne!(job_key(&job), key);
        let key = job_key(&job);
        job.host_scrollbar = crate::os_scrollbar::named("classic");
        assert_ne!(job_key(&job), key);
        fs::write(
            dir.path().join(source_inputs::ARCHIVE_FILE),
            r#"{"states":{"default":{}},"assets":{"a":{"file":"a.json"}}}"#,
        )
        .expect("inputs");
        let asset = dir.path().join("a.json");
        fs::write(&asset, "1").expect("first");
        job.inputs_hash = archive_inputs(&job).expect("read").1;
        let key = job_key(&job);
        fs::write(&asset, "{").expect("interrupted write");
        let broken = execute_work(&job, &Arc::new(AtomicBool::new(false)), &mut Hashes::new());
        assert_eq!(
            broken["execution"]["reason"],
            super::super::executed_card::CHANGED_INPUTS
        );
        fs::write(&asset, "2").expect("second");
        let response = execute_work(&job, &Arc::new(AtomicBool::new(false)), &mut Hashes::new());
        assert_eq!(
            response["execution"]["reason"],
            "execution-input-missing: archive changed while queued"
        );
        job.inputs_hash = archive_inputs(&job).expect("reread").1;
        assert_ne!(job_key(&job), key);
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
                ends_at: None,
                shown_state: None,
                departures: Vec::new(),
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
        alpha.model = ExecutionModel::new(Arc::new(shared_route_model()));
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
        let unrouted_response = execute_work(&unrouted, &cancel, &mut Hashes::new());
        let unrouted_reason = unrouted_response["execution"]["reason"]
            .as_str()
            .unwrap_or_default();
        assert!(
            unrouted_reason.contains("screen of 2 routes"),
            "component-only work must still fail closed: {unrouted_reason}"
        );

        let routed_response = execute_work(&alpha, &cancel, &mut Hashes::new());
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
        let service = ExecutionService::with_runner(Arc::new(move |_, cancel, _| {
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
        let service = ExecutionService::with_runner(Arc::new(|_, _, _| {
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
    fn changed_queued_inputs_do_not_poison_the_restored_state() {
        let attempts = Arc::new(AtomicBool::new(false));
        let service = ExecutionService::with_runner(Arc::new(move |work, _, _| {
            if attempts.swap(true, Ordering::SeqCst) {
                json!({"execution":{"status":"executed"}})
            } else {
                error_response(work, super::super::executed_card::CHANGED_INPUTS)
            }
        }));
        for _ in 0..2 {
            let before = service.completions().expect("clock");
            let next = service.request(work(3, "same"));
            assert_eq!(next["execution"]["status"], "pending");
            service.wait_for_result(before, std::time::Duration::from_secs(3));
        }
        assert_eq!(
            service.request(work(3, "same"))["execution"]["status"],
            "executed"
        );
    }

    #[test]
    fn a_cancelled_generation_invalidates_a_shared_picture_and_wakes_its_viewer() {
        let service = ExecutionService::with_runner(Arc::new(
            |_, _, _| json!({"execution":{"status":"executed"},"model":{"schemaVersion":1}}),
        ));
        let mut selected = work(3, "executed");
        selected.fix_inputs().expect("inputs");
        let before = service.completions().expect("clock");
        let _ = service.request_prepared(selected.clone());
        service.wait_for_result(before, std::time::Duration::from_secs(3));
        let picture = service.request_prepared(selected);
        assert_eq!(picture["execution"]["status"], "executed");
        assert!(service.current_picture(&picture));
        let completed = service.completions().expect("clock");
        service.cancel_stale();
        assert_ne!(service.completions(), Some(completed));
        assert!(!service.current_picture(&picture));
    }

    #[test]
    fn completed_jobs_revalidate_dependencies_even_with_unchanged_revision_and_mtime() {
        let dir = tempfile::tempdir().expect("cache");
        let path = dir.path().join("late.js");
        fs::write(&path, "Alpha").expect("first chunk");
        let stamp = path.metadata().expect("metadata").modified().expect("time");
        let file = path.canonicalize().expect("resolved chunk");
        let service = ExecutionService::with_runner(Arc::new(move |_, _, files| {
            let text = fs::read_to_string(&file).expect("chunk");
            files.insert(
                file.to_string_lossy().into_owned(),
                format!("{:x}", Sha256::digest(text.as_bytes())),
            );
            json!({"text":text})
        }));
        for expected in ["Alpha", "Bravo"] {
            fs::write(&path, expected).expect("replace");
            fs::File::options()
                .write(true)
                .open(&path)
                .expect("file")
                .set_modified(stamp)
                .expect("time");
            assert_eq!(
                service.request(work(3, "same"))["execution"]["status"],
                "pending"
            );
            for _ in 0..200 {
                let response = service.request(work(3, "same"));
                if response.get("text").is_some() {
                    assert_eq!(response["text"], expected);
                    break;
                }
                thread::sleep(std::time::Duration::from_millis(1));
            }
            assert_eq!(service.request(work(3, "same"))["text"], expected);
        }
    }

    #[test]
    fn selected_poll_promotes_one_queued_job_and_background_drains_without_polling() {
        use std::sync::mpsc;
        use std::time::Duration;
        let (events, started) = mpsc::channel();
        let (resume, wait) = mpsc::channel();
        let wait = Mutex::new(wait);
        let service = ExecutionService::with_runner(Arc::new(move |job, _, _| {
            events.send(job.component.clone()).expect("report start");
            if job.component == "first" {
                wait.lock()
                    .expect("gate")
                    .recv_timeout(Duration::from_secs(5))
                    .expect("release");
            }
            json!({"status":"ok"})
        }));
        let background = |name| ExecutionWork {
            background: true,
            ..work(0, name)
        };
        let next = || {
            started
                .recv_timeout(Duration::from_secs(2))
                .expect("job started")
        };
        service.request(background("first"));
        assert_eq!(next(), "first");
        service.request(background("second"));
        service.request(background("third"));
        {
            let state = service.inner.state.lock().expect("state");
            assert_eq!(state.running, 1);
            assert_eq!(state.queued.len(), 2);
        }
        assert_eq!(job_key(&work(0, "third")), job_key(&background("third")));
        service.request(work(0, "third"));
        assert_eq!(next(), "third");
        service.request(work(0, "third"));
        service.request(work(0, "first"));
        {
            let state = service.inner.state.lock().expect("state");
            assert_eq!(state.jobs.len(), 3);
            assert_eq!(state.queued.len(), 1);
            assert!(state.background_running);
        }
        resume.send(()).expect("release first");
        assert_eq!(next(), "second");
    }

    #[test]
    fn at_most_two_jobs_run_in_parallel() {
        let running = Arc::new(AtomicUsize::new(0));
        let maximum = Arc::new(AtomicUsize::new(0));
        let running_runner = Arc::clone(&running);
        let maximum_runner = Arc::clone(&maximum);
        let service = ExecutionService::with_runner(Arc::new(move |_, _, _| {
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
