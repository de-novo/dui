use crate::{Reply, analysis, archive, archive::Capture, failure, replay};
use serde_json::{Value, json};
use std::{
    io::{self, BufRead, Write},
    path::Path,
};
fn schema(names: &[&str]) -> Value {
    let properties: serde_json::Map<String, Value> = names
        .iter()
        .map(|name| (name.to_string(), json!({"type":"string"})))
        .collect();
    json!({"type":"object","additionalProperties":false,"properties":properties,"required":names})
}
fn capture_schema(required: &[&str], with_force: bool) -> Value {
    let mut value = schema(required);
    value["properties"]["output"] = json!({"type":"string"});
    if with_force {
        value["properties"]["force"] = json!({"type":"boolean"});
    }
    value
}
fn map_tool() -> Value {
    let mut inputs = schema(&["project"]);
    inputs["properties"]["entry"] = json!({"type":"string"});
    inputs["properties"]["capture"] = json!({"type":"boolean","default":false});
    json!({"name":"map","description":"Map project screens and relations. Supply entry for a TSX source map, or capture for pixel verification.","inputSchema":inputs})
}
fn recheck_tool() -> Value {
    let mut inputs = schema(&["run", "project"]);
    inputs["properties"]["manifest"] = json!({"type":"string"});
    json!({"name":"recheck","description":"Re-render only unsuccessful cells from an archived run using the current project","inputSchema":inputs})
}
#[cfg(feature = "source-edit")]
fn source_edit_tool() -> Value {
    let mut inputs = schema(&["op", "project", "entry", "before", "after"]);
    inputs["properties"]["op"] = json!({"enum":["preview","apply"]});
    inputs["properties"]["token"] = json!({"type":"string"});
    inputs["properties"]["target"] = json!({
        "type":"object","additionalProperties":false,
        "description":"For repeated labels, provide the entry file SHA-256 and the text node’s half-open UTF-8 byte range from the same source model.",
        "required":["sha256","start","end"],
        "properties":{
            "sha256":{"type":"string","pattern":"^[a-f0-9]{64}$"},
            "start":{"type":"integer","minimum":0},
            "end":{"type":"integer","minimum":1}
        }
    });
    json!({"name":"source_edit","description":"Preview one plain JSX text child in a project-relative TSX entry on Unix. Supply target for repeated text. Only apply with the reviewed preview token writes source and verifies a fresh source model.","inputSchema":inputs})
}
fn live_tool() -> Value {
    json!({
        "name":"live",
        "description":"Open one archived cell, inspect its running controls, set/reset one value with a visible text assertion, measure and resize a mounted web viewport or CSS query container, sample a size interval, fill a web text field, save the revision, or close the session. Open requires project, run, cell and requestId; manifest is optional for map captures. Edits require session, cell, slot, instance, expectedRevision, requestId and expect.",
        "inputSchema":{
            "type":"object","required":["op"],"additionalProperties":false,
            "properties":{
                "op":{"enum":["open","inspect","frame","layout","resize","sample","fill","set","reset","save","close"]},
                "project":{"type":"string"},"manifest":{"type":"string"},"run":{"type":"string"},
                "session":{"type":"string"},"requestId":{"type":"string"},
                "cell":{"type":"object","required":["state","width"],"properties":{"state":{"type":"string"},"width":{"type":"integer","minimum":1}}},
                "expectedRevision":{"type":"integer","minimum":0},
                "axis":{"enum":["width","height"]},"min":{"type":"integer","minimum":1},"max":{"type":"integer","maximum":crate::live::MAX_LAYOUT_SIZE},"budget":{"type":"integer","minimum":2,"maximum":crate::live::MAX_LAYOUT_SAMPLES},
                "width":{"type":"integer","minimum":1,"maximum":crate::live::MAX_LAYOUT_SIZE},"height":{"type":"integer","minimum":1,"maximum":crate::live::MAX_LAYOUT_SIZE},"container":{"type":"integer","minimum":1},"field":{"type":"integer","minimum":1},"text":{"type":"string"},
                "slot":{"type":"string"},"instance":{"type":"string"},"value":{},
                "expect":{"type":"object","properties":{"selector":{"type":"string"},"text":{"type":"string"},"label":{"type":"string"},"checked":{"type":"boolean"}}}
            }
        }
    })
}
fn tools() -> Value {
    let mut result = json!({"tools":[recheck_tool(),{"name":"inspect","description":"Inspect committed state observations in one archived cell; optionally validate a proposed value","inputSchema":{"type":"object","additionalProperties":false,"required":["directory","selection"],"properties":{"directory":{"type":"string"},"selection":{"type":"object","required":["state","width"],"additionalProperties":false,"properties":{"state":{"type":"string"},"width":{"type":"integer","minimum":1},"slot":{"type":"string"},"instance":{"type":"string"},"value":{}}}}}},{"name":"diff","description":"Compare two captures (by directories or by git branch names via SQLite) and list only added, removed, or changed cells with changed source files and pixel-diff metrics","inputSchema":{"type":"object","additionalProperties":false,"properties":{"before":{"type":"string"},"after":{"type":"string"},"baseBranch":{"type":"string"},"headBranch":{"type":"string"},"project":{"type":"string"},"overlayDir":{"type":"string"},"regressionsOnly":{"type":"boolean","description":"Return only newly failing verification checks and their comparison counts"}}}},{"name":"transitions","description":"Replay screen/state transition actions from initial state in Chromium and mark edges as extracted, inferred, or verified","inputSchema":{"type":"object","additionalProperties":false,"required":["project","manifest"],"properties":{"project":{"type":"string"},"manifest":{"type":"string"},"runDir":{"type":"string"}}}},{"name":"comment_add","description":"Attach a review comment to a screen, state, width/cell, or transition stored in ~/.dui/dui.db","inputSchema":{"type":"object","required":["target","body"],"properties":{"run":{"type":"string"},"projectId":{"type":"string"},"runId":{"type":"string"},"author":{"type":"string"},"body":{"type":"string"},"target":{"type":"object","required":["kind"],"properties":{"kind":{"enum":["screen","state","cell","width","transition","edge"]},"path":{"type":"string"},"state":{"type":"string"},"width":{"type":"integer","minimum":1},"to":{"type":"string"}}}}}},{"name":"comment_list","description":"List review comments filtered by project, run, status, path, or width","inputSchema":{"type":"object","properties":{"run":{"type":"string"},"projectId":{"type":"string"},"runId":{"type":"string"},"status":{"enum":["open","resolved"]},"path":{"type":"string"},"width":{"type":"integer","minimum":1}}}},{"name":"comment_resolve","description":"Mark an open review comment as resolved","inputSchema":schema(&["id"])},{"name":"comment_reopen","description":"Reopen a resolved review comment","inputSchema":schema(&["id"])},{"name":"audit","description":"Audit run coverage against the 99% goal with planned, captured, verified and captured-renderable counts, gap reasons, and unresolved review comments","inputSchema":{"type":"object","required":["run"],"properties":{"run":{"type":"string"},"goal":{"type":"number","minimum":0,"maximum":100}}}},map_tool(),{"name":"history","description":"List archived captures across local projects, branches and worktrees","inputSchema":schema(&[])},{"name":"prune","description":"Remove unreferenced blobs and optionally cap cache size without breaking listed captures","inputSchema":{"type":"object","additionalProperties":false,"properties":{"maxBytes":{"type":"integer","minimum":0}}}},{"name":"scan","description":"Extract facts from an installed project compiler","inputSchema":schema(&["project","manifest"])},{"name":"run","description":"Build and exercise a Vite application on loopback","inputSchema":capture_schema(&["project","manifest"], true)},{"name":"replay","description":"Render every cell of a saved plan and compare unbound states against independent setter replays","inputSchema":capture_schema(&["project","manifest","plan"], false)},{"name":"replay_report","description":"Verify and summarize saved replay evidence","inputSchema":schema(&["manifest","plan","output"])}]});
    let tools = result["tools"].as_array_mut().expect("tools array");
    #[cfg(feature = "source-edit")]
    tools.insert(0, source_edit_tool());
    tools.insert(0, live_tool());
    result
}

