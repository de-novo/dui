//! Port traits and boundary contracts for `dui` (`TypeOracle`, `Host`, `Renderer`,
//! `SurfaceAdapter` / `SurfaceRegistry`, and `AppStore`).
//!
//! `dui-ports` depends only on `dui-core` and holds zero concrete adapter implementations.

#![deny(clippy::wildcard_enum_match_arm)]

use dui_core::{
    model::{
        BlobId, CacheInputs, CellId, Comment, EdgeId, ProjectId, RunId, ScreenId, StateId, Width,
    },
    storage::{
        ArtifactStore, CacheRepository, CommentRepository, RunRepository, StoreResult,
        WorkspaceRepository,
    },
    surface::{SurfaceDescriptor, UnrenderableReason, resolve_surface_id},
};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    fs,
    net::IpAddr,
    path::{Path, PathBuf},
    sync::{Arc, atomic::AtomicBool},
    time::Duration,
};

/// What a page asks for while it runs, and what the selected state says about it.
/// Every runtime reads the rules from here, so two runtimes cannot disagree.
pub use dui_core::page_requests;

mod follow;
pub use follow::{
    FOLLOW_PATIENCE, FOLLOW_QUIET, FollowQueue, FollowRevision, OpenLayout, OutdatedSizes, Words,
};

pub type Reply = Result<Value, (u8, Value)>;

pub fn failure(code: u8, reason: &str) -> (u8, Value) {
    (code, json!({ "status": "error", "reason": reason }))
}

/// Health evidence for a long-lived compiler type service. `memory_bytes` is the
/// service tree's best-effort resident memory; callers compare it with the cap they
/// configured and stop using the service when the cap or health check fails.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TypeOracleHealth {
    pub ok: bool,
    pub memory_bytes: u64,
    pub compiler: Option<String>,
    pub capabilities: Vec<String>,
}

/// A single syntactic diagnostic reported by the official compiler.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CompilerDiagnostic {
    pub line: u32,
    pub column: u32,
    pub start: u32,
    pub end: u32,
    pub message: String,
}

/// A UTF-8 byte range in source text corresponding to a compiler AST node.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CompilerTextRange {
    pub start: u32,
    pub end: u32,
    pub kind: String,
}

/// Official compiler module resolution outcome for one import/export/type-query specifier.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CompilerModuleResolution {
    File {
        path: PathBuf,
        is_declaration: bool,
        is_external_library: bool,
    },
    Ambient,
    Unresolved {
        matches_paths: bool,
    },
}

/// Request for compiler syntax verification, type-only region lookup, and module resolution.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CompilerFileRequest {
    pub file: PathBuf,
    pub error_ranges: Vec<(u32, u32)>,
}

/// Official-compiler resolution of a module's default export. `Missing` means the
/// compiler proves there is no such export; `Unresolved` carries the compiler-visible reason
/// family without asking the caller to guess.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CompilerDefaultExport {
    Resolved {
        path: PathBuf,
        name: String,
        kind: String,
    },
    Missing,
    Unresolved {
        reason: String,
    },
}

/// Official compiler resolution of a JSX tag's symbol to an external module export.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CompilerExternalSymbol {
    pub module: String,
    pub symbol: String,
}

/// Compiler-verified syntax and module-resolution facts for one source file.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CompilerFileFacts {
    /// Project-relative source file for program-wide inspection results. Single-file
    /// inspection requests already carry their path in the request, so this is optional.
    pub file: Option<PathBuf>,
    pub session_reads: Vec<dui_core::source_model::SessionRead>,
    pub session_writes: Vec<dui_core::source_model::SessionWrite>,
    pub fetch_reads: Vec<dui_core::source_model::FetchRead>,
    pub in_program: bool,
    pub syntax_ok: bool,
    pub syntax_errors: Vec<CompilerDiagnostic>,
    pub type_only_regions: Vec<CompilerTextRange>,
    pub resolutions: BTreeMap<String, CompilerModuleResolution>,
    /// Present only when the installed compiler exposes export-alias inspection.
    pub default_export: Option<CompilerDefaultExport>,
    /// UTF-8 start byte offset of a non-intrinsic JSX tag name mapped to its external export.
    pub jsx_symbols: BTreeMap<u32, CompilerExternalSymbol>,
}

