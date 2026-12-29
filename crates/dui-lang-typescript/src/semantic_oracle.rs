//! Official TypeScript 7 semantic-overlay oracle.
//!
//! Rust plans queries and converts checker observations into source facts. Every type answer is
//! produced by the target project's installed `typescript` 7.x package through the
//! `sync`/`ast` subpath declared by that package (`unstable/sync` and `unstable/ast`
//! on 7.0); unsupported or failing installations produce no evidence.
mod binding;
mod browser;
mod fetch;
mod flow;
mod inspect;
mod jsx;
mod memory;
mod project;
mod protocol;
mod queries;
mod regions;
mod resolutions;
mod shapes;
mod source;

use dui_ports::{
    CompilerExternalSymbol, CompilerFileFacts, CompilerFileRequest, Reply, TypeOracle,
    TypeOracleHealth, TypeOracleSession, failure,
};
use protocol::Operation;
use serde_json::{Value, json};
use std::{
    io::{BufRead, BufReader, Write},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::mpsc::{self, Receiver},
    thread,
    time::{Duration, Instant},
};

const SERVICE_SOURCE: &str = include_str!("../../../adapters/typescript/semantic-service.mts");
/// The modules the service imports from its own folder.
const SERVICE_MODULES: &[(&str, &str)] = &[(
    "inspect.mts",
    include_str!("../../../adapters/typescript/semantic/inspect.mts"),
)];

/// Concrete TypeScript oracle. `facts` is the legacy scan operation implemented by the
/// CLI's capture extractor; this adapter implements the semantic-overlay session port.
pub struct TypeScriptSemanticOracle;

/// Detailed startup evidence for callers that must report why compiler facts are absent.
pub struct TypeScriptSemanticServiceStart {
    /// Compiler discovery and capability evidence, when the host reported it.
    pub startup: Option<Value>,
    pub service: Option<Box<dyn TypeOracleSession>>,
    pub unavailable_reason: Option<String>,
}

impl TypeScriptSemanticOracle {
    pub fn type_service_detailed(
        &self,
        project: &Path,
        tsconfig: &Path,
        memory_cap_bytes: u64,
        timeout: Duration,
    ) -> Result<TypeScriptSemanticServiceStart, String> {
        TypeScriptSemanticSession::start_detailed(project, tsconfig, memory_cap_bytes, timeout).map(
            |start| TypeScriptSemanticServiceStart {
                startup: start.startup,
                service: start
                    .service
                    .map(|service| Box::new(service) as Box<dyn TypeOracleSession>),
                unavailable_reason: start.unavailable_reason,
            },
        )
    }
}

impl TypeOracle for TypeScriptSemanticOracle {
    fn facts(&self, _project: &Path, _spec: &Path) -> Reply {
        Err(failure(
            4,
            "TypeScript semantic overlay does not produce scan facts",
        ))
    }

    fn type_service(
        &self,
        project: &Path,
        tsconfig: &Path,
        memory_cap_bytes: u64,
        timeout: Duration,
    ) -> Result<Option<Box<dyn TypeOracleSession>>, String> {
        TypeScriptSemanticSession::start(project, tsconfig, memory_cap_bytes, timeout)
            .map(|service| service.map(|service| Box::new(service) as Box<dyn TypeOracleSession>))
    }
}

struct TypeScriptSemanticSession {
    root: PathBuf,
    project: project::Project,
    samples: memory::Samples,
    enums: Value,
    parts: Value,
    sampled: Option<Instant>,
    deadline: Option<Instant>,
    startup: Value,
    child: Option<Child>,
    stdin: Box<dyn Write + Send>,
    responses: Receiver<std::io::Result<String>>,
    next_id: u64,
    timeout: Duration,
    memory_cap_bytes: u64,
    failed: bool,
    last_error: Option<String>,
    _temp: tempfile::TempDir,
}

struct SemanticSessionStart {
    startup: Option<Value>,
    service: Option<TypeScriptSemanticSession>,
    unavailable_reason: Option<String>,
}

impl SemanticSessionStart {
    fn ready(service: TypeScriptSemanticSession) -> Self {
        Self {
            startup: Some(service.startup.clone()),
            service: Some(service),
            unavailable_reason: None,
        }
    }