/// The arguments of one tool call.
#[derive(Clone, Copy)]
struct Arguments<'a>(&'a Value);

impl<'a> Arguments<'a> {
    fn path(self, name: &str) -> Result<&'a Path, (i32, String)> {
        self.0[name]
            .as_str()
            .map(Path::new)
            .ok_or((-32602, format!("missing {name}")))
    }

    /// A path the caller may leave out; a value that is no path is an error.
    fn optional_path(self, name: &str) -> Result<Option<&'a Path>, (i32, String)> {
        self.0.get(name).map(|_| self.path(name)).transpose()
    }

    /// A flag that is off when the caller leaves it out.
    fn flag(self, name: &str) -> Result<bool, (i32, String)> {
        self.0.get(name).map_or(Ok(false), |value| {
            value
                .as_bool()
                .ok_or((-32602, format!("{name} must be boolean")))
        })
    }

    fn text(self, name: &str) -> Option<&'a str> {
        self.0[name].as_str().filter(|text| !text.is_empty())
    }
}

fn diff(args: Arguments) -> Result<Reply, (i32, String)> {
    let overlay_dir = args.optional_path("overlayDir")?;
    let mode = crate::diff::mode(args.flag("regressionsOnly")?, overlay_dir);
    Ok(if let Some(base_branch) = args.text("baseBranch") {
        let project = args
            .optional_path("project")?
            .unwrap_or_else(|| Path::new("."));
        crate::diff::compare_branches(project, base_branch, args.text("headBranch"), mode)
    } else {
        crate::diff::compare(args.path("before")?, args.path("after")?, mode)
    })
}