/// A batched compiler-type query session. Implementations live in concrete adapters;
/// callers treat every error as unavailable type evidence and keep syntax facts.
pub trait TypeOracleSession: Send {
    /// Start compiler work whose result is needed by a later query. This is a latency
    /// hint only: it never changes query answers, and the default implementation is a no-op.
    fn warm_types(
        &mut self,
        changed_files: &[PathBuf],
        invalidate_all: bool,
    ) -> Result<(), String> {
        let _ = (changed_files, invalidate_all);
        Ok(())
    }

    fn query_types(
        &mut self,
        queries: &[Value],
        changed_files: &[PathBuf],
        invalidate_all: bool,
    ) -> Result<Value, String>;

    /// Inspect files through the official compiler for module resolution, syntactic validity,
    /// and enclosing type-only AST spans covering any syntax-tree error ranges.
    fn inspect_files(
        &mut self,
        requests: &[CompilerFileRequest],
        changed_files: &[PathBuf],
        invalidate_all: bool,
    ) -> Result<Vec<CompilerFileFacts>, String> {
        let _ = (requests, changed_files, invalidate_all);
        Ok(Vec::new())
    }

    /// Inspect every TypeScript source file included in the official compiler program
    /// opened from this session's tsconfig. Implementations must not parse non-TypeScript
    /// component markup or substitute ambient declarations; the compiler program resolves
    /// both. Facts carry their project-relative `file` because there is no request row to
    /// correlate them with.
    fn inspect_program_files(
        &mut self,
        changed_files: &[PathBuf],
        invalidate_all: bool,
    ) -> Result<Vec<CompilerFileFacts>, String> {
        let _ = (changed_files, invalidate_all);
        Ok(Vec::new())
    }

    fn health(&mut self) -> Result<TypeOracleHealth, String>;
}

pub trait TypeOracle {
    fn facts(&self, project: &Path, spec: &Path) -> Reply;

    /// Start a compiler semantic-overlay session. The default is no semantic overlay.
    /// A caller that needs one-shot behavior drops the returned session immediately
    /// after its batch; only interactive shells keep it alive.
    fn type_service(
        &self,
        project: &Path,
        tsconfig: &Path,
        memory_cap_bytes: u64,
        timeout: Duration,
    ) -> Result<Option<Box<dyn TypeOracleSession>>, String> {
        let _ = (project, tsconfig, memory_cap_bytes, timeout);
        Ok(None)
    }
}

pub struct CaptureBatchJob<'a> {
    pub spec: &'a Value,
    pub input: &'a Value,
    pub width: u32,
    pub image: &'a Path,
}

/// A saved HTML snapshot to render back at `width` and compare with the PNG of the same width
/// (docs/en/web-viewer.md#html-cards).
pub struct RenderBackJob<'a> {
    pub html: &'a Path,
    pub width: u32,
    pub png: &'a Path,
}

/// The time zone of an executed page. The report of a run names the one that it had.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum TimeZone {
    /// The same result on every computer.
    #[default]
    Utc,
    /// That of this computer, which a server on it and the browser of its user have as well.
    Computer,
    /// The one that an earlier run recorded.
    Recorded(String),
}

/// Input contract for one explicit browserless client-JavaScript execution. The artifact
/// root is a read-only build-artifact view; all mutable worker files live outside it.
#[derive(Clone, Debug)]
pub struct BrowserlessExecutionJob {
    pub artifact_root: PathBuf,
    pub html: PathBuf,
    pub module: Option<String>,
    pub project_root: Option<PathBuf>,
    pub base_url: String,
    pub width: u32,
    pub height: u32,
    pub state: Value,
    pub bootstrap_js: Option<PathBuf>,
    pub measurement_feedback: Option<PathBuf>,
    /// Optional global object serialized as execution evidence for discovery probes.
    pub probe_global: Option<String>,
    pub document_scripts: bool,
    /// Execute same-origin classic scripts referenced by the built HTML shell.
    /// This is evidence from the emitted document, not a synthesized bootstrap.
    pub shell_classic_scripts: bool,
    /// The page and its resources come from the running local server at the origin of
    /// `base_url`; `artifact_root` is a scratch folder that keeps what the server answered.
    pub served: bool,
    /// The address of that server. `base_url` can name it `localhost`, which has two.
    pub served_address: Option<IpAddr>,
    /// The zone in which the page reads its local days and times.
    pub time_zone: TimeZone,
    /// The time at which the clock of the page stands, in milliseconds since 1970, as an earlier
    /// run recorded it. Without one, the page of a running server has the time of the answer that
    /// brought its document, and a build has the same time everywhere.
    pub fixed_now: Option<i64>,
    /// CPU-time work budget of the worker process tree; for a followed page, of its opening and
    /// again of what it does after each word of the server. The wall clock bounds only a worker
    /// that stops progressing, at a fixed multiple of this budget, so machine load does not
    /// change whether an execution completes.
    pub timeout: Duration,
    /// The wall-clock limit when it is not that fixed multiple. A small budget needs one: on a
    /// loaded machine a busy worker may wait for the processor longer than a few budgets.
    pub wall_backstop: Option<Duration>,
    /// Deterministic memory contract enforced inside the worker: live V8 heap bytes plus
    /// external bytes at fixed checkpoints. Garbage is collected before a checkpoint fails.
    /// The host also applies a larger RSS safety cap; RSS is not part of the deterministic
    /// execution verdict.
    pub memory_cap_bytes: u64,
    pub output_size_cap_bytes: u64,
    /// Where a followed page leaves the errors that it opened with. The page that is opened after
    /// it reads there which of its own are not new.
    pub opened_with: Option<PathBuf>,
    /// Set by a caller that needs stale work stopped rather than merely ignored.
    pub cancellation: Option<Arc<AtomicBool>>,
}

