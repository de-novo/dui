//! Official TypeScript 7 semantic-overlay oracle.
//!
//! The Rust side is only process lifecycle and JSON-lines plumbing. Every type answer is
//! produced by the target project's installed `typescript` 7.x package through the
//! `sync`/`ast` subpath declared by that package (`unstable/sync` and `unstable/ast`
//! on 7.0); unsupported or failing installations produce no evidence.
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

const SERVICE_SOURCE: &str = include_str!("../../../adapters/typescript/semantic-service.mjs");
/// The modules the service imports from its own folder.
const SERVICE_MODULES: &[(&str, &str)] = &[
    (
        "browser-facts.mjs",
        include_str!("../../../adapters/typescript/semantic/browser-facts.mjs"),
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
        "inspect.mjs",
        include_str!("../../../adapters/typescript/semantic/inspect.mjs"),
    ),
    (
        "json-consumers.mjs",
        include_str!("../../../adapters/typescript/semantic/json-consumers.mjs"),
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
        "queries.mjs",
        include_str!("../../../adapters/typescript/semantic/queries.mjs"),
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
        "type-only-regions.mjs",
        include_str!("../../../adapters/typescript/semantic/type-only-regions.mjs"),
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
    let script = adapter_dir.join("semantic-service.mjs");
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
        session_reads: rows(value, "sessionReads", |row| {
            serde_json::from_value(row.clone()).ok()
        }),
        session_writes: rows(value, "sessionWrites", |row| {
            serde_json::from_value(row.clone()).ok()
        }),
        fetch_reads: rows(value, "fetchReads", |row| {
            serde_json::from_value(row.clone()).ok()
        }),
        in_program: flag(value, "inProgram"),
        syntax_ok: flag(value, "syntaxOk"),
        syntax_errors: rows(value, "syntaxErrors", compiler_diagnostic),
        type_only_regions: rows(value, "typeOnlyRegions", compiler_text_range),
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
        let mut response = self.request(json!({
            "op": "query",
            "queries": queries,
            "fileChanges": changed_files.iter().map(|file| file.to_string_lossy()).collect::<Vec<_>>(),
            "invalidateAll": invalidate_all,
        }))?;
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
mod tests {
    use super::*;

    fn node_available() -> bool {
        Command::new("node")
            .arg("--version")
            .output()
            .is_ok_and(|output| output.status.success())
    }

    fn fixture(script: &str) -> (tempfile::TempDir, tempfile::TempDir) {
        let project = tempfile::tempdir().expect("project");
        let home = tempfile::tempdir().expect("home");
        std::fs::write(project.path().join("tsconfig.json"), "{}").expect("tsconfig");
        std::fs::write(home.path().join("service.mjs"), script).expect("script");
        (project, home)
    }

    fn start_test_service(
        project: &Path,
        script: &str,
        timeout: Duration,
        cap: u64,
    ) -> Option<TypeScriptSemanticSession> {
        TypeScriptSemanticSession::start(project, Path::new("tsconfig.json"), cap, timeout, script)
            .expect("service start result")
    }

    #[test]
    fn startup_timeout_is_unavailable_evidence() {
        if !node_available() {
            return;
        }
        let script = "setInterval(()=>{},1000);\n";
        let (project, _) = fixture(script);
        assert!(
            start_test_service(project.path(), script, Duration::from_millis(30), u64::MAX)
                .is_none()
        );
    }

    #[test]
    fn query_timeout_is_unavailable_evidence() {
        if !node_available() {
            return;
        }
        let script = r#"console.log(JSON.stringify({status:"ready",protocol:1,memoryBytes:1}));
setInterval(()=>{},1000);
"#;
        let (project, _) = fixture(script);
        let mut service =
            start_test_service(project.path(), script, Duration::from_millis(500), u64::MAX)
                .expect("ready fake service");
        assert!(
            service
                .query_types(&[], &[], false)
                .expect_err("query must time out")
                .contains("timed out")
        );
    }

    #[test]
    fn warmup_does_not_block_service_startup_and_preserves_query_order() {
        if !node_available() {
            return;
        }
        let script = r#"import { appendFileSync, existsSync, writeFileSync, writeSync } from "node:fs";
import readline from "node:readline";

const eventsPath = __EVENTS_PATH__;
const releasePath = __RELEASE_PATH__;
const warmupSentPath = __WARMUP_SENT_PATH__;
const event = (name) => appendFileSync(eventsPath, name + "\n");
const send = (value) => writeSync(1, JSON.stringify(value) + "\n");
send({ status: "ready", protocol: 1, memoryBytes: 1 });

const pending = [];
let busy = false;
function processNext() {
  if (busy || pending.length === 0) return;
  const request = pending.shift();
  if (request.op === "close") process.exit(0);
  busy = true;
  if (request.op === "query" && Array.isArray(request.queries) && request.queries.length === 0) {
    event("warmup-received");
    let polls = 0;
    const timer = setInterval(() => {
      polls += 1;
      const released = existsSync(releasePath);
      if (!released && polls < 2000) return;
      clearInterval(timer);
      if (!released) event("warmup-release-missing");
      writeFileSync(warmupSentPath, "sent");
      send({ id: request.id, status: "ok", inputTypes: [], memoryBytes: 1 });
      event("warmup-sent");
      busy = false;
      processNext();
    }, 5);
    return;
  }
  event("query-received");
  send({
    id: request.id,
    status: "ok",
    inputTypes: [{ id: "probe", type: "after-warmup" }],
    memoryBytes: 1,
  });
  busy = false;
  processNext();
}

readline.createInterface({ input: process.stdin, terminal: false }).on("line", (line) => {
  if (!line.trim()) return;
  pending.push(JSON.parse(line));
  processNext();
});
"#;
        let (project, home) = fixture(script);
        let events_path = home.path().join("events.log");
        let release_path = home.path().join("release-warmup");
        let warmup_sent_path = home.path().join("warmup-sent");
        let script = script
            .replace(
                "__EVENTS_PATH__",
                &json!(events_path.to_string_lossy()).to_string(),
            )
            .replace(
                "__RELEASE_PATH__",
                &json!(release_path.to_string_lossy()).to_string(),
            )
            .replace(
                "__WARMUP_SENT_PATH__",
                &json!(warmup_sent_path.to_string_lossy()).to_string(),
            );
        let mut service = start_test_service(
            project.path(),
            &script,
            Duration::from_millis(500),
            u64::MAX,
        )
        .expect("ready fake service");
        assert!(
            !warmup_sent_path.exists(),
            "startup returned before warmup completed"
        );
        std::fs::write(&release_path, "release").expect("warmup release");
        let result = service
            .query_types(
                &[json!({"id":"probe","file":"index.ts","start":0,"end":1})],
                &[],
                false,
            )
            .expect("ordered warm and caller query responses");
        assert_eq!(result["inputTypes"][0]["type"], json!("after-warmup"));

        let events = std::fs::read_to_string(&events_path).expect("event log contents");
        let order = events.lines().collect::<Vec<_>>();
        assert!(
            order.starts_with(&["warmup-received", "warmup-sent", "query-received"]),
            "the first caller query is processed after warmup: {order:?}"
        );
    }

    #[test]
    fn health_false_is_reported_without_inventing_evidence() {
        if !node_available() {
            return;
        }
        let script = r#"console.log(JSON.stringify({status:"ready",protocol:1,memoryBytes:1}));
(await import("node:readline")).createInterface({input:process.stdin}).on("line",(line)=>{
  const request=JSON.parse(line);
  console.log(JSON.stringify({id:request.id,status:"ok",health:{ok:false,memoryBytes:1,capabilities:[]},memoryBytes:1}));
});
"#;
        let (project, _) = fixture(script);
        let mut service =
            start_test_service(project.path(), script, Duration::from_millis(500), u64::MAX)
                .expect("ready fake service");
        let health = service.health().expect("health response");
        assert!(!health.ok);
    }

    #[test]
    fn unstable_compiler_end_to_end_literal_domain() {
        if !node_available() {
            return;
        }
        let workspace = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .canonicalize()
            .expect("workspace");
        if !workspace
            .join("node_modules/typescript/package.json")
            .is_file()
        {
            return;
        }
        let target = workspace.join("target/semantic-oracle-test");
        std::fs::create_dir_all(&target).expect("target fixture root");
        let project = tempfile::tempdir_in(target).expect("project");
        let source = "export const value: \"ready\" | \"idle\" = \"ready\";\n";
        std::fs::write(project.path().join("index.ts"), source).expect("source");
        std::fs::write(
            project.path().join("tsconfig.json"),
            r#"{"compilerOptions":{"strict":true,"target":"ES2022"},"files":["index.ts"]}"#,
        )
        .expect("tsconfig");
        let start = source.find("value").expect("identifier");
        let query = json!({
            "id":"value",
            "file":project.path().join("index.ts"),
            "start":start,
            "end":start + "value".len(),
            "anyKind":true,
        });
        let mut service = TypeScriptSemanticSession::start(
            project.path(),
            Path::new("tsconfig.json"),
            512 * 1024 * 1024,
            Duration::from_secs(10),
            SERVICE_SOURCE,
        )
        .expect("service start result")
        .expect("official compiler service");
        let result = service
            .query_types(&[query], &[], false)
            .expect("query succeeds");
        let row = &result["inputTypes"][0];
        assert_eq!(row["evidence"], json!("checked"));
        assert_eq!(row["targetIdentifier"], json!(true));
        let members = row["shape"]["members"].as_array().expect("literal union");
        let values = members
            .iter()
            .filter_map(|member| member["value"].as_str())
            .collect::<Vec<_>>();
        assert!(values.contains(&"ready"));
        assert!(values.contains(&"idle"));
        assert!(service.health().expect("health").ok);
    }

    #[test]
    fn unstable_compiler_reads_broad_bindings_and_props_object_properties() {
        if !node_available() {
            return;
        }
        let workspace = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .canonicalize()
            .expect("workspace");
        if !workspace
            .join("node_modules/typescript/package.json")
            .is_file()
        {
            return;
        }
        let target = workspace.join("target/semantic-oracle-test");
        std::fs::create_dir_all(&target).expect("target fixture root");
        let project = tempfile::tempdir_in(target).expect("project");
        let source = r#"type Props = { mode: "ready" | "idle" };
function makeBag(): { busy: boolean; step: "email" | "otp" } {
  return { busy: false, step: "email" };
}
export function View(props: Props) {
  return props.mode;
}
const bag = makeBag();
"#;
        std::fs::write(project.path().join("index.ts"), source).expect("source");
        std::fs::write(
            project.path().join("tsconfig.json"),
            r#"{"compilerOptions":{"strict":true,"target":"ES2022"},"files":["index.ts"]}"#,
        )
        .expect("tsconfig");
        let file = project.path().join("index.ts");
        let byte_range = |needle: &str| {
            let start = source.find(needle).expect(needle);
            (start, start + needle.len())
        };
        let (props_start, props_end) = byte_range("props");
        let (bag_start, bag_end) = byte_range("bag = makeBag()");
        let queries = vec![
            json!({
                "id":"view.mode",
                "name":"mode",
                "slotKind":"prop",
                "file":file,
                "start":props_start,
                "end":props_end,
                "anyKind":true,
            }),
            json!({
                "id":"bag",
                "name":"bag",
                "slotKind":"external",
                "file":project.path().join("index.ts"),
                "start":bag_start,
                "end":bag_end,
                "anyKind":true,
            }),
        ];
        let mut service = TypeScriptSemanticSession::start(
            project.path(),
            Path::new("tsconfig.json"),
            1024 * 1024 * 1024,
            Duration::from_secs(10),
            SERVICE_SOURCE,
        )
        .expect("service start result")
        .expect("official compiler service");
        let result = service
            .query_types(&queries, &[], false)
            .expect("query succeeds");
        let rows = result["inputTypes"].as_array().expect("rows");
        let mode = rows
            .iter()
            .find(|row| row["id"] == json!("view.mode"))
            .expect("mode row");
        assert_eq!(mode["evidence"], json!("checked"));
        assert_eq!(mode["targetIdentifier"], json!(false));
        let values = mode["shape"]["members"]
            .as_array()
            .expect("literal union")
            .iter()
            .filter_map(|member| member["value"].as_str())
            .collect::<Vec<_>>();
        assert!(values.contains(&"ready"));
        assert!(values.contains(&"idle"));
        let bag = rows
            .iter()
            .find(|row| row["id"] == json!("bag"))
            .expect("bag row");
        assert_eq!(bag["evidence"], json!("checked"));
        assert_eq!(bag["targetIdentifier"], json!(true));
        let fields = bag["shape"]["fields"].as_array().expect("object fields");
        assert!(fields.iter().any(|field| {
            field["name"] == json!("busy")
                && (field["shape"]["kind"] == json!("boolean")
                    || field["shape"]["members"].as_array().is_some_and(|members| {
                        members.iter().any(|member| member["value"] == json!(false))
                            && members.iter().any(|member| member["value"] == json!(true))
                    }))
        }));
        assert!(fields.iter().any(|field| {
            field["name"] == json!("step")
                && field["shape"]["members"].as_array().is_some_and(|members| {
                    members.iter().any(|member| member["value"] == json!("otp"))
                })
        }));
    }

    #[test]
    fn unstable_compiler_private_fields_are_stable_across_service_runs() {
        if !node_available() {
            return;
        }
        let workspace = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .canonicalize()
            .expect("workspace");
        if !workspace
            .join("node_modules/typescript/package.json")
            .is_file()
        {
            return;
        }
        let target = workspace.join("target/semantic-oracle-test");
        std::fs::create_dir_all(&target).expect("target fixture root");
        let project = tempfile::tempdir_in(target).expect("project");
        let source = r#"class Store {
  #private = false;
  cancelQueries(): void {}
}
export const store = new Store();
"#;
        std::fs::write(project.path().join("index.ts"), source).expect("source");
        std::fs::write(
            project.path().join("tsconfig.json"),
            r#"{"compilerOptions":{"strict":true,"target":"ES2022"},"files":["index.ts"]}"#,
        )
        .expect("tsconfig");
        let start = source.find("store = new Store()").expect("identifier");
        let query = || {
            vec![json!({
                "id":"store",
                "name":"store",
                "slotKind":"external",
                "file":project.path().join("index.ts"),
                "start":start,
                "end":start + "store".len(),
                "anyKind":true,
            })]
        };
        let query_once = || {
            let mut service = TypeScriptSemanticSession::start(
                project.path(),
                Path::new("tsconfig.json"),
                1024 * 1024 * 1024,
                Duration::from_secs(10),
                SERVICE_SOURCE,
            )
            .expect("service start result")
            .expect("official compiler service");
            service
                .query_types(&query(), &[], false)
                .expect("query succeeds")["inputTypes"][0]
                .clone()
        };
        let first = query_once();
        let second = query_once();
        assert_eq!(first, second);
        let fields = first["shape"]["fields"].as_array().expect("object fields");
        let names = fields
            .iter()
            .map(|field| field["name"].as_str().expect("field name"))
            .collect::<Vec<_>>();
        assert!(
            names.contains(&"#private"),
            "private field must retain its source-level name: {names:?}"
        );
        assert!(
            names.iter().all(|name| !name.starts_with("__#")),
            "compiler-private symbol ids must not leak: {names:?}"
        );
    }

    #[test]
    fn memory_cap_is_unavailable_evidence() {
        if !node_available() {
            return;
        }
        let script = r#"console.log(JSON.stringify({status:"ready",protocol:1,memoryBytes:1}));
(await import("node:readline")).createInterface({input:process.stdin}).on("line",(line)=>{
  const request=JSON.parse(line);
  console.log(JSON.stringify({id:request.id,status:"ok",health:{ok:true,memoryBytes:2048,capabilities:[]},memoryBytes:2048}));
});
"#;
        let (project, _) = fixture(script);
        let mut service =
            start_test_service(project.path(), script, Duration::from_millis(500), 1024)
                .expect("ready fake service");
        assert!(
            service
                .health()
                .expect_err("memory cap must fail the service")
                .contains("memory cap")
        );
        assert!(
            service
                .health()
                .expect_err("subsequent calls must retain the original memory cap error")
                .contains("memory cap")
        );
    }

    #[test]
    fn go_memory_limit_scales_with_cap_and_skips_unbounded() {
        let previous = std::env::var_os("GOMEMLIMIT");
        unsafe {
            std::env::remove_var("GOMEMLIMIT");
        }
        assert_eq!(
            compiler_go_memory_limit(1024 * 1024 * 1024).as_deref(),
            Some("640MiB")
        );
        assert_eq!(
            compiler_go_memory_limit(768 * 1024 * 1024).as_deref(),
            Some("480MiB")
        );
        assert_eq!(compiler_go_memory_limit(1024).as_deref(), Some("64MiB"));
        assert_eq!(compiler_go_memory_limit(u64::MAX), None);
        if let Some(previous) = previous {
            unsafe {
                std::env::set_var("GOMEMLIMIT", previous);
            }
        }
    }

    #[test]
    fn compiler_private_symbol_names_are_run_independent_and_sorted() {
        let shape_for = |counter: u64, extra_first: bool| {
            let mut fields = vec![
                json!({"name":format!("__#{counter}@#private"),"optional":false,"shape":{"kind":"boolean"}}),
                json!({"name":"cancelQueries","optional":false,"shape":{"kind":"unknown"}}),
            ];
            if extra_first {
                fields.insert(
                    0,
                    json!({"name":"alpha","optional":true,"shape":{"kind":"string"}}),
                );
            }
            json!({"kind":"object","fields":fields})
        };
        let mut six = shape_for(6, false);
        let mut seventeen = shape_for(17, false);
        normalize_compiler_shape(&mut six);
        normalize_compiler_shape(&mut seventeen);
        assert_eq!(six, seventeen);
        let fields = six["fields"].as_array().expect("fields");
        let names = fields
            .iter()
            .map(|field| field["name"].as_str().expect("name"))
            .collect::<Vec<_>>();
        assert_eq!(names, vec!["#private", "cancelQueries"]);

        let mut response = json!({"inputTypes":[
            {"id":"first","shape":shape_for(6,false)},
            {"id":"second","shape":{"kind":"object","fields":[
                {"name":"z","optional":false,"shape":{"kind":"object","fields":[
                    {"name":"__#10@#nested","optional":false,"shape":{"kind":"string"}},
                    {"name":"a","optional":false,"shape":{"kind":"number"}}
                ]}}
            ]}}
        ]});
        normalize_type_query_response(&mut response);
        assert_eq!(response["inputTypes"][0]["shape"], six);
        assert_eq!(
            response["inputTypes"][1]["shape"]["fields"][0]["shape"]["fields"][0]["name"],
            json!("#nested")
        );
    }
}