fn map(args: Arguments) -> Result<Reply, (i32, String)> {
    let capture = args.flag("capture")?;
    if args.0.get("entry").is_none() {
        return Ok(crate::screen_map::capture(args.path("project")?, capture));
    }
    if capture {
        return Err((-32602, "entry and capture are mutually exclusive".into()));
    }
    Ok(crate::tsx_map::publish(
        args.path("project")?,
        args.path("entry")?,
    ))
}

fn capture(args: Arguments, replay: bool) -> Result<Reply, (i32, String)> {
    let output = args.optional_path("output")?;
    let action = if replay {
        Capture::Replay(args.path("plan")?, None)
    } else {
        Capture::Run {
            force: args.0["force"].as_bool().unwrap_or(false),
            inventory: None,
        }
    };
    Ok(archive::capture(
        args.path("project")?,
        args.path("manifest")?,
        output,
        action,
    ))
}

/// The answer of the named tool. The outer error is a call no tool can take.
fn call_tool(name: Option<&str>, args: Arguments) -> Result<Reply, (i32, String)> {
    Ok(match name {
        Some("live") => crate::live::command(args.0),
        #[cfg(feature = "source-edit")]
        Some("source_edit") => crate::source_edit::command(args.0),
        Some("recheck") => crate::recheck::run(
            args.path("run")?,
            args.path("project")?,
            args.optional_path("manifest")?,
        ),
        Some("inspect") => {
            crate::inspect::archive(args.path("directory")?, args.0["selection"].clone())
        }
        Some("diff") => diff(args)?,
        Some("transitions") => {
            let run_dir = args.optional_path("runDir")?;
            crate::transition::replay(args.path("project")?, args.path("manifest")?, run_dir)
        }
        Some("comment_add") => crate::comments::add(args.0),
        Some("comment_list") => crate::comments::list(args.0),
        Some("comment_resolve") => crate::comments::resolve(args.0),
        Some("comment_reopen") => crate::comments::reopen(args.0),
        Some("audit") => crate::audit::command(args.0),
        Some("map") => map(args)?,
        Some("scan") => analysis::analyze(args.path("project")?, args.path("manifest")?),
        Some("replay_report") => replay::summarize(
            args.path("manifest")?,
            args.path("plan")?,
            args.path("output")?,
        ),
        Some("history") => archive::history(),
        Some("prune") => archive::prune(args.0["maxBytes"].as_u64()),
        Some("run") => capture(args, false)?,
        Some("replay") => capture(args, true)?,
        _ => return Err((-32602, "unknown tool".into())),
    })
}

fn dispatch(r: &Value) -> Result<Value, (i32, String)> {
    match r["method"].as_str() {
        Some("initialize") => Ok(
            json!({"protocolVersion":"2025-06-18","capabilities":{"tools":{}},"serverInfo":{"name":"dui","version":crate::update::VERSION}}),
        ),
        Some("ping") => Ok(json!({})),
        Some("tools/list") => Ok(tools()),
        Some("tools/call") => {
            let params = &r["params"];
            let result = call_tool(params["name"].as_str(), Arguments(&params["arguments"]))?;
            let (failed, body) = match result {
                Ok(v) => (false, v),
                Err((_, v)) => (true, v),
            };
            Ok(json!({"isError":failed,"content":[{"type":"text","text":body.to_string()}]}))
        }
        _ => Err((-32601, "unknown method".into())),
    }
}
pub fn serve() -> Result<(), (u8, Value)> {
    let mut out = io::stdout().lock();
    for line in io::stdin().lock().lines() {
        let line = line.map_err(|e| failure(3, &e.to_string()))?;
        let request: Value = match serde_json::from_str(&line) {
            Ok(r) => r,
            Err(_) => {
                writeln!(out,"{}",json!({"jsonrpc":"2.0","id":null,"error":{"code":-32700,"message":"invalid JSON"}})).map_err(|e|failure(3,&e.to_string()))?;
                continue;
            }
        };
        let Some(id) = request.get("id") else {
            continue;
        };
        let response = match dispatch(&request) {
            Ok(result) => json!({"jsonrpc":"2.0","id":id,"result":result}),
            Err((code, msg)) => {
                json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":msg}})
            }
        };
        writeln!(out, "{response}")
            .and_then(|_| out.flush())
            .map_err(|e| failure(3, &e.to_string()))?;
    }
    Ok(())
}
