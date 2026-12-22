//! Owns the command line: which command an argument list selects.

mod auth;
mod capture;
mod comment;
mod compare;
mod desktop;
mod expand;
mod help;
mod map;
mod model;
mod options;
mod run;
mod saved_run;
mod scan;
mod version;
mod view;

#[cfg(feature = "source-edit")]
use crate::source_edit;
use crate::{
    archive, compiler_oracle, design_audit, layout_boxes, live, mcp, message_source,
    ports::{Reply, failure},
    replay, typescript,
};
use options::Failure;
use serde_json::{Value, json};
use std::{
    ffi::{OsStr, OsString},
    fs,
    path::Path,
};

pub(crate) fn run_with(mut args: Vec<OsString>) -> Reply {
    select_offline_mode(&mut args);
    let Some((command, tail)) = args.split_first() else {
        return Ok(help());
    };
    match (command.to_str(), tail) {
        (Some("--help" | "-h" | "help"), []) => Ok(help()),
        (Some("--version" | "-V"), []) => Ok(version::version()),
        (Some("toolchains"), []) => Ok(compiler_oracle::probe_all_toolchains_json()),
        (Some("history"), []) => archive::history(),
        (Some("mcp"), []) => {
            mcp::serve()?;
            Ok(Value::Null)
        }
        (Some("live-owner"), []) => live::owner(),
        (Some("live"), [request]) => live::command(&parse_request(command, request)?),
        #[cfg(feature = "source-edit")]
        (Some("source-edit"), [request]) => source_edit::command(&parse_request(command, request)?),
        (Some("model"), _) => model::model_command(tail),
        (Some("map"), _) => map::map_command(tail),
        (Some("run"), _) => run::run_command(tail),
        (Some("scan"), _) => scan::scan_command(tail),
        (Some("expand"), _) => expand::expand_command(tail),
        (Some("message-source"), _) => message_source::command(tail),
        (Some("layout-boxes"), _) => layout_boxes::layout_boxes_command(tail),
        (Some("audit"), _) => design_audit::command(tail),
        (Some("auth"), _) => auth::auth_command(tail),
        (Some("comment"), _) => comment::comment_command(tail),
        (Some("diff"), _) => compare::diff_command(tail),
        (Some("open" | "serve"), _) => view::view_command(command, tail),
        (Some("desktop"), _) => desktop::launch_desktop(tail),
        (Some("update"), _) => version::update_command(tail),
        (Some("show"), _) => saved_run::show_command(tail),
        (Some("prune"), _) => saved_run::prune_command(tail),
        (Some("inspect"), [run, selection]) => {
            saved_run::inspect_command(Path::new(run), selection)
        }
        (Some("recheck"), _) => capture::recheck_command(tail),
        (Some("transitions"), _) => capture::transitions_command(tail),
        (Some("replay"), [project, manifest, plan, rest @ ..]) => capture::replay_command(
            Path::new(project),
            Path::new(manifest),
            Path::new(plan),
            rest,
        ),
        (Some("replay-report"), [manifest, plan, out]) => {
            replay::summarize(Path::new(manifest), Path::new(plan), Path::new(out))
        }
        (Some("exercise"), [project, manifest, rest @ ..]) => {
            capture::exercise_command(Path::new(project), Path::new(manifest), rest)
        }
        (Some("check-ts"), [project]) => typescript::scan(Path::new(project)),
        (Some("plan"), [fixture]) => plan_fixture(Path::new(fixture)),
        (_, [_]) => Err(failure(2, "unknown command")),
        _ => Err(failure(
            2,
            "expected live REQUEST_JSON, inspect RUN_DIRECTORY SELECTION_JSON, map PROJECT, scan PROJECT MANIFEST, run PROJECT MANIFEST [OUTPUT], history, open, replay PROJECT MANIFEST PLAN_REPORT [OUTPUT], replay-report MANIFEST PLAN_REPORT OUTPUT, exercise PROJECT MANIFEST OUTPUT PORT, mcp, plan FIXTURE, or check-ts PROJECT",
        )),
    }
}

fn help() -> Value {
    json!({ "__rawStdout": help::cli_help() })
}

/// `--offline` applies to every command that reads remote resources: only cached copies are
/// replayed, and nothing is requested from the network (#935).
fn select_offline_mode(args: &mut Vec<OsString>) {
    let has = |option: &str| args.iter().any(|arg| arg == option);
    if has("--offline") || (has("--all-screens") && !has("--no-execute")) {
        dui_built_css::remote::set_offline(true);
        args.retain(|arg| arg != "--offline");
    }
}

fn parse_request(command: &OsStr, request: &OsStr) -> Result<Value, Failure> {
    request
        .to_str()
        .and_then(|s| serde_json::from_str(s).ok())
        .ok_or_else(|| {
            failure(
                2,
                &format!("expected {} REQUEST_JSON", command.to_string_lossy()),
            )
        })
}

fn plan_fixture(path: &Path) -> Reply {
    let data = fs::read(path).map_err(|_| failure(2, "cannot read fixture"))?;
    let fixture = serde_json::from_slice(&data).map_err(|e| failure(2, &e.to_string()))?;
    let jobs = dui_core::plan(&fixture).map_err(|e| failure(2, e))?;
    Ok(json!({"jobs":jobs}))
}
