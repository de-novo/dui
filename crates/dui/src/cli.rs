//! Owns the command line: which command an argument list selects and what it runs.

mod desktop;
mod expand;
mod help;
mod options;
mod show;
mod view;

#[cfg(feature = "source-edit")]
use crate::source_edit;
use crate::{
    analysis,
    archive::{self, Capture},
    capture_manifest::manifest_has_explicit_target,
    chromium, comments, compiler_oracle, design_audit, diff, html_map, inspect, layout_boxes, live,
    mcp, message_source, native_capture,
    ports::{Reply, failure},
    recheck, replay, screen_map, transition, tsx_map,
    typescript::scan,
    update, viewer,
};
use desktop::launch_desktop;
use expand::expand_command;
use help::{VIEW_HELP, cli_help};
use serde_json::{Value, json};
use show::show_json_file;
use std::{fs, path::Path};
use view::{ViewParse, parse_view_args};

pub(crate) fn run_with(mut args: Vec<std::ffi::OsString>) -> Reply {
    // `--offline` applies to every command that reads remote resources: only
    // cached copies are replayed, and nothing is requested from the network (#935).
    if args.iter().any(|arg| arg == "--offline")
        || (args.iter().any(|arg| arg == "--all-screens")
            && !args.iter().any(|arg| arg == "--no-execute"))
    {
        dui_built_css::remote::set_offline(true);
        args.retain(|arg| arg != "--offline");
    }
    if args.is_empty()
        || matches!(
            args.as_slice(),
            [flag] if flag == "--help" || flag == "-h" || flag == "help"
        )
    {
        return Ok(json!({ "__rawStdout": cli_help() }));
    }
    if let [cmd] = args.as_slice()
        && cmd == "toolchains"
    {
        return Ok(compiler_oracle::probe_all_toolchains_json());
    }
    if let [cmd] = args.as_slice()
        && cmd == "live-owner"
    {
        return live::owner();
    }
    if let [cmd, request] = args.as_slice() {
        let parse = || {
            request
                .to_str()
                .and_then(|s| serde_json::from_str(s).ok())
                .ok_or_else(|| {
                    failure(
                        2,
                        &format!("expected {} REQUEST_JSON", cmd.to_string_lossy()),
                    )
                })
        };
        match cmd.to_str() {
            Some("live") => return live::command(&parse()?),
            #[cfg(feature = "source-edit")]
            Some("source-edit") => return source_edit::command(&parse()?),
            _ => {}
        }
    }
    if let [cmd, rest @ ..] = args.as_slice()
        && cmd == "model"
    {
        let usage = "expected model PROJECT ENTRY.tsx [--built-css FILE [--viewport-width PX] [--root-attribute NAME=VALUE]]";
        let [project, entry, options @ ..] = rest else {
            return Err(failure(2, usage));
        };
        let mut css = None;
        let mut width = None;
        let mut root_attribute = None;
        for pair in options.chunks(2) {
            match pair {
                [flag, path] if flag == "--built-css" && css.is_none() => {
                    css = Some(Path::new(path))
                }
                [flag, raw] if flag == "--root-attribute" && root_attribute.is_none() => {
                    root_attribute = Some(
                        raw.to_str()
                            .and_then(|s| s.split_once('='))
                            .ok_or_else(|| failure(2, "expected root attribute NAME=VALUE"))?,
                    );
                }
                [flag, raw] if flag == "--viewport-width" && width.is_none() => {
                    width = Some(
                        raw.to_str()
                            .and_then(|s| s.parse::<u32>().ok())
                            .filter(|w| *w > 0)
                            .ok_or_else(|| {
                                failure(2, "expected a positive viewport width in CSS pixels")
                            })?,
                    );
                }
                _ => return Err(failure(2, usage)),
            }
        }
        let mut semantic_service = tsx_map::start_semantic_service(Path::new(project));
        let model = dui_lang_typescript::extract_in_context_with_oracle(
            Path::new(project),
            Path::new(entry),
            css,
            width,
            root_attribute,
            semantic_service.as_deref_mut(),
        )
        .map_err(|reason| failure(2, &reason))?;
        let raw = model
            .to_json()
            .map_err(|error| failure(3, &error.to_string()))?;
        return Ok(json!({ "__rawStdout": raw }));
    }
    if let [cmd, all @ ..] = args.as_slice()
        && cmd == "map"
    {
        // Maps plan screens, states and widths without starting a browser; `--capture` captures
        // every planned cell (docs/en/web-viewer.md#shared-screen-maps, AGENTS.md#never).
        // `--no-capture` states the default.
        let capture = all.iter().any(|a| a == "--capture");
        let rest: Vec<_> = all
            .iter()
            .filter(|a| *a != "--capture" && *a != "--no-capture" && *a != "--no-execute")
            .cloned()
            .collect();
        let (rest, directory_scope) = match rest.as_slice() {
            [args @ .., last]
                if last == "--direct-only"
                    && matches!(args, [flag, _] | [_, flag, _] if flag == "--html-dir") =>
            {
                (args, dui_lang_html::DirectoryScope::Direct)
            }
            args if args.iter().any(|arg| arg == "--direct-only") => {
                return Err(failure(
                    2,
                    "expected map [PROJECT] --html-dir DIR --direct-only",
                ));
            }
            args => (args, dui_lang_html::DirectoryScope::Recursive),
        };
        return match rest {
            [cmd, source, recordings] if cmd == "attach" => {
                native_capture::attach(Path::new(source), Path::new(recordings))
            }
            [cmd, ..] if cmd == "attach" => {
                Err(failure(2, "expected map attach SOURCE_RUN RECORDINGS_JSON"))
            }
            [] => screen_map::capture(Path::new("."), capture),
            [root]
                if root != "--url"
                    && root != "--entry"
                    && root != "--build-dir"
                    && root != "--html-dir" =>
            {
                screen_map::capture(Path::new(root), capture)
            }
            [flag, raw] | [_, flag, raw] if flag == "--html-dir" => {
                if capture {
                    return Err(failure(
                        2,
                        "--html-dir selects local documents and cannot be used with --capture",
                    ));
                }
                let project = if rest.len() == 3 {
                    Path::new(&rest[0])
                } else {
                    Path::new(".")
                };
                html_map::publish_directory(project, Path::new(raw), directory_scope)
            }
            [flag, raw] | [_, flag, raw] if flag == "--entry" => {
                if capture {
                    return Err(failure(
                        2,
                        "--entry maps TSX source; use --capture with a runnable project",
                    ));
                }
                let project = if rest.len() == 3 {
                    Path::new(&rest[0])
                } else {
                    Path::new(".")
                };
                tsx_map::publish(project, Path::new(raw))
            }
            [flag, raw] | [_, flag, raw] if flag == "--url" || flag == "--build-dir" => {
                let project = if rest.len() == 3 {
                    Path::new(&rest[0])
                } else {
                    Path::new(".")
                };
                let target = if flag == "--build-dir" {
                    screen_map::WebTarget::BuildDir(Path::new(raw))
                } else {
                    screen_map::WebTarget::Url(
                        raw.to_str()
                            .ok_or_else(|| failure(2, "expected a UTF-8 URL"))?,
                    )
                };
                screen_map::capture_target(project, Some(target), capture)
            }
            _ => Err(failure(
                2,
                "expected map [PROJECT] [--entry ENTRY.tsx | --html-dir DIR [--direct-only] | --url URL | --build-dir DIR] [--capture]",
            )),
        };
    }
    if let [flag] = args.as_slice()
        && (flag == "--version" || flag == "-V")
    {
        let mut info = json!({
            "name": "dui",
            "version": update::VERSION,
            "tag": update::release_tag(),
        });
        if !cfg!(feature = "source-edit") {
            info["sourceEdit"] = json!(false);
        }
        return Ok(info);
    }
    if let [cmd, tail @ ..] = args.as_slice()
        && cmd == "update"
    {
        let mut check_only = false;
        let mut repo_override: Option<String> = None;
        let mut requested_tag: Option<String> = None;
        let mut install_dir: Option<std::path::PathBuf> = None;
        let mut iter = tail.iter();
        while let Some(arg) = iter.next() {
            if arg == "--check" {
                check_only = true;
            } else if arg == "--repo" {
                let Some(v) = iter.next().and_then(|s| s.to_str()) else {
                    return Err(failure(2, "missing value for --repo"));
                };
                repo_override = Some(v.to_owned());
            } else if arg == "--tag" {
                let Some(v) = iter.next().and_then(|s| s.to_str()) else {
                    return Err(failure(2, "missing value for --tag"));
                };
                requested_tag = Some(v.to_owned());
            } else if arg == "--install-dir" {
                let Some(v) = iter.next() else {
                    return Err(failure(2, "missing value for --install-dir"));
                };
                install_dir = Some(std::path::PathBuf::from(v));
            } else {
                return Err(failure(
                    2,
                    "expected update [--check] [--tag TAG] [--repo URL] [--install-dir DIR]",
                ));
            }
        }
        let repo = update::repo_url(repo_override.as_deref());
        return if check_only {
            update::check(&repo)
        } else if !cfg!(feature = "source-edit") {
            Err(failure(
                2,
                "viewer-only builds require reinstalling with DUI_VIEWER_ONLY=1",
            ))
        } else {
            update::apply(&repo, requested_tag.as_deref(), install_dir.as_deref())
        };
    }
    if let [cmd] = args.as_slice()
        && cmd == "history"
    {
        return archive::history();
    }
    if let [cmd, tail @ ..] = args.as_slice()
        && (cmd == "open" || cmd == "serve")
    {
        match parse_view_args(cmd, tail)? {
            ViewParse::Help => return Ok(json!({ "__rawStdout": VIEW_HELP })),
            ViewParse::Run(invocation) => {
                return viewer::serve(
                    invocation.run_dirs,
                    invocation.viewer,
                    invocation.port,
                    invocation.open_browser,
                    invocation.execution_enabled,
                );
            }
        }
    }
    if let [cmd, manifest, plan, out] = args.as_slice()
        && cmd == "replay-report"
    {
        return replay::summarize(Path::new(manifest), Path::new(plan), Path::new(out));
    }
    if let [cmd, project, manifest, plan] = args.as_slice()
        && cmd == "replay"
    {
        return archive::capture(
            Path::new(project),
            Path::new(manifest),
            None,
            Capture::Replay(Path::new(plan), None),
        );
    }
    if let [cmd, project, manifest, plan, out, tail @ ..] = args.as_slice()
        && cmd == "replay"
    {
        let port = match tail {
            [] => None,
            [p] => Some(
                p.to_str()
                    .and_then(|s| s.parse().ok())
                    .ok_or_else(|| failure(2, "invalid port"))?,
            ),
            _ => return Err(failure(2, "unexpected arguments")),
        };
        return archive::capture(
            Path::new(project),
            Path::new(manifest),
            Some(Path::new(out)),
            Capture::Replay(Path::new(plan), port),
        );
    }
    if let [cmd] = args.as_slice()
        && cmd == "mcp"
    {
        mcp::serve()?;
        return Ok(Value::Null);
    }
    if let [cmd, tail @ ..] = args.as_slice()
        && cmd == "show"
    {
        return match tail {
            [file] => show_json_file(Path::new(file)),
            [run_dir, file] => show_json_file(&Path::new(run_dir).join(file)),
            _ => Err(failure(2, "expected show FILE | RUN_DIR FILE")),
        };
    }
    if let [cmd, tail @ ..] = args.as_slice()
        && cmd == "expand"
    {
        return expand_command(tail);
    }
    if let [cmd, tail @ ..] = args.as_slice()
        && cmd == "message-source"
    {
        return message_source::command(tail);
    }
    if let [cmd, tail @ ..] = args.as_slice()
        && cmd == "layout-boxes"
    {
        return layout_boxes::layout_boxes_command(tail);
    }
    if let [cmd, tail @ ..] = args.as_slice()
        && cmd == "audit"
    {
        return design_audit::command(tail);
    }
    if let [cmd, tail @ ..] = args.as_slice()
        && cmd == "auth"
    {
        let Some((sub, rest)) = tail.split_first() else {
            return Err(failure(
                2,
                "expected auth login URL [--out FILE] [--wait-url PATTERN] [--timeout SECS] [--headless]",
            ));
        };
        if sub != "login" {
            return Err(failure(2, "expected auth login URL ..."));
        }
        let mut url: Option<String> = None;
        let mut out_path = std::path::PathBuf::from(".dui-auth-state.json");
        let mut wait_url: Option<String> = None;
        let mut timeout_secs: u64 = 300;
        let mut headless = false;
        let mut iter = rest.iter();
        while let Some(arg) = iter.next() {
            if arg == "--out" {
                let Some(val) = iter.next() else {
                    return Err(failure(2, "missing value for --out"));
                };
                out_path = std::path::PathBuf::from(val);
            } else if arg == "--wait-url" {
                let Some(val) = iter.next().and_then(|v| v.to_str()) else {
                    return Err(failure(2, "missing value for --wait-url"));
                };
                wait_url = Some(val.to_owned());
            } else if arg == "--timeout" {
                let Some(val) = iter.next().and_then(|v| v.to_str()) else {
                    return Err(failure(2, "missing value for --timeout"));
                };
                timeout_secs = val
                    .parse::<u64>()
                    .map_err(|_| failure(2, "invalid --timeout seconds"))?;
            } else if arg == "--headless" {
                headless = true;
            } else if url.is_none() {
                url = Some(
                    arg.to_str()
                        .ok_or_else(|| failure(2, "invalid UTF-8 login URL"))?
                        .to_owned(),
                );
            } else {
                return Err(failure(2, "unexpected argument for auth login"));
            }
        }
        let raw_url = url.ok_or_else(|| {
            failure(
                2,
                "expected auth login URL [--out FILE] [--wait-url PATTERN] [--timeout SECS] [--headless]",
            )
        })?;
        let valid_url = dui_core::auth::validate_login_url(&raw_url).map_err(|e| failure(2, e))?;
        let exe = chromium::executable();
        let captured = chromium::capture_login_session(
            &exe,
            &valid_url,
            wait_url.as_deref(),
            std::time::Duration::from_secs(timeout_secs.max(1)),
            headless,
        )
        .map_err(|e| failure(3, &e.to_string()))?;
        if let Some(parent) = out_path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent).map_err(|e| failure(3, &e.to_string()))?;
        }
        let body = serde_json::to_vec_pretty(&captured.storage_state)
            .map_err(|e| failure(3, &e.to_string()))?;
        std::fs::write(&out_path, body).map_err(|e| failure(3, &e.to_string()))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&out_path, std::fs::Permissions::from_mode(0o600));
        }
        let abs_out = out_path.canonicalize().unwrap_or(out_path);
        return Ok(json!({
            "status": "ok",
            "output": abs_out,
            "url": captured.url,
            "origin": captured.origin,
            "cookies": captured.cookies_count,
            "localStorage": captured.local_storage_count,
            "sessionStorage": captured.session_storage_count,
        }));
    }
    if let [cmd, tail @ ..] = args.as_slice()
        && cmd == "desktop"
    {
        return launch_desktop(tail);
    }
    if let [cmd, tail @ ..] = args.as_slice()
        && cmd == "comment"
    {
        return match tail {
            [sub, payload] if sub == "add" => {
                let raw = payload
                    .to_str()
                    .ok_or_else(|| failure(2, "invalid UTF-8 comment JSON"))?;
                let parsed: Value = serde_json::from_str(raw)
                    .map_err(|e| failure(2, &format!("invalid comment JSON: {e}")))?;
                comments::add(&parsed)
            }
            [sub] if sub == "list" => comments::list(&json!({})),
            [sub, payload] if sub == "list" => {
                let raw = payload
                    .to_str()
                    .ok_or_else(|| failure(2, "invalid UTF-8 filter JSON"))?;
                let parsed: Value = serde_json::from_str(raw)
                    .map_err(|e| failure(2, &format!("invalid filter JSON: {e}")))?;
                comments::list(&parsed)
            }
            [sub, id] if sub == "resolve" => {
                let id_str = id
                    .to_str()
                    .ok_or_else(|| failure(2, "invalid comment id"))?;
                comments::resolve(&json!({ "id": id_str }))
            }
            [sub, id] if sub == "reopen" => {
                let id_str = id
                    .to_str()
                    .ok_or_else(|| failure(2, "invalid comment id"))?;
                comments::reopen(&json!({ "id": id_str }))
            }
            _ => Err(failure(
                2,
                "expected comment <add JSON | list [JSON] | resolve ID | reopen ID>",
            )),
        };
    }
    if let [cmd, tail @ ..] = args.as_slice()
        && cmd == "transitions"
    {
        let (root, spec, run_dir) = match tail {
            [root, spec] => (Path::new(root), Path::new(spec), None),
            [root, spec, run_dir] => (Path::new(root), Path::new(spec), Some(Path::new(run_dir))),
            _ => {
                return Err(failure(
                    2,
                    "expected transitions PROJECT MANIFEST [RUN_DIR]",
                ));
            }
        };
        return transition::replay(root, spec, run_dir);
    }
    if let [cmd, tail @ ..] = args.as_slice()
        && cmd == "diff"
    {
        let mut overlay_dir: Option<&Path> = None;
        let mut base_branch: Option<&str> = None;
        let mut head_branch: Option<&str> = None;
        let mut project_dir: Option<&Path> = None;
        let mut markdown_mode = false;
        let mut regressions_only = false;
        let mut positional = Vec::new();
        let mut iter = tail.iter();
        while let Some(arg) = iter.next() {
            if arg == "--overlay-dir" {
                let Some(dir) = iter.next() else {
                    return Err(failure(2, "missing value for --overlay-dir"));
                };
                overlay_dir = Some(Path::new(dir));
            } else if arg == "--base" {
                let Some(b) = iter.next().and_then(|v| v.to_str()) else {
                    return Err(failure(2, "missing value for --base"));
                };
                base_branch = Some(b);
            } else if arg == "--head" {
                let Some(h) = iter.next().and_then(|v| v.to_str()) else {
                    return Err(failure(2, "missing value for --head"));
                };
                head_branch = Some(h);
            } else if arg == "--project" {
                let Some(p) = iter.next() else {
                    return Err(failure(2, "missing value for --project"));
                };
                project_dir = Some(Path::new(p));
            } else if arg == "--regressions-only" {
                regressions_only = true;
            } else if arg == "--markdown" {
                markdown_mode = true;
            } else if arg == "--format" {
                let Some(fmt) = iter.next().and_then(|v| v.to_str()) else {
                    return Err(failure(2, "missing value for --format"));
                };
                match fmt {
                    "markdown" | "md" => markdown_mode = true,
                    "json" => markdown_mode = false,
                    _ => return Err(failure(2, "expected --format json|markdown")),
                }
            } else {
                positional.push(arg);
            }
        }
        let mode = diff::mode(regressions_only, overlay_dir);
        let reply = if let Some(base) = base_branch {
            let proj = project_dir.unwrap_or_else(|| Path::new("."));
            diff::compare_branches(proj, base, head_branch, mode)?
        } else {
            let (before, after) = match positional.as_slice() {
                [before, after] => (Path::new(before), Path::new(after)),
                _ => {
                    return Err(failure(
                        2,
                        "expected diff BEFORE AFTER [--overlay-dir DIR] [--markdown] | diff --base BRANCH [--head BRANCH] [--project DIR] [--markdown]",
                    ));
                }
            };
            diff::compare(before, after, mode)?
        };
        let exit_code = match (regressions_only, reply["verification"]["verdict"].as_str()) {
            (true, Some("regressions")) => 5,
            (true, Some("inconclusive")) => 2,
            _ => 0,
        };
        let output = if markdown_mode {
            let md = if regressions_only {
                dui_core::diff::regressions::markdown(&reply)
            } else {
                dui_core::diff::format_diff_markdown(&reply)
            };
            json!({"__rawStdout":md})
        } else {
            reply
        };
        return if exit_code == 0 {
            Ok(output)
        } else {
            Err((exit_code, output))
        };
    }
    if let [cmd, tail @ ..] = args.as_slice()
        && cmd == "prune"
    {
        let max_bytes = match tail {
            [] => None,
            [flag, value] if flag == "--max-bytes" => Some(
                value
                    .to_str()
                    .and_then(|s| s.parse::<u64>().ok())
                    .ok_or_else(|| failure(2, "invalid --max-bytes"))?,
            ),
            _ => return Err(failure(2, "expected prune [--max-bytes BYTES]")),
        };
        return archive::prune(max_bytes);
    }
    if let [cmd, rest @ ..] = args.as_slice()
        && cmd == "recheck"
    {
        let [run, options @ ..] = rest else {
            return Err(failure(2, "expected recheck RUN [PROJECT [MANIFEST]]"));
        };
        if options.len() > 2 {
            return Err(failure(2, "expected recheck RUN [PROJECT [MANIFEST]]"));
        }
        return recheck::run(
            Path::new(run),
            options.first().map(Path::new).unwrap_or(Path::new(".")),
            options.get(1).map(Path::new),
        );
    }
    if let [cmd, rest @ ..] = args.as_slice()
        && cmd == "run"
    {
        let mut force = false;
        let mut changed_since: Option<String> = None;
        let mut positional = Vec::new();
        let mut iter = rest.iter();
        while let Some(arg) = iter.next() {
            if arg == "--force" || arg == "--no-cache" {
                force = true;
            } else if arg == "--changed-since" {
                let Some(base_ref) = iter.next().and_then(|v| v.to_str()) else {
                    return Err(failure(2, "missing value for --changed-since"));
                };
                changed_since = Some(base_ref.to_owned());
            } else {
                positional.push(arg);
            }
        }
        let (root_buf, spec_buf, output_buf) = match positional.as_slice() {
            [] => {
                let root = std::path::PathBuf::from(".");
                let default_spec = root.join("dui.json");
                if !force && changed_since.is_none() && !manifest_has_explicit_target(&default_spec)
                {
                    return screen_map::capture(&root, true);
                }
                if !default_spec.is_file() {
                    return screen_map::capture(&root, true);
                }
                (root, default_spec, None)
            }
            [root_arg] => {
                let root = std::path::PathBuf::from(root_arg);
                let default_spec = root.join("dui.json");
                if !force && changed_since.is_none() && !manifest_has_explicit_target(&default_spec)
                {
                    return screen_map::capture(&root, true);
                }
                if !default_spec.is_file() {
                    return screen_map::capture(&root, true);
                }
                (root, default_spec, None)
            }
            [root_arg, spec_arg] => (
                std::path::PathBuf::from(root_arg),
                std::path::PathBuf::from(spec_arg),
                None,
            ),
            [root_arg, spec_arg, out_arg] => (
                std::path::PathBuf::from(root_arg),
                std::path::PathBuf::from(spec_arg),
                Some(std::path::PathBuf::from(out_arg)),
            ),
            _ => {
                return Err(failure(
                    2,
                    "expected run [--force] [--changed-since REF] [PROJECT] [MANIFEST] [OUTPUT]",
                ));
            }
        };
        let root = root_buf.as_path();
        let spec = spec_buf.as_path();
        let output = output_buf.as_deref();
        let mut result = archive::capture(
            root,
            spec,
            output,
            Capture::Run {
                force,
                inventory: None,
            },
        );
        if let Some(base_ref) = changed_since {
            let reply_ref = match &mut result {
                Ok(body) | Err((5, body)) => Some(body),
                Err(_) => None,
            };
            if let Some(reply) = reply_ref
                && let Some(out_dir) = reply["output"].as_str().map(str::to_owned)
            {
                let facts_json = replay::read(&Path::new(&out_dir).join("facts.json")).ok();
                let module_graph = facts_json
                    .as_ref()
                    .map(|f| &f["moduleGraph"])
                    .unwrap_or(&Value::Null);
                let summary = diff::changed_since_summary(root, &base_ref, module_graph);
                if let Some(obj) = reply.as_object_mut() {
                    obj.insert("changedSince".into(), summary.clone());
                }
                let report_path = Path::new(&out_dir).join("report.json");
                if let Ok(mut report) = replay::read(&report_path)
                    && let Some(robj) = report.as_object_mut()
                {
                    robj.insert("changedSince".into(), summary);
                    let _ = fs::write(
                        &report_path,
                        serde_json::to_vec(&report).unwrap_or_default(),
                    );
                }
            }
        }
        return result;
    }
    if let [cmd, directory, selection] = args.as_slice()
        && cmd == "inspect"
    {
        let selection = selection
            .to_str()
            .and_then(|s| serde_json::from_str(s).ok())
            .ok_or_else(|| failure(2, "expected inspect RUN_DIRECTORY SELECTION_JSON"))?;
        return inspect::archive(Path::new(directory), selection);
    }
    if let [cmd, rest @ ..] = args.as_slice()
        && cmd == "scan"
    {
        return match rest {
            [] | [_] => {
                let p = rest.first().map_or(Path::new("."), Path::new);
                let manifest = p.join("dui.json");
                if manifest.is_file() {
                    analysis::analyze(p, &manifest)
                } else {
                    let project = p.canonicalize().map_err(replay::io)?;
                    let work = tempfile::tempdir().map_err(replay::io)?;
                    let temp_manifest = work.path().join("scan.json");
                    screen_map::discover(&project, &temp_manifest)?;
                    analysis::analyze(&project, &temp_manifest)
                }
            }
            [root, spec] => analysis::analyze(Path::new(root), Path::new(spec)),
            _ => Err(failure(2, "expected scan [PROJECT] [MANIFEST]")),
        };
    }
    if let [cmd, root, spec, rest @ ..] = args.as_slice()
        && cmd == "exercise"
    {
        let (out, port) = match rest {
            [port] => (None, port),
            [out, port] => (Some(Path::new(out)), port),
            _ => {
                return Err(failure(
                    2,
                    "expected exercise PROJECT MANIFEST [OUTPUT] PORT",
                ));
            }
        };
        let port = port
            .to_str()
            .and_then(|p| p.parse().ok())
            .ok_or_else(|| failure(2, "invalid port"))?;
        return archive::capture(
            Path::new(root),
            Path::new(spec),
            out,
            Capture::Exercise(port),
        );
    }
    let [command, path] = args.as_slice() else {
        return Err(failure(
            2,
            "expected live REQUEST_JSON, inspect RUN_DIRECTORY SELECTION_JSON, map PROJECT, scan PROJECT MANIFEST, run PROJECT MANIFEST [OUTPUT], history, open, replay PROJECT MANIFEST PLAN_REPORT [OUTPUT], replay-report MANIFEST PLAN_REPORT OUTPUT, exercise PROJECT MANIFEST OUTPUT PORT, mcp, plan FIXTURE, or check-ts PROJECT",
        ));
    };
    if command == "check-ts" {
        return scan(Path::new(path));
    }
    if command != "plan" {
        return Err(failure(2, "unknown command"));
    }
    let data = fs::read(path).map_err(|_| failure(2, "cannot read fixture"))?;
    let fixture = serde_json::from_slice(&data).map_err(|e| failure(2, &e.to_string()))?;
    let jobs = dui_core::plan(&fixture).map_err(|e| failure(2, e))?;
    Ok(json!({"jobs":jobs}))
}