/// Raw execution evidence produced by the probe. Callers decide whether and how the
/// untrusted tree enters their model; the probe itself never edits provenance status.
#[derive(Clone, Debug)]
pub struct BrowserlessExecutionOutput {
    pub output: Value,
    pub stderr: String,
}

/// What a followed document came to after a change of the server.
#[derive(Clone, Debug)]
pub enum FollowStep {
    /// The server said something, which the page takes in now.
    Heard(Words),
    /// A connection of the page to the server is open. What the server said before is lost.
    Listens(FollowRevision),
    /// The page took the change and is at rest again.
    Settled(BrowserlessExecutionOutput, FollowRevision),
    /// The server said something that changed nothing in the page. `loaded` when the page asked for
    /// a file over it: a page that opens now can come to something else.
    Unchanged {
        revision: FollowRevision,
        loaded: bool,
    },
    /// The server says over the page why it cannot show the source.
    Broken {
        reason: String,
        revision: FollowRevision,
    },
    /// The page computed for longer than its work budget and was ended. `output` names what it
    /// had loaded.
    Stuck { reason: String, output: Value },
    /// The page computes for long already after a word of the server and takes in nothing more
    /// until `over` is set. `output` names what it had loaded.
    Computing {
        output: Value,
        over: Arc<AtomicBool>,
    },
    /// Nothing came for [`FOLLOW_QUIET`]. This comes once, until there is something else.
    Quiet,
}

/// Why a followed document ended.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FollowEnd {
    /// The caller has enough.
    Stopped,
    /// The page asked for a full reload: this document cannot take the change.
    Reload,
    /// The document is still right, but its old modules fill the memory: open a fresh one.
    Renewed,
    /// The worker ended by itself.
    Closed,
    /// The page did not come to rest within its work budget.
    Stuck,
}

/// Input contract for one explicit in-process server render of built output. The build
/// output closure is read-only to the worker; mutable worker files live in its temporary
/// directory. `state` carries declared request inputs and their provenance.
#[derive(Clone, Debug)]
pub struct BrowserlessServerRenderJob {
    pub build_output_root: PathBuf,
    pub server_entry: PathBuf,
    pub request_url: String,
    pub state: Value,
    /// CPU-time work budget, as for [`BrowserlessExecutionJob::timeout`].
    pub timeout: Duration,
    /// Deterministic memory contract enforced inside the server worker: live V8 heap bytes
    /// plus external bytes after forced garbage collection at fixed checkpoints. The host
    /// also applies a larger RSS safety cap.
    pub memory_cap_bytes: u64,
    pub output_size_cap_bytes: u64,
    pub cancellation: Option<Arc<AtomicBool>>,
}

/// Raw server-render evidence. The caller decides whether route and status evidence is
/// sufficient to accept the HTML document.
#[derive(Clone, Debug)]
pub struct BrowserlessServerRenderOutput {
    pub output: Value,
    pub stderr: String,
}

impl Default for BrowserlessExecutionJob {
    fn default() -> Self {
        Self {
            artifact_root: PathBuf::new(),
            html: PathBuf::new(),
            module: None,
            project_root: None,
            base_url: "https://dui.local/".into(),
            width: 1440,
            height: 920,
            state: Value::Null,
            bootstrap_js: None,
            measurement_feedback: None,
            probe_global: None,
            document_scripts: false,
            shell_classic_scripts: false,
            served: false,
            served_address: None,
            time_zone: TimeZone::Utc,
            fixed_now: None,
            timeout: Duration::from_secs(10),
            wall_backstop: None,
            memory_cap_bytes: 384 * 1024 * 1024,
            output_size_cap_bytes: 64 * 1024 * 1024,
            opened_with: None,
            cancellation: None,
        }
    }
}