    fn unavailable(reason: String) -> Self {
        Self {
            startup: None,
            service: None,
            unavailable_reason: Some(reason),
        }
    }
}

fn compiler_go_memory_limit(memory_cap_bytes: u64) -> Option<String> {
    if std::env::var_os("GOMEMLIMIT").is_some() || memory_cap_bytes >= (u64::MAX / 2) {
        return None;
    }
    let target_mib = (memory_cap_bytes.saturating_mul(5) / 8) / (1024 * 1024);
    Some(format!("{}MiB", target_mib.max(64)))
}

/// Writes the service script and the modules it imports to a folder of their own.
fn write_service() -> std::io::Result<(tempfile::TempDir, PathBuf)> {
    let temp = tempfile::tempdir()?;
    let adapter_dir = temp.path().join("typescript");
    let modules = adapter_dir.join("semantic");
    std::fs::create_dir_all(&modules)?;
    for (name, text) in SERVICE_MODULES {
        std::fs::write(modules.join(name), text)?;
    }
    let script = adapter_dir.join("semantic-service.mts");
    std::fs::write(&script, SERVICE_SOURCE)?;
    Ok((temp, script))
}

fn read_lines(stdout: std::process::ChildStdout) -> Receiver<std::io::Result<String>> {
    let (sender, responses) = mpsc::channel();
    thread::spawn(move || {
        for line in BufReader::new(stdout).lines() {
            if sender.send(line).is_err() {
                break;
            }
        }
    });
    responses
}

impl TypeScriptSemanticSession {
    fn start(
        project: &Path,
        tsconfig: &Path,
        memory_cap_bytes: u64,
        timeout: Duration,
    ) -> Result<Option<Self>, String> {
        Self::start_detailed(project, tsconfig, memory_cap_bytes, timeout)
            .map(|start| start.service)
    }

    fn start_detailed(
        project: &Path,
        tsconfig: &Path,
        memory_cap_bytes: u64,
        timeout: Duration,
    ) -> Result<SemanticSessionStart, String> {
        if !project.is_dir() {
            return Ok(SemanticSessionStart::unavailable(format!(
                "project directory {} does not exist",
                project.display()
            )));
        }
        let tsconfig = if tsconfig.is_absolute() {
            tsconfig.to_path_buf()
        } else {
            project.join(tsconfig)
        };
        if !tsconfig.is_file() {
            return Ok(SemanticSessionStart::unavailable(format!(
                "tsconfig {} does not exist",
                tsconfig.display()
            )));
        }
        let root = std::path::absolute(project).map_err(|error| error.to_string())?;
        let config = std::path::absolute(tsconfig).map_err(|error| error.to_string())?;
        let (temp, script) = write_service().map_err(|error| error.to_string())?;
        let discovery = crate::discovery::discover_typescript_compiler(&root, Default::default())
            .map_err(|e| format!("cannot resolve TypeScript compiler: {e}"))?;
        let compiler = crate::discovery::loader(&discovery);
        let setup = temp.path().join("setup.json");
        let text = json!({
            "root":root.to_string_lossy(),"tsconfig":config.to_string_lossy(),"compiler":compiler,"methods":protocol::descriptors(),
        });
        std::fs::write(&setup, text.to_string()).map_err(|e| e.to_string())?;
        let mut command = Command::new("node");
        command
            .arg(script)
            .arg(setup)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        if let Some(limit) = compiler_go_memory_limit(memory_cap_bytes) {
            command.env("GOMEMLIMIT", limit);
        }
        let mut child = match command.spawn() {
            Ok(child) => child,
            Err(error) => {
                return Ok(SemanticSessionStart::unavailable(format!(
                    "compiler service process did not start: {error}"
                )));
            }
        };
        let (stdin, stdout) = match (child.stdin.take(), child.stdout.take()) {
            (Some(stdin), Some(stdout)) => (stdin, stdout),
            (stdin, _) => {
                let _ = child.kill();
                let _ = child.wait();
                let missing = if stdin.is_none() { "stdin" } else { "stdout" };
                return Err(format!("compiler service {missing} unavailable"));
            }
        };
        Ok(Self {
            root,
            project: Default::default(),
            samples: memory::Samples::default(),
            enums: Value::Null,
            parts: protocol::parts(&compiler),
            sampled: None,
            deadline: None,
            startup: json!({
                "compiler": discovery["compiler"]["version"],
                "compilerProvenance": discovery["compilerProvenance"],
                "compilerDiscovery": crate::discovery::evidence(&discovery,true),
            }),
            child: Some(child),
            stdin: Box::new(stdin),
            responses: read_lines(stdout),
            next_id: 0,
            timeout,
            memory_cap_bytes,
            failed: false,
            last_error: None,
            _temp: temp,
        }
        .await_ready())
    }

