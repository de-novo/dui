//! Each phase is a direct child of the supervisor. The shared CPU budget and
//! wall backstop therefore cover the walk, library and fragment expansion
//! without leaving an unsupervised Node grandchild when a limit is reached.
use super::{
    GraphqlProofMap, GraphqlResponseProof, ObservedGraphqlRequest, assemble, clipped_error, scan,
};
use crate::browserless_execution::node_program;
use dui_render_browserless::budget::{self, ProcessBudget};
use serde_json::{Value, json};
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::{Command, ExitCode, Stdio},
    time::{Duration, Instant},
};

const COMMAND: &str = "__dui_graphql_proof";
const LIMIT: Duration = Duration::from_secs(10);
const LABEL: &str = "GraphQL response shape proof";
type Request = (String, ObservedGraphqlRequest);
type Rows = Vec<Result<GraphqlResponseProof, String>>;

fn prepare(root: &Path, requests: &[Request]) -> Result<Value, String> {
    let mut candidates = scan::candidates(root)?;
    let schemas = candidates
        .iter_mut()
        .map(|c| c.source.take())
        .collect::<Vec<_>>();
    Ok(
        json!({"schemas":schemas,"origins":candidates,"queries":requests.iter().map(|(_,q)|&q.query).collect::<Vec<_>>()}),
    )
}

fn read(path: &Path) -> Result<Value, String> {
    let bytes = fs::read(path).map_err(|e| e.to_string())?;
    serde_json::from_slice(&bytes)
        .map_err(|e| format!("shape proof helper returned invalid JSON: {e}"))
}

fn execute(request_file: &Path, validation: Option<PathBuf>) -> Result<(), String> {
    let bytes = fs::read(request_file).map_err(|e| e.to_string())?;
    let (root, requests): (PathBuf, Vec<Request>) =
        serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
    let stdout = std::io::stdout().lock();
    if let Some(path) = validation {
        let mut answers = assemble(read(&path)?, &requests)?;
        let rows: Rows = requests
            .iter()
            .map(|key| {
                answers.remove(key).unwrap_or_else(|| {
                    Err("shape proof helper omitted this operation result".into())
                })
            })
            .collect();
        serde_json::to_writer(stdout, &rows)
    } else {
        serde_json::to_writer(stdout, &prepare(&root, &requests)?)
    }
    .map_err(|e| e.to_string())
}

pub(crate) fn child() -> Option<ExitCode> {
    let mut args = env::args_os().skip(1);
    if args.next()?.to_str() != Some(COMMAND) {
        return None;
    }
    let file = PathBuf::from(args.next()?);
    Some(match execute(&file, args.next().map(PathBuf::from)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprint!("{error}");
            ExitCode::FAILURE
        }
    })
}

struct Supervisor {
    dir: tempfile::TempDir,
    spent: Duration,
    started: Instant,
}
impl Supervisor {
    fn new() -> Result<Self, String> {
        let dir = tempfile::tempdir()
            .map_err(|e| format!("shape proof temporary directory could not be created: {e}"))?;
        fs::write(
            dir.path().join("proof.mjs"),
            include_str!(concat!(env!("OUT_DIR"), "/graphql-shape-proof.mjs")),
        )
        .map_err(|e| format!("shape proof helper could not be written: {e}"))?;
        Ok(Self {
            dir,
            spent: Duration::ZERO,
            started: Instant::now(),
        })
    }
    fn file(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }
    fn check_budget(&self) -> Result<(), String> {
        let usage = budget::Usage {
            cpu: self.spent,
            rss: None,
        };
        if let Some(hit) =
            budget::exceeded(&usage, ProcessBudget::cpu(LIMIT), self.started.elapsed())
        {
            return Err(format!("{hit} ({LABEL})"));
        }
        Ok(())
    }

