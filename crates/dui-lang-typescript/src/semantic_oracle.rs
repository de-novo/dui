//! Official TypeScript 7 semantic-overlay oracle.
//!
//! The Rust side is only process lifecycle and JSON-lines plumbing. Every type answer is
//! produced by the target project's installed `typescript` 7.x package through
//! `typescript/unstable/*`; unsupported or failing installations produce no evidence.
use dui_ports::{Reply, TypeOracle, TypeOracleHealth, TypeOracleSession, failure};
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

/// Concrete TypeScript oracle. `facts` is the legacy scan operation implemented by the
/// CLI's capture extractor; this adapter implements the semantic-overlay session port.
pub struct TypeScriptSemanticOracle;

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
    _temp: tempfile::TempDir,
}

impl TypeScriptSemanticSession {
    fn start(
        project: &Path,
        tsconfig: &Path,
        memory_cap_bytes: u64,
        timeout: Duration,
        source: &str,
    ) -> Result<Option<Self>, String> {
        if !project.is_dir() {
            return Ok(None);
        }
        let tsconfig = if tsconfig.is_absolute() {
            tsconfig.to_path_buf()
        } else {
            project.join(tsconfig)
        };
        if !tsconfig.is_file() {
            return Ok(None);
        }
        let temp = tempfile::tempdir().map_err(|error| error.to_string())?;
        let script = temp.path().join("semantic-service.mjs");
        std::fs::write(&script, source).map_err(|error| error.to_string())?;
        let mut child = match Command::new("node")
            .arg(script)
            .arg(project)
            .arg(tsconfig)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
        {
            Ok(child) => child,
            Err(_) => return Ok(None),
        };
        let Some(stdin) = child.stdin.take() else {
            let _ = child.kill();
            let _ = child.wait();
            return Err("compiler service stdin unavailable".into());
        };
        let Some(stdout) = child.stdout.take() else {
            let _ = child.kill();
            let _ = child.wait();
            return Err("compiler service stdout unavailable".into());
        };
        let (sender, responses) = mpsc::channel();
        thread::spawn(move || {
            let reader = BufReader::new(stdout);
            for line in reader.lines() {
                if sender.send(line).is_err() {
                    break;
                }
            }
        });
        let mut service = Self {
            child,
            stdin,
            responses,
            next_id: 0,
            timeout,
            memory_cap_bytes,
            failed: false,
            _temp: temp,
        };
        match service.receive_startup() {
            Ok(true) => {
                if service.begin_warmup().is_err() {
                    service.stop();
                    return Ok(None);
                }
                Ok(Some(service))
            }
            Ok(false) => {
                service.stop();
                Ok(None)
            }
            Err(_) => {
                service.stop();
                Ok(None)
            }
        }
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

    fn receive_startup(&mut self) -> Result<bool, String> {
        let line = self
            .responses
            .recv_timeout(self.timeout)
            .map_err(|_| "compiler service startup timed out".to_owned())?
            .map_err(|error| error.to_string())?;
        let value: Value = serde_json::from_str(&line).map_err(|error| error.to_string())?;
        Ok(value.get("status").and_then(Value::as_str) == Some("ready"))
    }

    fn stop(&mut self) {
        self.failed = true;
        let _ = self.child.kill();
        let _ = self.child.wait();
    }

    fn receive_response(&mut self, id: u64) -> Result<Value, String> {
        let deadline = Instant::now() + self.timeout;
        loop {
            let Some(remaining) = deadline.checked_duration_since(Instant::now()) else {
                self.stop();
                return Err("compiler service query timed out".into());
            };
            let line = match self.responses.recv_timeout(remaining) {
                Ok(Ok(line)) => line,
                Ok(Err(error)) => {
                    self.stop();
                    return Err(error.to_string());
                }
                Err(_) => {
                    self.stop();
                    return Err("compiler service query timed out".into());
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
            return Err("compiler service is unavailable".into());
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
            self.stop();
            return Err("compiler service is not writable".into());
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
            self.stop();
            return Err(format!(
                "compiler service memory cap exceeded: {memory} > {}",
                self.memory_cap_bytes
            ));
        }
        Ok(())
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
        self.request(json!({
            "op": "query",
            "queries": queries,
            "fileChanges": changed_files.iter().map(|file| file.to_string_lossy()).collect::<Vec<_>>(),
            "invalidateAll": invalidate_all,
        }))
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
        let script = r#"console.log(JSON.stringify({status:"ready",protocol:1,memoryBytes:1}));
(await import("node:readline")).createInterface({input:process.stdin}).on("line",(line)=>{
  const request=JSON.parse(line);
  const send=()=>console.log(JSON.stringify({id:request.id,status:"ok",inputTypes:[],memoryBytes:1}));
  if(request.id===1) setTimeout(send,150);
  else setTimeout(send,150);
});
"#;
        let (project, _) = fixture(script);
        let started = Instant::now();
        let mut service =
            start_test_service(project.path(), script, Duration::from_millis(500), u64::MAX)
                .expect("ready fake service");
        assert!(
            started.elapsed() < Duration::from_millis(100),
            "warmup must not block startup: {:?}",
            started.elapsed()
        );
        let query_started = Instant::now();
        let result = service
            .query_types(&[], &[], false)
            .expect("ordered warm and caller query responses");
        assert_eq!(result["inputTypes"], json!([]));
        assert!(
            query_started.elapsed() >= Duration::from_millis(100),
            "caller query must preserve the warm project's response order: {:?}",
            query_started.elapsed()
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
    }
}