    fn await_ready(mut self) -> SemanticSessionStart {
        let unavailable = match self.receive_startup().and_then(|()| {
            self.begin_warmup()
                .map_err(|error| format!("compiler service warmup failed: {error}"))
        }) {
            Ok(()) => return SemanticSessionStart::ready(self),
            Err(reason) => reason,
        };
        self.stop();
        if self.startup.is_object() {
            self.startup["status"] = "unavailable".into();
            self.startup["reason"] = unavailable.clone().into();
        }
        SemanticSessionStart {
            startup: (!self.startup.is_null()).then(|| self.startup.take()),
            ..SemanticSessionStart::unavailable(unavailable)
        }
    }

    /// Open the compiler project while callers continue their syntax-path work. The empty
    /// batch is a valid service query; its response is discarded by the first blocking
    /// request, which preserves request order without making startup wait for project open.
    fn begin_warmup(&mut self) -> Result<(), String> {
        self.write_request(json!({
            "op": "query",
            "queries": [],
            "refresh": null,
        }))
        .map(|_| ())
    }

    fn receive_startup(&mut self) -> Result<(), String> {
        let deadline = Instant::now() + self.timeout;
        let line = self
            .responses
            .recv_timeout(self.timeout)
            .map_err(|_| "compiler service startup timed out".to_owned())?
            .map_err(|error| error.to_string())?;
        let mut facts: Value = serde_json::from_str(&line).map_err(|error| error.to_string())?;
        if let Some(evidence) = self.startup.as_object() {
            let frame = facts.as_object_mut().ok_or("invalid compiler probe")?;
            frame.extend(evidence.clone());
        }
        if let (Some(probe), Some(parts)) = (facts["probe"].as_object_mut(), self.parts.as_object())
        {
            probe.extend(parts.clone());
        }
        self.project.snapshots = protocol::has_snapshots(&facts);
        self.startup = protocol::startup(facts)?;
        self.enums = self
            .startup
            .as_object_mut()
            .expect("validated startup")
            .remove("enums")
            .unwrap_or_default();
        if let Some(reason) = self.startup["reason"].as_str() {
            return Err(reason.to_owned());
        }
        let calls = protocol::calls(self.project.snapshots);
        self.send(&json!({"op":"start","id":0,"sample":true,"calls":calls}))?;
        let mut raw = self.receive_response(0, deadline)?;
        if let Some(error) = raw["error"].as_str() {
            return Err(format!("compiler service did not start: {error}"));
        }
        if !raw["rss"].is_u64() {
            return Err("compiler service did not report ready".into());
        }
        self.startup["memoryBytes"] = raw["memoryBytes"].take();
        self.sampled = Some(Instant::now());
        Ok(())
    }

    fn stop(&mut self) {
        self.failed = true;
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }

    fn fail(&mut self, reason: String) -> String {
        if self.last_error.is_none() {
            self.last_error = Some(reason.clone());
        }
        self.stop();
        reason
    }

