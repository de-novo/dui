//! Official TypeScript 7 semantic-overlay oracle.
//!
//! Rust plans queries and converts checker observations into source facts. Every type answer is
//! produced by the target project's installed `typescript` 7.x package through the
//! `sync`/`ast` subpath declared by that package (`unstable/sync` and `unstable/ast`
//! on 7.0); unsupported or failing installations produce no evidence.
mod browser;
mod queries;

use dui_ports::{
    CompilerDefaultExport, CompilerDiagnostic, CompilerExternalSymbol, CompilerFileFacts,
    CompilerFileRequest, CompilerModuleResolution, CompilerTextRange, Reply, TypeOracle,
    TypeOracleHealth, TypeOracleSession, failure,
};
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
const SERVICE_MODULES: &[(&str, &str)] = &[
    (
        "browser-facts.mts",
        include_str!("../../../adapters/typescript/semantic/browser-facts.mts"),
    ),
    (
        "compiler.mjs",
        include_str!("../../../adapters/typescript/semantic/compiler.mjs"),
    ),
    (
        "default-library.mjs",
        include_str!("../../../adapters/typescript/semantic/default-library.mjs"),
    ),
    (
        "fetch-consumers.mjs",
        include_str!("../../../adapters/typescript/semantic/fetch-consumers.mjs"),
    ),
    (
        "inspect.mts",
        include_str!("../../../adapters/typescript/semantic/inspect.mts"),
    ),
    (
        "json-consumers.mts",
        include_str!("../../../adapters/typescript/semantic/json-consumers.mts"),
    ),
    (
        "jsx-symbols.mjs",
        include_str!("../../../adapters/typescript/semantic/jsx-symbols.mjs"),
    ),
    (
        "memory.mjs",
        include_str!("../../../adapters/typescript/semantic/memory.mjs"),
    ),
    (
        "modules.mjs",
        include_str!("../../../adapters/typescript/semantic/modules.mjs"),
    ),
    (
        "project.mjs",
        include_str!("../../../adapters/typescript/semantic/project.mjs"),
    ),
    (
        "queries.mts",
        include_str!("../../../adapters/typescript/semantic/queries.mts"),
    ),
    (
        "shapes.mjs",
        include_str!("../../../adapters/typescript/semantic/shapes.mjs"),
    ),
    (
        "syntax.mjs",
        include_str!("../../../adapters/typescript/semantic/syntax.mjs"),
    ),
    (
        "text.mjs",
        include_str!("../../../adapters/typescript/semantic/text.mjs"),
    ),
    (
        "type-only-regions.mts",
        include_str!("../../../adapters/typescript/semantic/type-only-regions.mts"),
    ),
    (
        "value-flow.mjs",
        include_str!("../../../adapters/typescript/semantic/value-flow.mjs"),
    ),
];
const COMPILER_DISCOVERY_SOURCE: &str =
    include_str!("../../../adapters/typescript-compiler-discovery.mjs");

/// Concrete TypeScript oracle. `facts` is the legacy scan operation implemented by the
/// CLI's capture extractor; this adapter implements the semantic-overlay session port.
pub struct TypeScriptSemanticOracle;

/// Detailed startup evidence for callers that must report why compiler facts are absent.
pub struct TypeScriptSemanticServiceStart {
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
        TypeScriptSemanticSession::start_detailed(
            project,
            tsconfig,
            memory_cap_bytes,
            timeout,
            SERVICE_SOURCE,
        )
        .map(|start| TypeScriptSemanticServiceStart {
            service: start
                .service
                .map(|service| Box::new(service) as Box<dyn TypeOracleSession>),
            unavailable_reason: start.unavailable_reason,
        })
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
        TypeScriptSemanticSession::start(
            project,
            tsconfig,
            memory_cap_bytes,
            timeout,
            SERVICE_SOURCE,
        )
        .map(|service| service.map(|service| Box::new(service) as Box<dyn TypeOracleSession>))
    }
}