/// Measure a bounded document at a rectangle read or observer delivery. Return proven box
/// metrics for synchronous reads and resize dimensions for registered targets.
pub type ResizeMeasurement<'a> = dyn FnMut(&Value) -> Option<Value> + 'a;

pub trait Renderer {
    /// Whether `capture` is a lightweight planning visit that starts no browser, dev server,
    /// emulator, simulator, or other heavy renderer. Only such a renderer may be called when
    /// the manifest has `"capture": false` (AGENTS.md#never).
    fn plans_without_heavy_runtime(&self) -> bool {
        false
    }

    /// Execute a built client module graph without a browser. Renderers that cannot
    /// probe runtime DOMs reject the job; the default keeps this capability explicit.
    fn execute_browserless(
        &mut self,
        job: &BrowserlessExecutionJob,
    ) -> Result<BrowserlessExecutionOutput, Box<dyn std::error::Error>> {
        let _ = job;
        Err("this renderer does not execute browserless client JavaScript".into())
    }

    /// A client runtime may request live geometry during bounded replay.
    /// Other runtimes keep their existing execution.
    fn execute_browserless_with_resize(
        &mut self,
        job: &BrowserlessExecutionJob,
        _measure: Option<&mut ResizeMeasurement<'_>>,
    ) -> Result<BrowserlessExecutionOutput, Box<dyn std::error::Error>> {
        self.execute_browserless(job)
    }

    /// Keep the served document of `job` open: `take` gets its settled result, and then a new
    /// step after each change that the server sent. While `take` works, changes gather and only
    /// the last one is given. Ends when `take` answers false or the page asks for a full reload.
    /// `layout` answers what the page measures after it opened, on a thread of its own, so a
    /// picture that `take` draws holds no script up. Without it those reads stay unknown.
    fn follow_browserless(
        &mut self,
        job: &BrowserlessExecutionJob,
        layout: Option<&mut dyn OpenLayout>,
        take: &mut dyn FnMut(FollowStep) -> bool,
    ) -> Result<FollowEnd, Box<dyn std::error::Error>> {
        let _ = (job, layout, take);
        Err("this renderer does not follow a served document".into())
    }

    /// Invoke a built server request handler in process without a browser, server process,
    /// listening socket, or network. Renderers that cannot confine that work reject it.
    fn render_browserless_server(
        &mut self,
        job: &BrowserlessServerRenderJob,
    ) -> Result<BrowserlessServerRenderOutput, Box<dyn std::error::Error>> {
        let _ = job;
        Err("this renderer does not execute browserless server output".into())
    }

    fn capture(
        &mut self,
        spec: &Value,
        input: &Value,
        width: u32,
        image: &Path,
    ) -> Result<Value, Box<dyn std::error::Error>>;