    fn receive_response(&mut self, id: u64, deadline: Instant) -> Result<Value, String> {
        let timeout = if id == 0 {
            "compiler service startup timed out"
        } else {
            "compiler service query timed out"
        };
        loop {
            let Some(remaining) = deadline.checked_duration_since(Instant::now()) else {
                return Err(self.fail(timeout.into()));
            };
            let line = match self.responses.recv_timeout(remaining) {
                Ok(Ok(line)) => line,
                Ok(Err(error)) => {
                    return Err(self.fail(error.to_string()));
                }
                Err(_) => {
                    return Err(self.fail(timeout.into()));
                }
            };
            let mut value: Value = match serde_json::from_str(&line) {
                Ok(value) => value,
                Err(_) => continue,
            };
            // Consume warmup samples even when a later request is waiting.
            if value["rss"].is_u64() || value["id"] == id {
                self.samples
                    .observe(self.child.as_ref().map(Child::id), &mut value, deadline);
            }
            if Instant::now() >= deadline {
                return Err(self.fail(timeout.into()));
            }
            if value.get("id").and_then(Value::as_u64) == Some(id) {
                return Ok(value);
            }
        }
    }

    fn write_request(&mut self, request: Value) -> Result<(u64, Operation, Vec<String>), String> {
        if self.failed {
            return Err(self
                .last_error
                .clone()
                .unwrap_or_else(|| "compiler service is unavailable".into()));
        }
        let op = Operation::parse(&request)?;
        // Subcalls share their batch ID and never consume queued warmup replies.
        if matches!(op, Operation::Open | Operation::Health) {
            self.next_id += 1;
        }
        let sample = op == Operation::Health
            || (op != Operation::Call
                && self
                    .sampled
                    .is_none_or(|t| t.elapsed() >= Duration::from_millis(500)));
        if sample {
            self.sampled = Some(Instant::now());
        }
        let mut command = op.command(request, self.next_id, sample);
        let paths = if op == Operation::Open {
            self.project.prepare(&mut command)
        } else {
            Vec::new()
        };
        self.send(&command)?;
        Ok((self.next_id, op, paths))
    }

    fn send(&mut self, request: &Value) -> Result<(), String> {
        let mut line = serde_json::to_vec(request).map_err(|error| error.to_string())?;
        line.push(b'\n');
        if self
            .stdin
            .write_all(&line)
            .and_then(|()| self.stdin.flush())
            .is_err()
        {
            return Err(self.fail("compiler service is not writable".into()));
        }
        Ok(())
    }

    fn request(&mut self, request: Value) -> Result<Value, String> {
        let (id, op, paths) = self.write_request(request)?;
        let deadline = self
            .deadline
            .unwrap_or_else(|| Instant::now() + self.timeout);
        let raw = self.receive_response(id, deadline)?;
        self.open_extra(id, paths, &raw, deadline)?;
        let response = op.response(&self.startup, raw)?;
        self.check_memory(&response)?;
        Ok(response)
    }

    fn check_memory(&mut self, response: &Value) -> Result<(), String> {
        let memory = response
            .get("memoryBytes")
            .and_then(Value::as_u64)
            .or_else(|| {
                response
                    .get("health")
                    .and_then(|health| health.get("memoryBytes"))
                    .and_then(Value::as_u64)
            })
            .unwrap_or(0);
        if memory > self.memory_cap_bytes {
            return Err(self.fail(format!(
                "compiler service memory cap exceeded: {memory} > {}",
                self.memory_cap_bytes
            )));
        }
        Ok(())
    }
}

fn normalize_compiler_private_name(name: &str) -> Option<String> {
    let rest = name.strip_prefix("__#")?;
    let (counter, source) = rest.split_once("@#")?;
    if counter.is_empty() || !counter.bytes().all(|byte| byte.is_ascii_digit()) || source.is_empty()
    {
        return None;
    }
    Some(format!("#{source}"))
}

fn shape_field_order_key(field: &Value) -> (String, bool, String) {
    let object = field.as_object();
    let name = object
        .and_then(|field| field.get("name"))
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    let optional = object
        .and_then(|field| field.get("optional"))
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let shape = object
        .and_then(|field| field.get("shape"))
        .map(|shape| serde_json::to_string(shape).unwrap_or_default())
        .unwrap_or_default();
    (name, optional, shape)
}

fn normalize_compiler_shape(shape: &mut Value) {
    match shape {
        Value::Array(items) => {
            for item in items {
                normalize_compiler_shape(item);
            }
        }
        Value::Object(object) => {
            let normalized_name = object
                .get("name")
                .and_then(Value::as_str)
                .and_then(normalize_compiler_private_name);
            if let Some(name) = normalized_name {
                object.insert("name".into(), Value::String(name));
            }
            for child in object.values_mut() {
                normalize_compiler_shape(child);
            }
            if let Some(fields) = object.get_mut("fields").and_then(Value::as_array_mut) {
                fields.sort_by(|left, right| {
                    shape_field_order_key(left).cmp(&shape_field_order_key(right))
                });
            }
        }
        _ => {}
    }
}