    fn run(&mut self, cmd: &mut Command, output: &str, library: bool) -> Result<(), String> {
        self.check_budget()?;
        let stderr = self.file("stderr");
        let create = |path: &Path| fs::File::create(path).map_err(|e| e.to_string());
        let wall = ProcessBudget::cpu(LIMIT)
            .wall_backstop
            .saturating_sub(self.started.elapsed());
        let budget =
            ProcessBudget::cpu(LIMIT.saturating_sub(self.spent)).with_wall_backstop(Some(wall));
        let mut child = cmd
            .stdin(Stdio::null())
            .stdout(create(&self.file(output))?)
            .stderr(create(&stderr)?)
            .spawn()
            .map_err(|e| e.to_string())?;
        let _guard = crate::interrupt::kill_on_interrupt(child.id());
        let usage = match budget::wait_within(&mut child, budget, None) {
            Ok(Ok(usage)) => usage,
            Ok(Err(hit)) => return Err(format!("{hit} ({LABEL})")),
            Err(error) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(error.to_string());
            }
        };
        self.spent += usage.cpu;
        self.check_budget()?;
        let status = child.wait().map_err(|e| e.to_string())?;
        if !status.success() {
            let error = clipped_error(&fs::read(stderr).unwrap_or_default());
            return Err(if library || status.code() != Some(1) || error.is_empty() {
                format!("shape proof helper failed with status {status}: {error}")
            } else {
                error
            });
        }
        Ok(())
    }
    fn validate(&mut self) -> Result<(), String> {
        let mut node = Command::new(node_program());
        node.arg(self.file("proof.mjs"))
            .arg(self.file("input.json"));
        self.run(&mut node, "validation.json", true)
    }
}
pub(super) fn bounded(root: &Path, requests: &[Request]) -> Result<GraphqlProofMap, String> {
    let root = root
        .to_str()
        .ok_or("project root path is not valid Unicode")?;
    let mut supervisor = Supervisor::new()?;
    let input = supervisor.file("requests.json");
    let bytes = serde_json::to_vec(&(root, requests))
        .map_err(|e| format!("shape proof input could not be serialized: {e}"))?;
    fs::write(&input, bytes).map_err(|e| format!("shape proof input could not be written: {e}"))?;
    let exe = env::current_exe().map_err(|e| e.to_string())?;
    let mut phase = Command::new(exe);
    phase.arg(COMMAND).arg(&input);
    supervisor.run(&mut phase, "input.json", false)?;
    supervisor.validate()?;
    phase.arg(supervisor.file("validation.json"));
    supervisor.run(&mut phase, "answers.json", false)?;
    let rows: Rows = serde_json::from_value(read(&supervisor.file("answers.json"))?)
        .map_err(|e| e.to_string())?;
    if rows.len() != requests.len() {
        return Err("shape proof helper omitted this operation result".into());
    }
    Ok(requests.iter().cloned().zip(rows).collect())
}

#[cfg(test)]
pub(super) fn fixture(root: &Path, requests: &[Request]) -> Result<GraphqlProofMap, String> {
    let mut supervisor = Supervisor::new()?;
    fs::write(
        supervisor.file("input.json"),
        prepare(root, requests)?.to_string(),
    )
    .map_err(|e| e.to_string())?;
    supervisor.validate()?;
    assemble(read(&supervisor.file("validation.json"))?, requests)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn validator_shares_the_elapsed_backstop() {
        let mut supervisor = Supervisor::new().expect("supervisor");
        supervisor.started = Instant::now() - ProcessBudget::cpu(LIMIT).wall_backstop;
        fs::write(
            supervisor.file("input.json"),
            r#"{"queries":[],"schemas":[],"origins":[]}"#,
        )
        .expect("requests");
        let result = supervisor.validate().expect_err("expired before launch");
        assert!(result.contains("wall-clock backstop"), "{result}");
    }

    #[test]
    fn escaped_introspection_keys_preserve_conflicting_evidence() {
        let mut host = Supervisor::new().expect("host");
        let input =
            json!({"schemas":[{"sdl":"type Query { value: Int }"}],"queries":[],"origins":[]});
        fs::write(host.file("input.json"), input.to_string()).expect("input");
        host.validate().expect("introspect");
        let result = read(&host.file("validation.json")).expect("output");
        let schema = &result["schemas"][0]["types"];
        assert!(schema.is_object());
        let project = tempfile::tempdir().expect("project");
        fs::write(project.path().join("a"), "type Query { value: String }").expect("sdl");
        let query = (
            "POST".into(),
            ObservedGraphqlRequest {
                query: "{value}".into(),
                operation_name: None,
            },
        );
        for key in [r"__schema", r"\u005f_schema"] {
            let body = format!(
                r#"{{"extensions":{}0{},"data":{{"{key}":{schema}}}}}"#,
                "[".repeat(160),
                "]".repeat(160)
            );
            fs::write(project.path().join("b"), body).expect("introspection");
            let proofs = fixture(project.path(), std::slice::from_ref(&query)).expect("proof");
            assert_eq!(
                proofs[&query].as_ref().err().map(String::as_str),
                Some(
                    "2 GraphQL schema candidates validate the operation document and differ in its answer"
                )
            );
        }
    }
}
