//! Keep the project walk, GraphQL library and operation expansion under one
//! CPU budget. A repeated fragment can expand much further than its input.
use super::{
    GraphqlProofMap, GraphqlResponseProof, ObservedGraphqlRequest, clipped_error, run_shape_proof,
};
use crate::browserless_execution::run_bounded;
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::{Command, ExitCode},
    time::Duration,
};

const COMMAND: &str = "__dui_graphql_proof";
type Request = (String, ObservedGraphqlRequest);
type Results = Result<Vec<Result<GraphqlResponseProof, String>>, String>;

pub(crate) fn child() -> Option<ExitCode> {
    let mut args = env::args_os().skip(1);
    if args.next()?.to_str() != Some(COMMAND) {
        return None;
    }
    let input = PathBuf::from(args.next()?);
    let result = execute(&input);
    Some(
        if serde_json::to_writer(std::io::stdout().lock(), &result).is_ok() {
            ExitCode::SUCCESS
        } else {
            ExitCode::FAILURE
        },
    )
}

fn execute(file: &Path) -> Results {
    let bytes = fs::read(file).map_err(|e| e.to_string())?;
    let (root, requests): (PathBuf, Vec<Request>) =
        serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
    let mut results = run_shape_proof(&root, &requests)?;
    Ok(requests
        .iter()
        .map(|key| {
            results
                .remove(key)
                .unwrap_or_else(|| Err("shape proof helper omitted this operation result".into()))
        })
        .collect())
}

pub(super) fn bounded(root: &Path, requests: &[Request]) -> Result<GraphqlProofMap, String> {
    let root = root
        .to_str()
        .ok_or("project root path is not valid Unicode")?;
    let dir = tempfile::tempdir()
        .map_err(|e| format!("shape proof temporary directory could not be created: {e}"))?;
    let file = dir.path().join("requests.json");
    let bytes = serde_json::to_vec(&(root, requests))
        .map_err(|e| format!("shape proof input could not be serialized: {e}"))?;
    fs::write(&file, bytes).map_err(|e| format!("shape proof input could not be written: {e}"))?;
    let mut command = Command::new(env::current_exe().map_err(|e| e.to_string())?);
    command.arg(COMMAND).arg(file);
    let out = run_bounded(
        &mut command,
        Duration::from_secs(10),
        "GraphQL response shape proof",
    )?;
    if !out.status.success() {
        return Err(format!(
            "shape proof helper failed with status {}: {}",
            out.status,
            clipped_error(&out.stderr)
        ));
    }
    let rows = serde_json::from_slice::<Results>(&out.stdout)
        .map_err(|e| format!("shape proof helper returned invalid JSON: {e}"))??;
    if rows.len() != requests.len() {
        return Err("shape proof helper omitted this operation result".into());
    }
    Ok(requests.iter().cloned().zip(rows).collect())
}