fn normalize_type_query_response(response: &mut Value) {
    let Some(rows) = response.get_mut("inputTypes").and_then(Value::as_array_mut) else {
        return;
    };
    for row in rows {
        if let Some(shape) = row.get_mut("shape") {
            normalize_compiler_shape(shape);
        }
    }
}

impl TypeOracleSession for TypeScriptSemanticSession {
    fn warm_types(
        &mut self,
        changed_files: &[PathBuf],
        invalidate_all: bool,
    ) -> Result<(), String> {
        self.write_request(json!({
            "op": "query",
            "queries": [],
            "refresh": queries::refresh(&self.root, changed_files, invalidate_all),
        }))
        .map(|_| ())
    }

    fn query_types(
        &mut self,
        queries: &[Value],
        changed_files: &[PathBuf],
        invalidate_all: bool,
    ) -> Result<Value, String> {
        let plan = queries::Plan::new(&self.root, queries);
        let refresh = queries::refresh(&self.root, changed_files, invalidate_all);
        let mut response =
            self.batch(json!({"op":"query","refresh":refresh}), |api, response| {
                response["inputTypes"] = Value::Array(plan.query(api));
                response["diagnostics"] = json!([]);
                Ok(())
            })?;
        plan.apply(&mut response)?;
        normalize_type_query_response(&mut response);
        Ok(response)
    }

    fn inspect_files(
        &mut self,
        requests: &[CompilerFileRequest],
        changed_files: &[PathBuf],
        invalidate_all: bool,
    ) -> Result<Vec<CompilerFileFacts>, String> {
        if requests.is_empty() {
            return Ok(Vec::new());
        }
        let paths: Vec<_> = requests
            .iter()
            .map(|item| {
                queries::resolve(&self.root, &item.file.to_string_lossy())
                    .to_string_lossy()
                    .into_owned()
            })
            .collect();
        let open: Vec<_> = paths.iter().filter(|p| !resolutions::external(p)).collect();
        let mut results = Vec::new();
        let request = json!({
            "op": "inspectFiles",
            "refresh": queries::refresh(&self.root, changed_files, invalidate_all),
            "openFiles": open,
        });
        self.batch(request, |api, _| {
            for (path, req) in paths.iter().zip(requests) {
                results.push(api.inspect(
                    path,
                    &req.file.to_string_lossy(),
                    Some(&req.error_ranges),
                )?);
            }
            Ok(())
        })?;
        Ok(results)
    }

    fn inspect_program_files(
        &mut self,
        changed_files: &[PathBuf],
        invalidate_all: bool,
    ) -> Result<Vec<CompilerFileFacts>, String> {
        let mut results = Vec::new();
        let request = json!({
            "op": "inspectProgramFiles",
            "refresh": queries::refresh(&self.root, changed_files, invalidate_all),
        });
        self.batch(request, |api, _| {
            results = api.program()?;
            Ok(())
        })?;
        Ok(results)
    }

    fn health(&mut self) -> Result<TypeOracleHealth, String> {
        let response = self.request(json!({"op":"health"}))?;
        let health = response.get("health").cloned().unwrap_or(Value::Null);
        Ok(TypeOracleHealth {
            ok: health.get("ok").and_then(Value::as_bool).unwrap_or(false),
            memory_bytes: health
                .get("memoryBytes")
                .and_then(Value::as_u64)
                .unwrap_or(0),
            compiler: health
                .get("compiler")
                .and_then(Value::as_str)
                .map(str::to_owned),
            capabilities: health
                .get("capabilities")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect(),
        })
    }
}

impl Drop for TypeScriptSemanticSession {
    fn drop(&mut self) {
        if !self.failed {
            let _ = self.send(&json!({"op":"close"}));
        }
        self.stop();
    }
}

#[cfg(test)]
mod tests;