struct TypeScriptSemanticSession {
    root: PathBuf,
    child: Child,
    stdin: std::process::ChildStdin,
    responses: Receiver<std::io::Result<String>>,
    next_id: u64,
    timeout: Duration,
    memory_cap_bytes: u64,
    failed: bool,
    last_error: Option<String>,
    _temp: tempfile::TempDir,
}

struct SemanticSessionStart {
    service: Option<TypeScriptSemanticSession>,
    unavailable_reason: Option<String>,
}

impl SemanticSessionStart {
    fn ready(service: TypeScriptSemanticSession) -> Self {
        Self {
            service: Some(service),
            unavailable_reason: None,
        }
    }

    fn unavailable(reason: String) -> Self {
        Self {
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
fn write_service(source: &str) -> std::io::Result<(tempfile::TempDir, PathBuf)> {
    let temp = tempfile::tempdir()?;
    let adapter_dir = temp.path().join("typescript");
    let modules = adapter_dir.join("semantic");
    std::fs::create_dir_all(&modules)?;
    for (name, text) in SERVICE_MODULES {
        std::fs::write(modules.join(name), text)?;
    }
    let script = adapter_dir.join("semantic-service.mts");
    std::fs::write(&script, source)?;
    std::fs::write(
        temp.path().join("typescript-compiler-discovery.mjs"),
        COMPILER_DISCOVERY_SOURCE,
    )?;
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
        source: &str,
    ) -> Result<Option<Self>, String> {
        Self::start_detailed(project, tsconfig, memory_cap_bytes, timeout, source)
            .map(|start| start.service)
    }

    fn start_detailed(
        project: &Path,
        tsconfig: &Path,
        memory_cap_bytes: u64,
        timeout: Duration,
        source: &str,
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
        let (temp, script) = write_service(source).map_err(|error| error.to_string())?;
        let mut command = Command::new("node");
        command
            .arg(script)
            .arg(project)
            .arg(tsconfig)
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
            child,
            stdin,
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
        let unavailable = match self.receive_startup() {
            Ok((true, _)) => match self.begin_warmup() {
                Ok(()) => return SemanticSessionStart::ready(self),
                Err(error) => format!("compiler service warmup failed: {error}"),
            },
            Ok((false, reason)) => {
                reason.unwrap_or_else(|| "compiler service did not report ready".into())
            }
            Err(error) => error,
        };
        self.stop();
        SemanticSessionStart::unavailable(unavailable)
    }

    /// Open the compiler project while callers continue their syntax-path work. The empty
    /// batch is a valid service query; its response is discarded by the first blocking
    /// request, which preserves request order without making startup wait for project open.
    fn begin_warmup(&mut self) -> Result<(), String> {
        self.write_request(json!({
            "op": "query",
            "queries": [],
            "fileChanges": [],
            "invalidateAll": false,
        }))
        .map(|_| ())
    }

    fn receive_startup(&mut self) -> Result<(bool, Option<String>), String> {
        let line = self
            .responses
            .recv_timeout(self.timeout)
            .map_err(|_| "compiler service startup timed out".to_owned())?
            .map_err(|error| error.to_string())?;
        let value: Value = serde_json::from_str(&line).map_err(|error| error.to_string())?;
        let ready = value.get("status").and_then(Value::as_str) == Some("ready");
        let reason = if ready {
            None
        } else {
            Some(
                value
                    .get("reason")
                    .and_then(Value::as_str)
                    .unwrap_or("compiler service did not report ready")
                    .to_owned(),
            )
        };
        Ok((ready, reason))
    }

    fn stop(&mut self) {
        self.failed = true;
        let _ = self.child.kill();
        let _ = self.child.wait();
    }

    fn fail(&mut self, reason: String) -> String {
        if self.last_error.is_none() {
            self.last_error = Some(reason.clone());
        }
        self.stop();
        reason
    }

    fn receive_response(&mut self, id: u64) -> Result<Value, String> {
        let deadline = Instant::now() + self.timeout;
        loop {
            let Some(remaining) = deadline.checked_duration_since(Instant::now()) else {
                return Err(self.fail("compiler service query timed out".into()));
            };
            let line = match self.responses.recv_timeout(remaining) {
                Ok(Ok(line)) => line,
                Ok(Err(error)) => {
                    return Err(self.fail(error.to_string()));
                }
                Err(_) => {
                    return Err(self.fail("compiler service query timed out".into()));
                }
            };
            let value: Value = match serde_json::from_str(&line) {
                Ok(value) => value,
                Err(_) => continue,
            };
            if value.get("id").and_then(Value::as_u64) == Some(id) {
                return Ok(value);
            }
        }
    }

    fn write_request(&mut self, mut request: Value) -> Result<u64, String> {
        if self.failed {
            return Err(self
                .last_error
                .clone()
                .unwrap_or_else(|| "compiler service is unavailable".into()));
        }
        self.next_id += 1;
        let id = self.next_id;
        request["id"] = json!(id);
        let mut line = serde_json::to_vec(&request).map_err(|error| error.to_string())?;
        line.push(b'\n');
        if self
            .stdin
            .write_all(&line)
            .and_then(|()| self.stdin.flush())
            .is_err()
        {
            return Err(self.fail("compiler service is not writable".into()));
        }
        Ok(id)
    }

    fn request(&mut self, request: Value) -> Result<Value, String> {
        let id = self.write_request(request)?;
        let response = self.receive_response(id)?;
        self.check_memory(&response)?;
        if response.get("status").and_then(Value::as_str) != Some("ok") {
            return Err(response["reason"]
                .as_str()
                .unwrap_or("compiler service error")
                .to_owned());
        }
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

fn flag(value: &Value, name: &str) -> bool {
    value.get(name).and_then(Value::as_bool).unwrap_or(false)
}

fn text<'a>(value: &'a Value, name: &str) -> Option<&'a str> {
    value.get(name).and_then(Value::as_str)
}

fn offset(value: &Value, name: &str) -> Option<u32> {
    value.get(name)?.as_u64()?.try_into().ok()
}

/// The rows of a list that `read` understands.
fn rows<T>(value: &Value, name: &str, read: impl Fn(&Value) -> Option<T>) -> Vec<T> {
    value
        .get(name)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(read)
        .collect()
}

fn compiler_diagnostic(item: &Value) -> Option<CompilerDiagnostic> {
    Some(CompilerDiagnostic {
        line: offset(item, "line")?,
        column: offset(item, "column")?,
        start: offset(item, "start")?,
        end: offset(item, "end")?,
        message: text(item, "message")?.to_owned(),
    })
}

fn compiler_text_range(item: &Value) -> Option<CompilerTextRange> {
    Some(CompilerTextRange {
        start: offset(item, "start")?,
        end: offset(item, "end")?,
        kind: text(item, "kind")?.to_owned(),
    })
}

fn type_only_regions(value: &Value) -> Vec<CompilerTextRange> {
    let mut ranges = rows(value, "typeOnlyRegions", compiler_text_range);
    ranges.sort_by_key(|range| (range.start, std::cmp::Reverse(range.end)));
    let mut merged: Vec<CompilerTextRange> = Vec::new();
    for range in ranges {
        if let Some(previous) = merged.last_mut()
            && range.start <= previous.end
        {
            previous.end = previous.end.max(range.end);
        } else {
            merged.push(range);
        }
    }
    merged
}

fn module_resolution(entry: &Value) -> Option<CompilerModuleResolution> {
    match text(entry, "status")? {
        "file" => Some(CompilerModuleResolution::File {
            path: PathBuf::from(text(entry, "path")?),
            is_declaration: flag(entry, "isDeclaration"),
            is_external_library: flag(entry, "isExternalLibrary"),
        }),
        "ambient" => Some(CompilerModuleResolution::Ambient),
        "unresolved" => Some(CompilerModuleResolution::Unresolved {
            matches_paths: flag(entry, "matchesPaths"),
        }),
        _ => None,
    }
}

fn default_export(export: &Value) -> Option<CompilerDefaultExport> {
    match text(export, "status")? {
        "resolved" => Some(CompilerDefaultExport::Resolved {
            path: PathBuf::from(text(export, "path")?),
            name: text(export, "name")?.to_owned(),
            kind: text(export, "kind").unwrap_or_default().to_owned(),
        }),
        "missing" => Some(CompilerDefaultExport::Missing),
        "unresolved" => Some(CompilerDefaultExport::Unresolved {
            reason: text(export, "reason")
                .unwrap_or("compiler could not resolve the default export")
                .to_owned(),
        }),
        _ => None,
    }
}

fn external_symbol(entry: &Value) -> Option<CompilerExternalSymbol> {
    let named = |name| text(entry, name).filter(|text| !text.is_empty());
    Some(CompilerExternalSymbol {
        module: named("module")?.to_owned(),
        symbol: named("symbol")?.to_owned(),
    })
}

fn parse_compiler_file_facts(value: &Value) -> CompilerFileFacts {
    let entries = |name: &str| {
        value
            .get(name)
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
    };
    CompilerFileFacts {
        file: text(value, "file")
            .filter(|file| !file.is_empty())
            .map(PathBuf::from),
        session_reads: rows(value, "sessionReads", browser::read),
        session_writes: rows(value, "sessionWrites", browser::write),
        fetch_reads: rows(value, "fetchReads", browser::fetch),
        in_program: flag(value, "inProgram"),
        syntax_ok: flag(value, "syntaxOk"),
        syntax_errors: rows(value, "syntaxErrors", compiler_diagnostic),
        type_only_regions: type_only_regions(value),
        resolutions: entries("resolutions")
            .filter_map(|(specifier, entry)| Some((specifier.clone(), module_resolution(entry)?)))
            .collect(),
        default_export: value.get("defaultExport").and_then(default_export),
        jsx_symbols: entries("jsxSymbols")
            .filter_map(|(start, entry)| Some((start.parse().ok()?, external_symbol(entry)?)))
            .collect(),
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
            "fileChanges": changed_files.iter().map(|file| file.to_string_lossy()).collect::<Vec<_>>(),
            "invalidateAll": invalidate_all,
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
        let mut response = self.request(json!({
            "op": "query",
            "queries": plan.request(),
            "fileChanges": changed_files.iter().map(|file| file.to_string_lossy()).collect::<Vec<_>>(),
            "invalidateAll": invalidate_all,
        }))?;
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
        let files: Vec<Value> = requests
            .iter()
            .map(|request| {
                json!({
                    "file": request.file.to_string_lossy(),
                    "errorRanges": request
                        .error_ranges
                        .iter()
                        .map(|(start, end)| [*start, *end])
                        .collect::<Vec<_>>(),
                })
            })
            .collect();
        let response = self.request(json!({
            "op": "inspectFiles",
            "files": files,
            "fileChanges": changed_files.iter().map(|file| file.to_string_lossy()).collect::<Vec<_>>(),
            "invalidateAll": invalidate_all,
        }))?;
        let Some(rows) = response.get("files").and_then(Value::as_array) else {
            return Err("compiler inspectFiles response missing files".into());
        };
        Ok(rows.iter().map(parse_compiler_file_facts).collect())
    }

    fn inspect_program_files(
        &mut self,
        changed_files: &[PathBuf],
        invalidate_all: bool,
    ) -> Result<Vec<CompilerFileFacts>, String> {
        let response = self.request(json!({
            "op": "inspectProgramFiles",
            "fileChanges": changed_files.iter().map(|file| file.to_string_lossy()).collect::<Vec<_>>(),
            "invalidateAll": invalidate_all,
        }))?;
        let Some(rows) = response.get("files").and_then(Value::as_array) else {
            return Err("compiler inspectProgramFiles response missing files".into());
        };
        Ok(rows.iter().map(parse_compiler_file_facts).collect())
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
            let _ = self.stdin.write_all(br#"{"op":"close"}"#);
            let _ = self.stdin.write_all(b"\n");
            let _ = self.stdin.flush();
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[cfg(test)]
mod tests;