    fn capture_batch(&mut self, jobs: &[CaptureBatchJob<'_>]) -> Vec<Result<Value, String>> {
        jobs.iter()
            .map(|job| {
                self.capture(job.spec, job.input, job.width, job.image)
                    .map_err(|e| e.to_string())
            })
            .collect()
    }

    /// The share of pixels that differ between each snapshot rendered back and its PNG. A
    /// renderer that cannot render HTML reports that for every job.
    fn render_back_batch(&mut self, jobs: &[RenderBackJob<'_>]) -> Vec<Result<f64, String>> {
        jobs.iter()
            .map(|_| Err("this renderer does not render HTML snapshots".into()))
            .collect()
    }
}

pub trait Host {
    type Session;
    fn start(
        &self,
        project: &Path,
        manifest: &Path,
        facts: &Value,
    ) -> Result<Self::Session, (u8, Value)>;
}

/// Level 1 universal oracle requiring no compiler toolchain.
pub struct NoopOracle;

impl TypeOracle for NoopOracle {
    fn facts(&self, _project: &Path, spec: &Path) -> Reply {
        let bytes = fs::read(spec).map_err(|e| failure(2, &e.to_string()))?;
        let manifest: Value =
            serde_json::from_slice(&bytes).map_err(|e| failure(2, &e.to_string()))?;
        let path = manifest.get("path").and_then(Value::as_str).unwrap_or("/");
        Ok(json!({
            "status": "ok",
            "tier": "universal",
            "compiler": "none",
            "path": path,
            "diagnostics": [],
            "facts": [],
            "autoMocks": {},
            "files": []
        }))
    }
}

pub trait SurfaceAdapter {
    fn descriptor(&self) -> SurfaceDescriptor;
    fn oracle(&self) -> &dyn TypeOracle {
        &NoopOracle
    }
    fn check_env(&self) -> Result<(), UnrenderableReason> {
        Ok(())
    }
    fn run(&self, project: &Path, spec: &Path, out: &Path, force: bool) -> Reply;
}

pub fn unrenderable_reply(surface_id: &str, reason: &UnrenderableReason) -> Value {
    json!({
        "status": "unrenderable",
        "surface": surface_id,
        "reason": reason.code,
        "detail": reason.detail,
        "verified": 0,
        "attempted": 0
    })
}

pub struct SurfaceRegistry {
    adapters: Vec<Box<dyn SurfaceAdapter>>,
}

impl Default for SurfaceRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl SurfaceRegistry {
    pub fn new() -> Self {
        Self {
            adapters: Vec::new(),
        }
    }

    pub fn register(&mut self, adapter: Box<dyn SurfaceAdapter>) {
        self.adapters.push(adapter);
    }

    pub fn descriptors(&self) -> Vec<SurfaceDescriptor> {
        self.adapters.iter().map(|a| a.descriptor()).collect()
    }

    pub fn find(&self, surface_id: &str) -> Option<&dyn SurfaceAdapter> {
        self.adapters
            .iter()
            .find(|a| a.descriptor().id == surface_id)
            .map(Box::as_ref)
    }

    /// Select and check the adapter before executing it. Shells may customize
    /// the missing-registration diagnostic and persist preflight failures
    /// without treating later adapter errors as failed environment checks.
    pub fn prepare_run(
        &self,
        spec: &Path,
        unregistered: impl FnOnce(&str) -> UnrenderableReason,
    ) -> Result<&dyn SurfaceAdapter, (u8, Value)> {
        let manifest: Value = match fs::read(spec)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
        {
            Some(v) => v,
            None => Value::Null,
        };
        let surface_id = resolve_surface_id(&manifest);
        let Some(adapter) = self.find(surface_id) else {
            let reason = unregistered(surface_id);
            return Err((5, unrenderable_reply(surface_id, &reason)));
        };
        // A map without capture needs no renderer environment at all: the analysis pipeline
        // plans cells as not-rendered instead of falling back to a browser, dev server or device.
        let plan_only = manifest["capture"] == false;
        if !plan_only && let Err(reason) = adapter.check_env() {
            return Err((5, unrenderable_reply(surface_id, &reason)));
        }
        Ok(adapter)
    }

    pub fn dispatch(&self, project: &Path, spec: &Path, out: &Path, force: bool) -> Reply {
        let adapter = self.prepare_run(spec, |surface_id| {
            UnrenderableReason::new(
                "unsupported-surface",
                format!("no surface adapter registered for `{surface_id}`"),
            )
        })?;
        adapter.run(project, spec, out, force)
    }
}

/// Application-level storage port extending the five `dui-core::storage` repositories with
/// run-archive import and blob-materialization operations needed by `dui-app` use cases.
pub trait AppStore:
    WorkspaceRepository + RunRepository + ArtifactStore + CacheRepository + CommentRepository
{
    fn blob_path(&self, id: &BlobId) -> PathBuf;
    fn link_or_copy_blob(&self, id: &BlobId, target: &Path) -> StoreResult<()>;
    fn find_previous_cache_inputs(
        &self,
        state_id: &StateId,
        width: Width,
        locale: Option<&str>,
    ) -> StoreResult<Option<CacheInputs>>;
    fn import_run_dir(&mut self, run_dir: &Path) -> StoreResult<bool>;
    fn ensure_screen_record(&self, screen_id: &ScreenId, path: &str) -> StoreResult<()>;
    fn ensure_edge_record(
        &self,
        edge_id: &EdgeId,
        run_id: &RunId,
        from_screen_id: &ScreenId,
        to_screen_id: &ScreenId,
    ) -> StoreResult<()>;
    fn find_cell_id(
        &self,
        run_id: &RunId,
        path: &str,
        state: Option<&str>,
        width: u32,
    ) -> StoreResult<Option<CellId>>;
    fn describe_comment_target(&self, comment: &Comment) -> Value;
    fn list_comments_by_project(&self, project_id: &ProjectId) -> StoreResult<Vec<Comment>>;
    fn list_all_comments(&self) -> StoreResult<Vec<Comment>>;
}
