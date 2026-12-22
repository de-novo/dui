use sha2::Digest;

mod analysis;
mod android;
mod archive;
mod astro_map;
use archive::Capture;
mod archive_text;
mod browserless_execution;
mod browserless_expand;
mod chromium;
mod coverage;
mod declared_shell;
mod design_audit;
mod document_ancestry;
mod electron;
mod executed_routes;
mod expand_font_assets;
mod expand_image_assets;
mod expanded_archive;
mod expanded_json;
mod gpui;
mod graphql_shape;
mod host;
mod html_map;
mod interrupt;
mod ios;
mod layout_boxes;
mod layout_reads;
mod live;
mod mcp;
mod message_source;
mod motion_frame;
mod native_capture;
mod native_map;
mod nextjs;
mod os_language;
mod recheck;
mod reference;
mod remote_resources;
mod replay;
mod retry;
mod route_inventory;
mod screen_map;
mod script_effects;
mod server_contracts;
mod session_state;
mod snapshot_assets;
mod source_assertions;
#[cfg(feature = "source-edit")]
mod source_edit;
mod source_inputs;
mod stacks;
mod surface;
mod transition;
mod tsx_map;
mod tui;
mod typescript;
mod universal_web;
mod update;
mod viewer;
mod vue;

pub(crate) use dui_app::{compiler_oracle, graph_view, inspect};
pub(crate) use dui_ports::{self as ports, Reply, failure};
pub(crate) use dui_storage as sqlite_store;

/// Composition-root adapters wiring `dui_storage::SqliteStore` into `dui_app` use cases.
mod audit {
    use crate::{archive, sqlite_store::SqliteStore};
    use dui_ports::Reply;
    use serde_json::Value;
    use std::path::Path;

    pub fn audit_run(run_dir: &Path, goal_percent: Option<f64>) -> Reply {
        let mut store = archive::home_dir()
            .ok()
            .and_then(|home| SqliteStore::open(&home).ok().map(|(s, _)| s));
        dui_app::audit::audit_run(store.as_mut(), run_dir, goal_percent)
    }

    pub fn command(args: &Value) -> Reply {
        let mut store = archive::home_dir()
            .ok()
            .and_then(|home| SqliteStore::open(&home).ok().map(|(s, _)| s));
        dui_app::audit::command(store.as_mut(), args)
    }
}

mod comments {
    use crate::{archive, sqlite_store::SqliteStore};
    use dui_ports::{Reply, failure};
    use serde_json::Value;

    fn open_store() -> Result<SqliteStore, (u8, Value)> {
        let home = archive::home_dir()?;
        let (store, _) = SqliteStore::open(&home).map_err(|e| failure(3, &e.to_string()))?;
        Ok(store)
    }

    pub fn add(args: &Value) -> Reply {
        let mut store = open_store()?;
        dui_app::comments::add(&mut store, args)
    }

    pub fn list(args: &Value) -> Reply {
        let mut store = open_store()?;
        dui_app::comments::list(&mut store, args)
    }

    pub fn resolve(args: &Value) -> Reply {
        let mut store = open_store()?;
        dui_app::comments::resolve(&mut store, args)
    }

    pub fn reopen(args: &Value) -> Reply {
        let mut store = open_store()?;
        dui_app::comments::reopen(&mut store, args)
    }
}

mod diff {
    use crate::{archive, sqlite_store::SqliteStore};
    use dui_ports::{Reply, failure};
    use std::path::Path;

    pub use dui_app::diff::changed_since_summary;

    pub use dui_app::diff::Mode;
    pub fn mode(regressions_only: bool, overlay_dir: Option<&Path>) -> Mode<'_> {
        if regressions_only {
            Mode::RegressionsOnly
        } else {
            Mode::Visual {
                overlay_dir,
                include_pixels: true,
            }
        }
    }

    pub fn compare(before: &Path, after: &Path, mode: Mode<'_>) -> Reply {
        let store = archive::home_dir()
            .ok()
            .and_then(|home| SqliteStore::open(&home).ok().map(|(s, _)| s));
        dui_app::diff::compare_archives(store.as_ref(), before, after, mode)
    }

    pub fn compare_with_options(
        before: &Path,
        after: &Path,
        overlay_dir: Option<&Path>,
        include_pixels: bool,
    ) -> Reply {
        compare(
            before,
            after,
            Mode::Visual {
                overlay_dir,
                include_pixels,
            },
        )
    }

    pub fn compare_branches(
        project: &Path,
        base_branch: &str,
        head_branch: Option<&str>,
        mode: Mode,
    ) -> Reply {
        let prov = archive::provenance(project)?;
        let project_id_str = prov["projectId"]
            .as_str()
            .ok_or_else(|| failure(2, "could not resolve project identity"))?;
        let resolved_head = head_branch
            .map(str::to_owned)
            .or_else(|| prov["branch"].as_str().map(str::to_owned))
            .ok_or_else(|| {
                failure(
                    2,
                    "could not determine current git branch; pass --head BRANCH",
                )
            })?;
        let home = archive::home_dir()?;
        let (store, _) = SqliteStore::open(&home).map_err(|e| failure(3, &e.to_string()))?;
        dui_app::diff::compare_branch_runs(
            &store,
            &home,
            project_id_str,
            (base_branch, &resolved_head),
            prov["app"].as_str(),
            mode,
        )
    }
}

mod cache {
    use crate::sqlite_store::SqliteStore;
    use serde_json::Value;
    use std::path::Path;

    pub(crate) use dui_app::cache::CacheLookup;
    pub(crate) type CellCache = dui_app::cache::CellCache<SqliteStore>;

    pub(crate) fn open(
        dui_home: Option<&Path>,
        project_dir: Option<&Path>,
        analysis: &Value,
        spec: &Value,
        browser_version: Option<&Value>,
        force: bool,
    ) -> CellCache {
        let store = dui_home.and_then(|home| SqliteStore::open(home).ok().map(|(s, _)| s));
        dui_app::cache::CellCache::with_store(
            store,
            project_dir,
            analysis,
            spec,
            browser_version,
            force,
        )
        .built_by(crate::update::VERSION)
    }
}

use serde_json::{Value, json};
use std::{
    env, fs,
    path::Path,
    process::{Command, ExitCode},
};

fn resolve_desktop_binary() -> Option<std::path::PathBuf> {
    if let Ok(explicit) = env::var("DUI_DESKTOP_BIN")
        && !explicit.trim().is_empty()
    {
        let path = std::path::PathBuf::from(explicit);
        if path.is_file() {
            return Some(path);
        }
    }
    if let Ok(exe) = env::current_exe()
        && let Some(dir) = exe.parent()
    {
        let sibling = dir.join(if cfg!(windows) {
            "dui-desktop.exe"
        } else {
            "dui-desktop"
        });
        if sibling.is_file() {
            return Some(sibling);
        }
    }
    None
}

fn launch_desktop(tail: &[std::ffi::OsString]) -> Reply {
    let mut cmd = if let Some(bin) = resolve_desktop_binary() {
        let mut c = Command::new(bin);
        for arg in tail {
            c.arg(arg);
        }
        c
    } else {
        let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(Path::parent)
            .map(|repo| repo.join("apps/desktop/Cargo.toml"))
            .filter(|p| p.is_file())
            .ok_or_else(|| {
                failure(
                    3,
                    "dui-desktop binary not found next to dui and apps/desktop/Cargo.toml unavailable",
                )
            })?;
        let mut c = Command::new("cargo");
        if let Some(tc) = gpui::select_toolchain() {
            c.arg(format!("+{tc}"));
        }
        c.args(["run", "--quiet", "--manifest-path"])
            .arg(&manifest_dir)
            .arg("--");
        for arg in tail {
            c.arg(arg);
        }
        c
    };
    let output = cmd.output().map_err(|e| failure(3, &e.to_string()))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(failure(3, stderr.trim()));
    }
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    if stdout.is_empty() {
        return Ok(json!({ "ok": true }));
    }
    serde_json::from_str(&stdout).map_err(|e| failure(3, &format!("invalid desktop output: {e}")))
}

fn show_json_file(path: &Path) -> Reply {
    let bytes = fs::read(path).map_err(|e| failure(3, &e.to_string()))?;
    let value: Value = serde_json::from_slice(&bytes)
        .map_err(|e| failure(2, &format!("{} is not valid JSON: {e}", path.display())))?;
    let mut pretty =
        serde_json::to_string_pretty(&value).map_err(|e| failure(3, &e.to_string()))?;
    pretty.push('\n');
    Ok(json!({ "__rawStdout": pretty }))
}

fn failed_execution_summary(reason: &str, evidence: Option<&Value>, fallback: &str) -> Value {
    let mut entry = json!({"status":"execution-failed","reason":reason,"fallback":fallback});
    if let Some(limit) = dui_render_browserless::budget::resource_limit_of(reason) {
        entry["resourceLimit"] = json!(limit);
    }
    if let Some(evidence) = evidence {
        entry["evidence"] = evidence.clone();
    }
    entry
}

fn expand_command(tail: &[std::ffi::OsString]) -> Reply {
    if tail.first().is_some_and(|arg| arg == "--all-screens") {
        let [_, input, w, width, h, height, out, output, flags @ ..] = tail else {
            return Err(failure(
                2,
                "expected expand --all-screens MODEL --width PX --height PX --out FILE",
            ));
        };
        if w != "--width" || h != "--height" || out != "--out" || input == output {
            return Err(failure(
                2,
                "expected --width PX --height PX --out FILE distinct from input",
            ));
        }
        let mut execute = None;
        let mut scrollbar = None;
        let mut rest = flags;
        while !rest.is_empty() {
            rest = match rest {
                [flag, tail @ ..]
                    if (flag == "--execute" || flag == "--no-execute") && execute.is_none() =>
                {
                    execute = Some(flag == "--execute");
                    tail
                }
                [flag, mode, tail @ ..]
                    if flag == "--scrollbar" && mode == "overlay" && scrollbar.is_none() =>
                {
                    scrollbar = Some(dui_core::source_model::ScrollbarEnvironment {
                        kind: dui_core::source_model::ScrollbarType::Overlay,
                        auto_thickness: None,
                        thin_thickness: None,
                    });
                    tail
                }
                _ => {
                    return Err(failure(
                        2,
                        "expected optional --scrollbar overlay and one of --execute or --no-execute",
                    ));
                }
            };
        }
        let dimension = |raw: &std::ffi::OsString| {
            raw.to_str()
                .and_then(|s| s.parse::<u32>().ok())
                .filter(|n| *n > 0)
                .map(f64::from)
                .ok_or_else(|| failure(2, "expected positive viewport dimension"))
        };
        let viewport = dui_expand::Viewport {
            width: dimension(width)?,
            height: Some(dimension(height)?),
            initial_font_size: 16.0,
            color_scheme: None,
            media: Default::default(),
        };
        let path = Path::new(input);
        let text = fs::read_to_string(path).map_err(|e| failure(2, &e.to_string()))?;
        let mut model = dui_core::source_model::SourceModel::from_json(&text)
            .map_err(|errors| failure(2, &format!("invalid source model: {errors:?}")))?;
        use dui_core::source_model::Language;
        let execute = execute.unwrap_or_else(|| {
            model.files.iter().any(|file| {
                matches!(
                    file.language,
                    Language::Typescript | Language::Vue | Language::Svelte | Language::Html
                )
            })
        });
        let mut execution = if execute {
            let absolute = std::path::absolute(path).map_err(|e| failure(2, &e.to_string()))?;
            Some(expanded_archive::ArchiveExecution::new(
                absolute,
                Path::new(output),
                format!("{:x}", sha2::Sha256::digest(text.as_bytes())),
            ))
        } else {
            None
        };
        let sibling = path.with_file_name(source_inputs::ARCHIVE_FILE);
        let inputs = if sibling.is_file() {
            let mut inputs: Value = serde_json::from_slice(
                &fs::read(&sibling).map_err(|e| failure(2, &e.to_string()))?,
            )
            .map_err(|e| failure(2, &e.to_string()))?;
            source_inputs::hydrate_archive_assets(&sibling, &mut inputs)?;
            source_inputs::selected_values(Some(&inputs), None).map_err(|e| failure(2, &e))?;
            Some(inputs)
        } else {
            None
        };
        document_ancestry::verify_archived_proofs(
            &mut model,
            path.parent().unwrap_or_else(|| Path::new(".")),
            inputs.as_ref(),
        );
        let fonts = archive_text::FontSession::executing(path);
        drop(text);
        let expanded = expanded_archive::build_for_viewport(
            &model,
            inputs.as_ref(),
            Some((viewport, fonts)),
            scrollbar,
            execution.as_mut(),
        )
        .map_err(|e| failure(3, &e))?
        .ok_or_else(|| failure(3, "no screen components"))?;
        let mut writer = std::io::BufWriter::new(
            fs::File::create(output).map_err(|e| failure(3, &e.to_string()))?,
        );
        serde_json::to_writer(&mut writer, &expanded).map_err(|e| failure(3, &e.to_string()))?;
        std::io::Write::flush(&mut writer).map_err(|e| failure(3, &e.to_string()))?;
        let mut reply = json!({"status":"ok","screens":expanded.screens.len()});
        if let Some(execution) = execution {
            reply["execution"] = execution.summary();
        }
        return Ok(reply);
    }
    expand_command_with_os_language(tail, os_language::preferred_language)
}

fn expand_command_with_os_language(
    tail: &[std::ffi::OsString],
    os_language: impl FnOnce() -> Option<String>,
) -> Reply {
    let host_ui_language = os_language();
    let mut model_path: Option<&Path> = None;
    let mut component: Option<String> = None;
    let mut screen_id: Option<String> = None;
    let mut inputs_path: Option<&Path> = None;
    let mut state: Option<String> = None;
    let mut width: Option<f64> = None;
    let mut height: Option<f64> = None;
    let mut font_size: Option<f64> = None;
    let mut out_path: Option<&Path> = None;
    let mut cascade_report_path: Option<&Path> = None;
    let mut omit_expansion_report = false;
    let mut omit_static_fallback = false;
    let mut media = dui_expand::MediaEnvironment::default();
    let mut cli_language: Option<String> = None;
    let mut cli_resources: Vec<(String, dui_expand::ResourceAvailability)> = Vec::new();
    let mut execute = browserless_expand::ExecuteOptions::default();
    let mut frame_request = motion_frame::Request::default();
    let mut iter = tail.iter();
    while let Some(arg) = iter.next() {
        if motion_frame::Request::accepts(arg) {
            frame_request
                .set(arg, iter.next().map(std::ffi::OsString::as_os_str))
                .map_err(|reason| failure(2, &reason))?;
        } else if arg == "--component" {
            let Some(value) = iter.next().and_then(|v| v.to_str()) else {
                return Err(failure(2, "missing value for --component"));
            };
            component = Some(value.to_owned());
        } else if arg == "--screen" {
            let Some(value) = iter.next().and_then(|v| v.to_str()) else {
                return Err(failure(2, "missing value for --screen"));
            };
            screen_id = Some(value.to_owned());
        } else if arg == "--inputs" {
            let Some(value) = iter.next() else {
                return Err(failure(2, "missing value for --inputs"));
            };
            inputs_path = Some(Path::new(value));
        } else if arg == "--state" {
            let Some(value) = iter.next().and_then(|v| v.to_str()) else {
                return Err(failure(2, "missing value for --state"));
            };
            state = Some(value.to_owned());
        } else if arg == "--width" {
            let Some(value) = iter.next().and_then(|v| v.to_str()) else {
                return Err(failure(2, "missing value for --width"));
            };
            width = Some(
                value
                    .parse::<f64>()
                    .map_err(|_| failure(2, "invalid --width"))?,
            );
        } else if arg == "--height" {
            let Some(value) = iter.next().and_then(|v| v.to_str()) else {
                return Err(failure(2, "missing value for --height"));
            };
            height = Some(
                value
                    .parse::<f64>()
                    .map_err(|_| failure(2, "invalid --height"))?,
            );
        } else if arg == "--font-size" {
            let Some(value) = iter.next().and_then(|v| v.to_str()) else {
                return Err(failure(2, "missing value for --font-size"));
            };
            font_size = Some(
                value
                    .parse::<f64>()
                    .map_err(|_| failure(2, "invalid --font-size"))?,
            );
        } else if arg == "--omit-static-fallback" {
            omit_static_fallback = true;
        } else if arg == "--omit-expansion-report" {
            omit_expansion_report = true;
        } else if arg == "--out" {
            let Some(value) = iter.next() else {
                return Err(failure(2, "missing value for --out"));
            };
            out_path = Some(Path::new(value));
        } else if arg == "--cascade-report" {
            let Some(value) = iter.next() else {
                return Err(failure(2, "missing value for --cascade-report"));
            };
            cascade_report_path = Some(Path::new(value));
        } else if arg == "--execute" {
            execute.enabled = true;
        } else if arg == "--execute-root" {
            let Some(value) = iter.next() else {
                return Err(failure(2, "missing value for --execute-root"));
            };
            execute.artifact_root = Some(Path::new(value).to_path_buf());
        } else if arg == "--execute-asset-prefix" || arg == "--execute-site-prefix" {
            let Some(value) = iter.next().and_then(|v| v.to_str()) else {
                return Err(failure(
                    2,
                    "missing value for --execute-asset-prefix or --execute-site-prefix",
                ));
            };
            if execute.asset_prefix.is_some() || !browserless_expand::valid_asset_prefix(value) {
                return Err(failure(
                    2,
                    "expected a single --execute-asset-prefix /path/ or --execute-site-prefix /path/",
                ));
            }
            execute.asset_prefix = Some(value.to_owned());
            execute.site_prefix = arg == "--execute-site-prefix";
        } else if arg == "--execute-html" {
            let Some(value) = iter.next() else {
                return Err(failure(2, "missing value for --execute-html"));
            };
            execute.html = Some(Path::new(value).to_path_buf());
        } else if arg == "--execute-module" {
            let Some(value) = iter.next().and_then(|v| v.to_str()) else {
                return Err(failure(2, "missing value for --execute-module"));
            };
            execute.module = Some(value.to_owned());
        } else if arg == "--execute-virtual-clock" {
            execute.virtual_clock = true;
        } else if arg == "--execute-canvas-frame" {
            // Compatibility no-op: enabled execution always records bounded canvas frames.
        } else if arg == "--execute-bootstrap-js" {
            let Some(value) = iter.next() else {
                return Err(failure(2, "missing value for --execute-bootstrap-js"));
            };
            execute.bootstrap_js = Some(Path::new(value).to_path_buf());
        } else if arg == "--execute-base-url" {
            let Some(value) = iter.next().and_then(|v| v.to_str()) else {
                return Err(failure(2, "missing value for --execute-base-url"));
            };
            execute.base_url = Some(value.to_owned());
        } else if arg == "--execute-route" {
            let Some(value) = iter.next().and_then(|v| v.to_str()) else {
                return Err(failure(2, "missing value for --execute-route"));
            };
            execute.route = Some(value.to_owned());
        } else if arg == "--execute-time-ms" {
            let Some(value) = iter.next().and_then(|v| v.to_str()) else {
                return Err(failure(2, "missing value for --execute-time-ms"));
            };
            execute.execute_time = browserless_expand::ExecuteTimeSelection::TimeMs(
                value
                    .parse::<u64>()
                    .map_err(|_| failure(2, "invalid --execute-time-ms"))?,
            );
        } else if arg == "--execute-timeout-ms" {
            let Some(value) = iter.next().and_then(|v| v.to_str()) else {
                return Err(failure(2, "missing value for --execute-timeout-ms"));
            };
            execute.timeout_ms = Some(
                value
                    .parse::<u64>()
                    .map_err(|_| failure(2, "invalid --execute-timeout-ms"))?,
            );
        } else if arg == "--execute-memory-mb" {
            let Some(value) = iter.next().and_then(|v| v.to_str()) else {
                return Err(failure(2, "missing value for --execute-memory-mb"));
            };
            execute.memory_mebibytes = Some(
                value
                    .parse::<u64>()
                    .map_err(|_| failure(2, "invalid --execute-memory-mb"))?,
            );
        } else if arg == "--execution-report" {
            let Some(value) = iter.next() else {
                return Err(failure(2, "missing value for --execution-report"));
            };
            execute.report_path = Some(Path::new(value).to_path_buf());
        } else if arg == "--language" {
            let Some(value) = iter.next().and_then(|v| v.to_str()) else {
                return Err(failure(2, "missing value for --language"));
            };
            if !dui_expand::valid_bcp47_language_tag(value) {
                return Err(failure(2, "--language must be a BCP 47 tag"));
            }
            cli_language = Some(value.to_owned());
            execute.language = Some(value.to_owned());
        } else if arg == "--resource-availability" {
            let Some(value) = iter.next().and_then(|v| v.to_str()) else {
                return Err(failure(2, "missing value for --resource-availability"));
            };
            let Some((resource, availability)) = value.rsplit_once('=') else {
                return Err(failure(
                    2,
                    "expected --resource-availability RESOURCE=loaded|failed|unknown",
                ));
            };
            if resource.is_empty() || !matches!(availability, "loaded" | "failed" | "unknown") {
                return Err(failure(
                    2,
                    "expected --resource-availability RESOURCE=loaded|failed|unknown",
                ));
            }
            let availability = match availability {
                "loaded" => dui_expand::ResourceAvailability::Loaded,
                "failed" => dui_expand::ResourceAvailability::Failed,
                "unknown" => dui_expand::ResourceAvailability::Unknown,
                _ => unreachable!("resource availability was validated above"),
            };
            cli_resources.push((resource.to_owned(), availability));
        } else if arg == "--media-env" {
            let Some(value) = iter.next().and_then(|v| v.to_str()) else {
                return Err(failure(2, "missing value for --media-env"));
            };
            let Some((name, selected)) = value.split_once('=') else {
                return Err(failure(2, "expected --media-env NAME=VALUE"));
            };
            match (name, selected) {
                ("hover", "none") => media.hover = dui_core::source_model::MediaHover::None,
                ("hover", "hover") => media.hover = dui_core::source_model::MediaHover::Hover,
                ("pointer", "none") => media.pointer = dui_core::source_model::MediaPointer::None,
                ("pointer", "coarse") => {
                    media.pointer = dui_core::source_model::MediaPointer::Coarse
                }
                ("pointer", "fine") => media.pointer = dui_core::source_model::MediaPointer::Fine,
                ("prefers-color-scheme", "light") => {
                    media.prefers_color_scheme = Some(dui_core::source_model::ColorScheme::Light)
                }
                ("prefers-color-scheme", "dark") => {
                    media.prefers_color_scheme = Some(dui_core::source_model::ColorScheme::Dark)
                }
                ("forced-colors", value) => {
                    media.forced_colors =
                        dui_core::source_model::MediaForcedColors::from_keyword(value)
                            .ok_or_else(|| failure(2, "expected forced-colors=none|active"))?;
                }
                ("prefers-contrast", value) => {
                    media.prefers_contrast = dui_core::source_model::MediaContrast::from_keyword(
                        value,
                    )
                    .ok_or_else(|| {
                        failure(
                            2,
                            "expected prefers-contrast=no-preference|more|less|custom",
                        )
                    })?;
                }
                ("prefers-reduced-motion", "no-preference") => {
                    media.prefers_reduced_motion =
                        dui_core::source_model::MediaReducedMotion::NoPreference
                }
                ("prefers-reduced-motion", "reduce") => {
                    media.prefers_reduced_motion =
                        dui_core::source_model::MediaReducedMotion::Reduce
                }
                _ => {
                    return Err(failure(
                        2,
                        "unsupported --media-env; expected hover=none|hover, pointer=none|coarse|fine, prefers-color-scheme=light|dark, forced-colors=none|active, prefers-contrast=no-preference|more|less|custom, or prefers-reduced-motion=no-preference|reduce",
                    ));
                }
            }
        } else if model_path.is_none() {
            model_path = Some(Path::new(arg));
        } else {
            return Err(failure(
                2,
                "expected expand MODEL (--component ID | --screen ID) [--inputs FILE] [--state NAME] [--width PX] [--height PX] [--font-size PX] [--media-env NAME=VALUE] [--language TAG] [--resource-availability RESOURCE=STATE] [--out FILE [--omit-expansion-report]] [--cascade-report FILE] [--at-time MS [--from-state NAME] [--start ANIMATION=MS] [--progress ANIMATION=FRACTION]] [--execute …]",
            ));
        }
    }
    if omit_static_fallback
        && (!execute.enabled
            || !omit_expansion_report
            || out_path.is_none()
            || cascade_report_path.is_some())
    {
        return Err(failure(
            2,
            "--omit-static-fallback requires --execute, --out and --omit-expansion-report, without --cascade-report",
        ));
    }
    if omit_expansion_report && out_path.is_none() {
        return Err(failure(2, "--omit-expansion-report requires --out"));
    }
    frame_request
        .check(execute.enabled, out_path.is_some())
        .map_err(|reason| failure(2, reason))?;
    if execute.asset_prefix.is_some() && !execute.enabled {
        return Err(failure(
            2,
            "--execute-asset-prefix and --execute-site-prefix require --execute",
        ));
    }
    let Some(model_path) = model_path else {
        return Err(failure(2, "expand requires a schema-v1 model path"));
    };
    let model_bytes = fs::read(model_path).map_err(|e| failure(2, &e.to_string()))?;
    let mut model: dui_core::source_model::SourceModel =
        serde_json::from_slice(&model_bytes).map_err(|e| failure(2, &e.to_string()))?;
    let component = match (component, screen_id) {
        (Some(_), Some(_)) => {
            return Err(failure(2, "--screen cannot be combined with --component"));
        }
        (Some(component), None) => component,
        (None, Some(screen_id)) if model.redirect_edges.iter().any(|edge| edge.id == screen_id) => {
            // A declared redirect is not a screen: executing it requests the redirect source
            // and proves the target screen the declared chain reaches.
            let from = model
                .redirect_edges
                .iter()
                .find(|edge| edge.id == screen_id)
                .map(|edge| edge.from.clone())
                .unwrap_or_default();
            let target = match dui_core::source_model::resolve_redirect(&model, &from) {
                dui_core::source_model::RedirectResolution::Screen { screen, .. } => screen,
                dui_core::source_model::RedirectResolution::Unknown { reason, .. } => {
                    return Err(failure(2, &format!("redirect {screen_id}: {reason}")));
                }
                dui_core::source_model::RedirectResolution::NotRedirect => {
                    return Err(failure(
                        2,
                        &format!("screen {screen_id} does not exist in the source model"),
                    ));
                }
            };
            if let Some(requested) = execute.route.as_deref()
                && browserless_expand::normalize_route_path(requested)
                    != browserless_expand::normalize_route_path(&from)
            {
                return Err(failure(
                    2,
                    &format!(
                        "--execute-route {requested} conflicts with redirect {screen_id} route {from}"
                    ),
                ));
            }
            execute.route = Some(browserless_expand::normalize_route_path(&from));
            model
                .screens
                .iter()
                .find(|screen| screen.id == target)
                .map(|screen| screen.component.clone())
                .unwrap_or_default()
        }
        (None, Some(screen_id)) => {
            let matches: Vec<_> = model
                .screens
                .iter()
                .filter(|screen| screen.id == screen_id)
                .collect();
            let [screen] = matches.as_slice() else {
                return Err(failure(
                    2,
                    &format!("screen {screen_id} does not exist in the source model"),
                ));
            };
            if let Some(route) = screen.route.as_deref() {
                let route = browserless_expand::normalize_route_path(route);
                if let Some(requested) = execute.route.as_deref()
                    && browserless_expand::normalize_route_path(requested) != route
                {
                    return Err(failure(
                        2,
                        &format!(
                            "--execute-route {requested} conflicts with screen {screen_id} route {route}"
                        ),
                    ));
                }
                execute.route = Some(route);
            }
            screen.component.clone()
        }
        (None, None) => {
            return Err(failure(2, "expand requires --component ID or --screen ID"));
        }
    };
    let archive_inputs = inputs_path
        .map(|path| Path::new(path).to_path_buf())
        .or_else(|| {
            let sibling = model_path
                .parent()
                .unwrap_or_else(|| Path::new("."))
                .join(crate::source_inputs::ARCHIVE_FILE);
            sibling.is_file().then_some(sibling)
        });
    let inputs_json = if let Some(inputs_path) = archive_inputs {
        let bytes = fs::read(&inputs_path).map_err(|e| failure(2, &e.to_string()))?;
        let mut inputs: Value =
            serde_json::from_slice(&bytes).map_err(|e| failure(2, &e.to_string()))?;
        crate::source_inputs::hydrate_archive_assets(&inputs_path, &mut inputs)?;
        Some(inputs)
    } else {
        None
    };
    document_ancestry::verify_archived_proofs(
        &mut model,
        model_path.parent().unwrap_or_else(|| Path::new(".")),
        inputs_json.as_ref(),
    );
    let mut values = source_inputs::selected_values(inputs_json.as_ref(), state.as_deref())
        .map_err(|reason| failure(2, &reason))?;
    if let Some(language) = cli_language {
        values.environment.language = Some(language);
        values.environment.language_source = dui_core::source_model::LanguageSource::Cli;
    } else if values.environment.language_source != dui_core::source_model::LanguageSource::State {
        if let Some(language) = host_ui_language.clone() {
            values.environment.language = Some(language);
            values.environment.language_source = dui_core::source_model::LanguageSource::Os;
        } else {
            values.environment.language = None;
            values.environment.language_source = dui_core::source_model::LanguageSource::Unknown;
        }
    }
    execute.language = values.environment.language.clone();
    if values.environment.font_minimums.is_none() {
        values.environment.font_minimums = dui_expand::chromium_font_size_minimums(
            std::env::consts::OS,
            values.environment.language.as_deref(),
        );
    }
    for (resource, availability) in cli_resources {
        values.environment.resources.insert(resource, availability);
    }
    execute.media = media;
    execute.keep_model = frame_request.is_set();
    let viewport = width.map(|width| dui_expand::Viewport {
        width,
        height,
        initial_font_size: font_size.unwrap_or(16.0),
        color_scheme: None,
        media,
    });
    let expand_options = dui_expand::ExpandOptions {
        component: component.clone(),
        values,
        viewport,
        root_font_size: font_size,
        settled_execution: false,
        proven_container_inline_sizes: Default::default(),
    };
    let execution_model_sha256 = execute
        .enabled
        .then(|| format!("{:x}", sha2::Sha256::digest(&model_bytes)));
    drop(model_bytes);
    let mut execution_preparation = browserless_expand::prepare_model(
        &model,
        &browserless_expand::PrepareModelRequest {
            model_path,
            component: &component,
            inputs: inputs_json.as_ref(),
            state: state.as_deref(),
            width,
            height,
            model_sha256: execution_model_sha256.as_deref(),
            options: &execute,
            expand_options: execute.enabled.then_some(&expand_options),
        },
    )?;
    // Offline proof collection needs the execution evidence, never the
    // substitute model. Leave existing outputs untouched on rejection.
    if omit_static_fallback && let Some(reason) = execution_preparation.failure.as_deref() {
        return Ok(json!({
            "status": "execution-failed",
            "component": component,
            "output": null,
            "execution": failed_execution_summary(reason, execution_preparation.evidence.as_ref(), "omitted"),
        }));
    }
    let runtime_fonts = std::mem::take(&mut execution_preparation.runtime_fonts);
    let expanded = execution_preparation.expanded.take();
    let mut frame_summary = None;
    let prepared = match expanded.filter(|_| !frame_request.is_set()) {
        Some(prepared) => prepared,
        None if frame_request.is_set() => {
            let mut options = expand_options.clone();
            options.settled_execution = execute.enabled && execution_preparation.failure.is_none();
            let before = frame_request
                .before(inputs_json.as_ref(), &options)
                .map_err(|reason| failure(2, &reason))?;
            let model = &execution_preparation.model;
            let mut fonts = archive_text::FontSession::executing(model_path);
            let frame = motion_frame::frame(&mut fonts, model, &options, before, &frame_request)
                .map_err(|e| failure(3, &e.to_string()))?;
            frame_summary = Some(frame.summary);
            browserless_expand::PreparedExpansion::Expanded(Box::new(frame.expanded))
        }
        None => {
            let mut fixed_point_fonts = archive_text::FontSession::executing(model_path);
            browserless_expand::PreparedExpansion::Expanded(Box::new(
                browserless_expand::expand_container_query_fixed_point(
                    &mut fixed_point_fonts,
                    &execution_preparation.model,
                    &expand_options,
                )
                .map_err(|e| failure(3, &e.to_string()))?
                .expanded,
            ))
        }
    };
    // Static and cached preparations borrow the input until expansion.
    let execution_failure = execution_preparation.failure;
    let execution_evidence = execution_preparation.evidence;
    drop(execution_preparation.model);
    drop(model);
    let (mut output, expanded_report, typed_cascade, unknown_sheets) = match prepared {
        browserless_expand::PreparedExpansion::Expanded(expanded) => {
            let expanded = *expanded;
            let model = expanded_json::Document::new(expanded.model)
                .map_err(|e| failure(3, &e.to_string()))?;
            let report = if omit_expansion_report {
                Value::Null
            } else {
                serde_json::to_value(&expanded.report).map_err(|e| failure(3, &e.to_string()))?
            };
            let unknown = expanded.report.built_css_cascade.unknown_sheet_count;
            let cascade = cascade_report_path.map(|_| expanded.report.built_css_cascade);
            (model, report, cascade, unknown.map(|count| count as u64))
        }
        browserless_expand::PreparedExpansion::Cached { model, report } => {
            let unknown = report
                .pointer("/builtCssCascade/unknownSheetCount")
                .and_then(Value::as_u64);
            (
                expanded_json::Document::cached(model),
                report,
                None,
                unknown,
            )
        }
    };
    if let Some(reason) = execution_failure.as_deref() {
        browserless_expand::label_fallback(&mut output.metadata, reason);
    } else if execute.enabled {
        browserless_expand::label_success(&mut output.metadata, execution_evidence.as_ref());
    }
    if let Some(parent) = out_path
        .and_then(Path::parent)
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        fs::create_dir_all(parent).map_err(|e| failure(3, &e.to_string()))?;
    }
    let materialized = expand_image_assets::materialize_output(&mut output, model_path, out_path);
    let materialized_fonts = expand_font_assets::materialize_font_assets_with_runtime(
        &output.metadata,
        model_path,
        out_path,
        &runtime_fonts,
    );
    let materialized_remote =
        remote_resources::materialize_remote_assets(&output.metadata, out_path);
    if let Some(cascade_report_path) = cascade_report_path {
        let report_json = if let Some(cascade) = typed_cascade {
            serde_json::to_vec_pretty(&cascade).map_err(|e| failure(3, &e.to_string()))?
        } else {
            let typed_report: dui_expand::ExpandReport =
                serde_json::from_value(expanded_report.clone())
                    .map_err(|e| failure(3, &e.to_string()))?;
            serde_json::to_vec_pretty(&typed_report.built_css_cascade)
                .map_err(|e| failure(3, &e.to_string()))?
        };
        if let Some(parent) = cascade_report_path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent).map_err(|e| failure(3, &e.to_string()))?;
        }
        fs::write(cascade_report_path, report_json).map_err(|e| failure(3, &e.to_string()))?;
    }
    if let Some(out_path) = out_path {
        use std::io::Write;
        let file = fs::File::create(out_path).map_err(|e| failure(3, &e.to_string()))?;
        let mut writer = std::io::BufWriter::with_capacity(128 * 1024, file);
        serde_json::to_writer_pretty(&mut writer, &output)
            .map_err(|e| failure(3, &e.to_string()))?;
        writer.flush().map_err(|e| failure(3, &e.to_string()))?;
        let mut summary = json!({
            "status": "ok",
            "component": component,
            "output": out_path,
            "execution": execution_failure.as_ref().map_or_else(
                || if execute.enabled { json!({"status":"executed","evidence":execution_evidence,"verification":browserless_expand::executed_verification(&output.metadata)}) } else { json!({"status":"off"}) },
                |reason| failed_execution_summary(reason, execution_evidence.as_ref(), "static-labelled"),
            ),
            "materializedImages": {
                "linked": materialized.linked,
                "copied": materialized.copied,
                "bytes": materialized.bytes,
            },
            "materializedFonts": {
                "linked": materialized_fonts.linked,
                "copied": materialized_fonts.copied,
                "bytes": materialized_fonts.bytes,
            },
            "unknownSheetCount": unknown_sheets,
            "materializedRemoteResources": materialized_remote,
        });
        if !omit_expansion_report {
            summary["report"] = expanded_report;
        }
        if let Some(frame) = frame_summary {
            summary["frame"] = frame;
        }
        Ok(summary)
    } else {
        let text = serde_json::to_string_pretty(&output).map_err(|e| failure(3, &e.to_string()))?;
        Ok(Value::Object(serde_json::Map::from_iter([(
            "__rawStdout".into(),
            Value::String(text),
        )])))
    }
}

// Run the shared JavaScript compiler discovery so `check-ts` and every adapter
// resolve the project's official TypeScript compiler through one implementation.
fn discover_project_typescript_compiler(root: &Path) -> Result<Value, (u8, Value)> {
    let unsupported = |reason: &str| (4, json!({"status":"unsupported","reason":reason}));
    let temp = tempfile::tempdir().map_err(|e| failure(3, &e.to_string()))?;
    fs::write(
        temp.path().join("typescript-compiler-discovery.mjs"),
        include_str!("../../../adapters/typescript-compiler-discovery.mjs"),
    )
    .and_then(|_| {
        fs::write(
            temp.path().join("discover-typescript-compiler.mjs"),
            include_str!("../../../adapters/discover-typescript-compiler.mjs"),
        )
    })
    .map_err(|e| failure(3, &e.to_string()))?;
    let output = Command::new("node")
        .arg(temp.path().join("discover-typescript-compiler.mjs"))
        .arg(root)
        .arg("--allow-typescript6")
        .output()
        .map_err(|_| unsupported("Node 22+ required for TypeScript compiler discovery"))?;
    if !output.status.success() {
        return Err(unsupported(
            "Node 22+ required for TypeScript compiler discovery",
        ));
    }
    serde_json::from_slice(&output.stdout)
        .map_err(|e| failure(3, &format!("invalid compiler discovery result: {e}")))
}

fn scan(root: &Path) -> Reply {
    if !root.is_dir() {
        return Err(failure(2, "project directory does not exist"));
    }
    let root = root
        .canonicalize()
        .map_err(|_| failure(3, "cannot resolve project"))?;
    let discovery = discover_project_typescript_compiler(&root)?;
    let unsupported = |reason: &str| (4, json!({"status":"unsupported","reason":reason}));
    let compiler = match discovery["status"].as_str() {
        Some("selected") => discovery["compiler"].clone(),
        Some("ambiguous") => {
            return Err(unsupported(discovery["reason"].as_str().unwrap_or(
                "project has multiple official stable TypeScript 7.x compiler candidates",
            )));
        }
        _ => {
            return Err(unsupported(discovery["reason"].as_str().unwrap_or(
                "project requires official stable TypeScript 6.x or 7.x",
            )));
        }
    };
    let package = compiler["directory"]
        .as_str()
        .map(std::path::PathBuf::from)
        .ok_or_else(|| unsupported("typescript package unavailable"))?;
    let metadata = compiler["manifest"].clone();
    if metadata.is_null() {
        return Err(unsupported("typescript package unavailable"));
    }
    let official_alias = metadata["name"] == "@typescript/typescript6"
        && metadata["version"]
            .as_str()
            .is_some_and(|v| v.starts_with("6."));
    if metadata["name"] != "typescript" && !official_alias {
        return Err(unsupported("unrecognized compiler package"));
    }
    let bin = metadata
        .pointer(if official_alias {
            "/bin/tsc6"
        } else {
            "/bin/tsc"
        })
        .and_then(Value::as_str)
        .ok_or_else(|| unsupported("tsc missing"))?;
    let bin = package
        .join(bin)
        .canonicalize()
        .map_err(|_| unsupported("tsc unavailable"))?;
    if !bin.starts_with(
        package
            .canonicalize()
            .map_err(|_| failure(3, "cannot resolve compiler package"))?,
    ) {
        return Err(unsupported("unexpected compiler entry point"));
    }
    let output = Command::new(bin)
        .arg("--version")
        .current_dir(root)
        .output()
        .map_err(|_| unsupported("tsc unavailable"))?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    let version = stdout.trim().strip_prefix("Version ").unwrap_or("");
    // The official TS6 wrapper has its own version and delegates to the project's
    // resolved TypeScript 6 compiler. Compare the CLI with that compiler's API.
    let matches_install = if official_alias {
        let api = Command::new("node")
            .args([
                "--input-type=module",
                "--eval",
                include_str!(concat!(env!("OUT_DIR"), "/typescript/version.mjs")),
            ])
            .arg(&package)
            .output()
            .map_err(|_| unsupported("compiler API unavailable"))?;
        api.status.success()
            && version.starts_with("6.")
            && String::from_utf8_lossy(&api.stdout).trim() == version
    } else {
        metadata["version"] == version
    };
    if !output.status.success() || !matches_install || !is_supported_ts(version) {
        return Err((
            4,
            json!({"status":"unsupported","reason":"project requires official stable TypeScript 6.x or 7.x","observed":version}),
        ));
    }
    let mut result = json!({"status":"ok","checked":"typescript","version":version});
    if compiler["provenance"].is_object() {
        result["compilerProvenance"] = compiler["provenance"].clone();
    }
    Ok(result)
}

fn is_supported_ts(version: &str) -> bool {
    let parts: Vec<_> = version.split('.').collect();
    parts.len() == 3
        && matches!(parts[0], "6" | "7")
        && parts[1..].iter().all(|s| {
            !s.is_empty()
                && (s.len() == 1 || !s.starts_with('0'))
                && s.bytes().all(|c| c.is_ascii_digit())
        })
}

const VIEW_HELP: &str = "\
Usage: dui open [RUN_DIR...] [OPTIONS]
       dui serve [RUN_DIR...] [OPTIONS]

Open the screen-map viewer. Without RUN_DIR it lists every saved run in ~/.dui.
A RUN_DIR is a run's output directory (it contains graph.json).

Options:
  --port PORT   Bind a fixed port (default: any free port)
  --viewer gpui|canvas  Prefer GPUI when available or force Canvas (default: DUI_VIEWER or gpui)
  --no-browser  Alias for --no-open
  --no-open     Print the URL without launching a browser (the default for dui serve)
  --no-execute  Keep source-model cards static; do not start background browserless execution
  -h, --help    Print this help
";

fn cli_help() -> String {
    #[cfg(feature = "source-edit")]
    let (editing, update) = (
        "SOURCE EDIT
  dui source-edit REQUEST_JSON           Preview or explicitly apply one TSX text literal and verify it from disk

",
        "dui update [--check] [--tag TAG]        Check or apply tagged source updates",
    );
    #[cfg(not(feature = "source-edit"))]
    let (editing, update) = (
        "",
        "dui update --check                      Check for updates to the viewer-only build",
    );
    format!("\
dui — real UI state capture, screen map, and diff

{editing}CAPTURE
  dui map [PROJECT] [--entry ENTRY.tsx | --url URL | --build-dir DIR] [--capture]   Map source, a running app or built web pages without a browser (--capture captures every cell)
  dui map attach SOURCE_RUN RECORDINGS_JSON  Attach identified runtime PNGs to native source cards
  dui run [PROJECT] [MANIFEST] [OUTPUT]   Capture with dui.json (or auto-discover if omitted)
      --force | --no-cache                Bypass content-addressed cache
      --changed-since REF                 Report screens affected since Git ref
  dui recheck RUN [PROJECT [MANIFEST]]    Re-render unsuccessful cells with current project conditions
  dui message-source PROJECT MODEL NODE --locale LOCALE [--preview TEXT]  Trace a mapped JSX message without writing
  dui model PROJECT ENTRY.tsx [--built-css FILE [--viewport-width PX] [--root-attribute NAME=VALUE]]  Print the TSX source model as JSON
  dui expand --all-screens MODEL --width PX --height PX --out FILE [--scrollbar overlay] [--execute | --no-execute]  Web screens execute offline by default, with labelled static fallback
  dui show FILE | RUN_DIR FILE            Print a stored JSON artifact in human-readable form
  dui scan [PROJECT] [MANIFEST]           Print compiler facts, controls, and auto-mocks (no browser)
  dui transitions PROJECT MANIFEST [RUN]  Replay actions and verify screen transitions

AUTH
  dui auth login URL [OPTIONS]            Open Chromium to sign in and save storageState.json
      --out FILE                          Destination path (default: .dui-auth-state.json, 0600)
      --wait-url PATTERN                  Auto-save once URL contains PATTERN
      --timeout SECS                      Wait timeout in seconds (default: 300)
      --headless                          Run headless for redirect/automated login flows

VIEW
  dui open [RUN_DIR...] [OPTIONS]         Open the screen-map viewer in a browser
      --viewer gpui|canvas                 Select the local viewer (DUI_VIEWER)
      --port PORT | --no-open | --no-execute
                                           Bind port / skip browser / keep cards static
  dui serve [RUN_DIR...] [OPTIONS]        Same as `dui open --no-open`
  dui desktop [ARGS...]                   Open native GPUI desktop viewer (--theme, --lang)

DIFF & QUALITY
  dui diff BEFORE AFTER [--markdown]      Compare two runs (element renderDiff + lazy pixel overlay)
  dui diff --base BRANCH [--markdown]     Compare current worktree run against a base branch
      --regressions-only                  Report newly failing verification checks (exit 5 if any)
  dui audit RUN_DIR [--goal PERCENT] [--design MANIFEST]  Audit coverage and optional project design rules
  dui comment <add|list|resolve|reopen>   Manage review comments anchored to screens/cells

TOOLS
  dui history                             List archived runs under ~/.dui/
  dui prune [--max-bytes BYTES]           Prune old evidence-free map runs and cache entries
  dui toolchains                          Probe installed official compilers (tsc, rustc, go, swiftc, kotlinc, dart)
  {update}
  dui mcp                                 Start MCP stdio server for AI agents
  dui --version                           Print version and release tag

GLOBAL OPTIONS
  --offline                               Read remote resources only from the cache
                                          (~/.dui/cache/remote-resources/v1 or $DUI_REMOTE_CACHE);
                                          DUI_OFFLINE=1 does the same
")
}

struct ViewInvocation {
    viewer: viewer::Preference,
    run_dirs: Vec<std::path::PathBuf>,
    port: u16,
    open_browser: bool,
    execution_enabled: bool,
}

enum ViewParse {
    Help,
    Run(ViewInvocation),
}

fn parse_view_args(
    cmd: &std::ffi::OsString,
    tail: &[std::ffi::OsString],
) -> Result<ViewParse, (u8, Value)> {
    let mut port: u16 = 0;
    let mut open_browser = cmd == "open";
    let mut requested = std::env::var_os("DUI_VIEWER");
    let mut execution_enabled = true;
    let mut run_dirs = Vec::new();
    let mut iter = tail.iter();
    while let Some(arg) = iter.next() {
        if arg == "--viewer" {
            requested = Some(
                iter.next()
                    .ok_or_else(|| failure(2, "missing value for --viewer"))?
                    .clone(),
            );
        } else if arg == "--no-open" || arg == "--no-browser" {
            open_browser = false;
        } else if arg == "--no-execute" {
            execution_enabled = false;
        } else if arg == "--port" {
            let Some(val) = iter.next() else {
                return Err(failure(2, "missing value for --port"));
            };
            port = val
                .to_str()
                .and_then(|s| s.parse::<u16>().ok())
                .ok_or_else(|| failure(2, "invalid --port"))?;
        } else if arg == "--help" || arg == "-h" {
            return Ok(ViewParse::Help);
        } else if arg.to_str().is_some_and(|a| a.starts_with('-')) {
            return Err(failure(
                2,
                &format!(
                    "unknown option {} for dui {}; run dui {} --help",
                    arg.to_string_lossy(),
                    cmd.to_string_lossy(),
                    cmd.to_string_lossy()
                ),
            ));
        } else {
            // A run directory holds graph.json; anything else would show an empty viewer.
            let dir = std::path::PathBuf::from(arg);
            if !dir.join("graph.json").is_file() {
                return Err(failure(
                    2,
                    &format!(
                        "{} is not a dui run directory (no graph.json)",
                        dir.display()
                    ),
                ));
            }
            run_dirs.push(dir);
        }
    }
    let viewer = match requested.as_deref().map(std::ffi::OsStr::to_str) {
        None | Some(Some("gpui")) => viewer::Preference::Gpui,
        Some(Some("canvas")) => viewer::Preference::Canvas,
        _ => {
            return Err(failure(
                2,
                "expected gpui or canvas for --viewer or DUI_VIEWER",
            ));
        }
    };
    Ok(ViewParse::Run(ViewInvocation {
        viewer,
        run_dirs,
        port,
        open_browser,
        execution_enabled,
    }))
}

fn manifest_has_explicit_target(spec_path: &Path) -> bool {
    let Ok(raw) = fs::read(spec_path) else {
        return false;
    };
    let Ok(val) = serde_json::from_slice::<Value>(&raw) else {
        return false;
    };
    val["path"].as_str().is_some_and(|s| !s.is_empty())
        || val["host"].as_str().is_some_and(|s| !s.is_empty())
}

fn run() -> Reply {
    run_with(env::args_os().skip(1).collect())
}

fn run_with(mut args: Vec<std::ffi::OsString>) -> Reply {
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

fn main() -> ExitCode {
    let (code, body) = match run() {
        Ok(body) => (0, body),
        Err(err) => err,
    };
    interrupt::wait_if_interrupted();
    if let Some(raw) = body.get("__rawStdout").and_then(Value::as_str) {
        print!("{raw}");
    } else if !body.is_null() {
        println!("{body}");
    }
    ExitCode::from(code)
}

#[cfg(test)]
mod expand_command_tests {
    use super::run_with;
    use std::path::Path;

    fn write(root: &Path, path: &str, text: &str) {
        let file = root.join(path);
        std::fs::create_dir_all(file.parent().expect("parent")).expect("mkdir");
        std::fs::write(file, text).expect(path);
    }

    #[test]
    fn consuming_expansion_preserves_derived_json_for_mixed_trees() {
        use dui_core::source_model::{Fragment, Node};
        let dir = tempfile::tempdir().expect("fixture");
        write(
            dir.path(),
            "src/App.tsx",
            r#"
            export function Aside() { return <aside />; }
            export default function Screen() {
                return <main><section><strong>Content</strong></section><hr /></main>;
            }
        "#,
        );
        let mut model =
            dui_lang_typescript::extract_with_css(dir.path(), Path::new("src/App.tsx"), None)
                .expect("extract");
        assert!(model.components.len() >= 2);
        let location = model.components[0].location.clone();
        let empty = Node::Fragment(Fragment {
            provides: None,
            id: "empty".into(),
            children: vec![],
            location: location.clone(),
        });
        let original = model.components[0].root.clone();
        model.components[0].root = Node::Fragment(Fragment {
            provides: None,
            id: "outer".into(),
            children: vec![original, empty],
            location,
        });
        let expected = serde_json::to_value(&model).expect("derived");
        let stream = crate::expanded_json::Document::new(model).expect("stream");
        let actual = serde_json::to_value(&stream).expect("consuming");
        assert_eq!(
            serde_json::to_vec_pretty(&stream).expect("stream bytes"),
            serde_json::to_vec_pretty(&expected).expect("original bytes")
        );
        assert_eq!(actual, expected);
        assert_eq!(
            actual["components"][0]["root"]["children"][1]["children"],
            serde_json::json!([])
        );
    }

    #[test]
    fn cascade_report_is_opt_in_and_does_not_change_expand_output() {
        let dir = tempfile::tempdir().expect("temporary fixture");
        write(
            dir.path(),
            "src/App.tsx",
            r#"
export default function Screen({flag}: any) {
  return <div className={flag ? "fixed" : "fixed tint"}>Copy</div>;
}
"#,
        );
        write(
            dir.path(),
            "built.css",
            ".fixed { position: fixed; }
.tint { color: rgb(1, 2, 3); }
",
        );
        let model = dui_lang_typescript::extract_with_css(
            dir.path(),
            Path::new("src/App.tsx"),
            Some(Path::new("built.css")),
        )
        .expect("extract");
        let component = model.components[0].id.clone();
        let model_path = dir.path().join("model.json");
        std::fs::write(&model_path, model.to_json().expect("model json")).expect("write model");
        let out = dir.path().join("expanded.json");
        let report = dir.path().join("cascade-report.json");
        let args = |extra: &[&str]| {
            let mut args = vec![
                "expand".into(),
                model_path.clone().into_os_string(),
                "--component".into(),
                component.clone().into(),
                "--width".into(),
                "1440".into(),
                "--height".into(),
                "920".into(),
                "--out".into(),
                out.clone().into_os_string(),
            ];
            args.extend(extra.iter().map(std::ffi::OsString::from));
            args
        };
        let before = run_with(args(&[])).expect("expand without report");
        let bytes = std::fs::read(&out).expect("streamed model");
        let mut stdout_args = args(&[]);
        stdout_args.truncate(stdout_args.len() - 2);
        let stdout = run_with(stdout_args).expect("expand to stdout");
        assert_eq!(
            stdout["__rawStdout"]
                .as_str()
                .expect("raw model")
                .as_bytes(),
            bytes
        );
        assert!(!report.exists());
        let after = run_with(args(&[
            "--cascade-report",
            report.to_str().expect("report path"),
        ]))
        .expect("expand with report");
        assert_eq!(before, after, "the opt-in report must not change stdout");
        assert_eq!(std::fs::read(&out).expect("model with report"), bytes);
        let report_json: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&report).expect("cascade report"))
                .expect("report json");
        let original_report = std::fs::read(&report).expect("cascade");
        std::fs::remove_file(&report).expect("clear cascade");
        let compact = run_with(args(&[
            "--omit-expansion-report",
            "--cascade-report",
            report.to_str().expect("report path"),
        ]))
        .expect("compact model with cascade");
        assert!(compact.get("report").is_none());
        assert_eq!(std::fs::read(&out).expect("compact model"), bytes);
        assert_eq!(
            std::fs::read(&report).expect("compact cascade"),
            original_report
        );
        let rows = report_json["rows"].as_array().expect("rows");
        assert!(!rows.is_empty());
        assert!(rows.iter().all(|row| {
            row["nodeId"].is_string()
                && row["property"].is_string()
                && row["cssProperty"].is_string()
                && row["outcome"].is_string()
        }));
    }

    #[test]
    fn expansion_cli_copies_archived_assets_and_rejects_digest_mismatch() {
        use sha2::{Digest, Sha256};

        let location =
            serde_json::json!({"file":"index.html","line":1,"column":1,"start":0,"end":1});
        let png = {
            let mut bytes = b"\x89PNG\r\n\x1a\n".to_vec();
            bytes.extend_from_slice(&13u32.to_be_bytes());
            bytes.extend_from_slice(b"IHDR");
            bytes.extend_from_slice(&29u32.to_be_bytes());
            bytes.extend_from_slice(&17u32.to_be_bytes());
            bytes.extend_from_slice(&[8, 6, 0, 0, 0]);
            bytes.extend_from_slice(&0u32.to_be_bytes());
            bytes
        };
        for valid in [true, false] {
            let dir = tempfile::tempdir().expect("temporary fixture");
            let archive = dir.path().join("archive");
            std::fs::create_dir_all(&archive).expect("archive");
            let digest = if valid {
                format!("{:x}", Sha256::digest(&png))
            } else {
                "0".repeat(64)
            };
            let asset = format!("asset-{digest}.png");
            std::fs::write(archive.join(&asset), &png).expect("asset");
            let model = serde_json::json!({
                "schemaVersion":1,
                "extractor":{"name":"test","version":"0"},
                "files":[{"path":"index.html","language":"html","sha256":"0000000000000000000000000000000000000000000000000000000000000000"}],
                "components":[{
                    "id":"root",
                    "name":"root",
                    "location":location,
                    "root":{
                        "kind":"element",
                        "id":"root@0",
                        "tag":"img",
                        "props":{"assetSrc":{"kind":"literal","value":asset}},
                        "children":[],
                        "location":location
                    }
                }]
            });
            let model_path = archive.join("source-model.json");
            std::fs::write(&model_path, serde_json::to_vec(&model).expect("model"))
                .expect("write model");
            let out = dir.path().join("out").join("expanded.json");
            let reply = run_with(vec![
                "expand".into(),
                model_path.into_os_string(),
                "--component".into(),
                "root".into(),
                "--out".into(),
                out.clone().into_os_string(),
            ])
            .expect("expand");
            let expanded: serde_json::Value =
                serde_json::from_slice(&std::fs::read(&out).expect("expanded")).expect("json");
            let props = &expanded["components"][0]["root"]["props"];
            if valid {
                assert_eq!(props["assetSrc"]["value"], asset);
                assert_eq!(props["intrinsicWidth"]["value"], 29);
                assert_eq!(props["intrinsicHeight"]["value"], 17);
                assert_eq!(
                    std::fs::read(out.parent().expect("out dir").join(&asset)).expect("copied"),
                    png
                );
                assert_eq!(reply["materializedImages"]["linked"], 1);
                assert_eq!(reply["materializedImages"]["copied"], 1);
            } else {
                assert!(props.get("assetSrc").is_none(), "{expanded}");
                assert!(!out.parent().expect("out dir").join(&asset).exists());
                assert_eq!(reply["materializedImages"]["linked"], 0);
                assert_eq!(reply["materializedImages"]["copied"], 0);
            }
        }
    }

    #[test]
    fn expansion_cli_selects_language_and_resource_availability() {
        let dir = tempfile::tempdir().expect("temporary fixture");
        let location =
            serde_json::json!({"file":"src/test.tsx","line":1,"column":1,"start":0,"end":1});
        let model = serde_json::json!({
            "schemaVersion":1,
            "extractor":{"name":"test","version":"0"},
            "files":[{"path":"src/test.tsx","language":"typescript","sha256":"0000000000000000000000000000000000000000000000000000000000000000"}],
            "components":[{
                "id":"root",
                "name":"root",
                "location":location,
                "root":{
                    "kind":"element",
                    "id":"root@0",
                    "tag":"div",
                    "children":[{
                        "kind":"text",
                        "id":"root@1",
                        "parts":[
                            {"kind":"environment","fact":"language"},
                            {"kind":"literal","value":"/"},
                            {"kind":"environment","fact":"resourceAvailability","resource":"https://cdn.example/security.js"}
                        ],
                        "location":location
                    }],
                    "location":location
                }
            }]
        });
        let model_path = dir.path().join("model.json");
        std::fs::write(&model_path, serde_json::to_vec(&model).expect("model")).expect("write");
        let out = dir.path().join("expanded.json");
        run_with(vec![
            "expand".into(),
            model_path.into_os_string(),
            "--component".into(),
            "root".into(),
            "--language".into(),
            "ko-KR".into(),
            "--resource-availability".into(),
            "https://cdn.example/security.js=failed".into(),
            "--out".into(),
            out.clone().into_os_string(),
        ])
        .expect("expand");
        let expanded = std::fs::read_to_string(&out).expect("expanded");
        assert!(expanded.contains("ko-KR"), "{expanded}");
        assert!(expanded.contains("failed"), "{expanded}");

        let bad = run_with(vec![
            "expand".into(),
            dir.path().join("model.json").into_os_string(),
            "--component".into(),
            "root".into(),
            "--language".into(),
            "not a tag".into(),
        ])
        .expect_err("invalid language");
        assert_eq!(bad.0, 2);
    }

    fn write_minimal_language_fixture(dir: &Path) -> (std::path::PathBuf, std::path::PathBuf) {
        let location =
            serde_json::json!({"file":"src/test.tsx","line":1,"column":1,"start":0,"end":1});
        let model = serde_json::json!({
            "schemaVersion":1,
            "extractor":{"name":"test","version":"0"},
            "files":[{"path":"src/test.tsx","language":"typescript","sha256":"0000000000000000000000000000000000000000000000000000000000000000"}],
            "components":[{"id":"root","name":"root","location":location,"root":{"kind":"element","id":"root@0","tag":"div","children":[],"location":location}}]
        });
        let model_path = dir.join("model.json");
        std::fs::write(&model_path, serde_json::to_vec(&model).expect("model")).expect("write");
        let inputs_path = dir.join("inputs.json");
        (model_path, inputs_path)
    }

    #[test]
    fn all_screens_environment_and_execution_are_independent() {
        let dir = tempfile::tempdir().expect("temporary fixture");
        let (model, _) = write_minimal_language_fixture(dir.path());
        let mut source: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&model).expect("read")).expect("model");
        source["screens"] = serde_json::json!([{"id":"home","name":"Home","component":"root","route":"/","origin":"syntax","location":source["components"][0]["location"]}]);
        std::fs::write(&model, source.to_string()).expect("fixture");
        let out = dir.path().join("all.json");
        let run = |flags: &[&str]| {
            let mut args = vec![
                "--all-screens".into(),
                model.clone().into_os_string(),
                "--width".into(),
                "390".into(),
                "--height".into(),
                "844".into(),
                "--out".into(),
                out.clone().into_os_string(),
            ];
            args.extend(flags.iter().map(std::ffi::OsString::from));
            crate::expand_command(&args)
        };
        let read = || {
            serde_json::from_slice::<serde_json::Value>(&std::fs::read(&out).expect("archive"))
                .expect("model")
        };
        assert_eq!(
            run(&["--no-execute"]).expect("static"),
            serde_json::json!({"status":"ok","screens":1})
        );
        assert!(read()["environment"]["scrollbar"].is_null());
        assert!(
            run(&["--no-execute", "--scrollbar", "overlay"])
                .expect("overlay")
                .get("execution")
                .is_none()
        );
        assert_eq!(read()["environment"]["scrollbar"]["type"], "overlay");
        assert_eq!(
            run(&["--execute"]).expect("fallback")["execution"]["staticFallback"],
            1
        );
        assert!(read()["environment"]["scrollbar"].is_null());
        assert_eq!(read()["diagnostics"][0]["code"], "execution-failed");
        assert_eq!(run(&[]).expect("default")["execution"]["staticFallback"], 1);
        assert!(
            read()["diagnostics"][0]["message"]
                .as_str()
                .is_some_and(|s| s.ends_with("(input-missing)"))
        );
        assert!(run(&["--no-execute", "--execute"]).is_err());
        assert!(run(&["--execute", "--no-execute"]).is_err());
        assert!(run(&["--no-execute", "--no-execute"]).is_err());
        let mut shared = source["screens"][0].clone();
        shared["id"] = serde_json::json!("other");
        shared["route"] = serde_json::json!("/other");
        source["screens"]
            .as_array_mut()
            .expect("screens")
            .push(shared);
        std::fs::write(&model, source.to_string()).expect("shared");
        assert_eq!(
            run(&[]).expect("shared fallback")["execution"]["staticFallback"],
            2
        );
        assert!(
            read()["diagnostics"][0]["message"]
                .as_str()
                .is_some_and(|s| s.ends_with("(shared-component)"))
        );
        source["screens"]
            .as_array_mut()
            .expect("screens")
            .truncate(1);
        source["files"][0]["language"] = serde_json::json!("swift");
        std::fs::write(&model, source.to_string()).expect("native");
        assert!(run(&[]).expect("native static").get("execution").is_none());
        assert!(run(&["--execute", "--execute"]).is_err());
        assert!(run(&["--scrollbar", "classic"]).is_err());
        assert!(run(&["--scrollbar", "overlay", "--scrollbar", "overlay"]).is_err());
    }

    fn expand_language_fixture(
        model_path: &Path,
        inputs_path: Option<&Path>,
        language: Option<&str>,
        os: Option<&str>,
        out: &Path,
    ) -> serde_json::Value {
        let mut args = vec![
            model_path.as_os_str().to_os_string(),
            "--component".into(),
            "root".into(),
        ];
        if let Some(inputs) = inputs_path {
            args.push("--inputs".into());
            args.push(inputs.as_os_str().to_os_string());
        }
        if let Some(language) = language {
            args.push("--language".into());
            args.push(language.into());
        }
        args.push("--out".into());
        args.push(out.as_os_str().to_os_string());
        crate::expand_command_with_os_language(&args, || os.map(str::to_owned)).expect("expansion");
        serde_json::from_str(&std::fs::read_to_string(out).expect("expanded")).expect("json")
    }

    #[test]
    fn language_precedence_and_explicit_output_are_stable() {
        let dir = tempfile::tempdir().expect("temporary fixture");
        let (model, inputs) = write_minimal_language_fixture(dir.path());
        std::fs::write(
            &inputs,
            br#"{"defaultState":"default","states":{"default":{"environment":{"language":"fr-FR"}}}}"#,
        )
        .expect("inputs");
        let out = |name: &str| dir.path().join(name);

        let state =
            expand_language_fixture(&model, Some(&inputs), None, Some("ko"), &out("state.json"));
        assert_eq!(state["environment"]["language"], "fr-FR");
        assert_eq!(state["environment"]["languageSource"], "state");

        let cli_ko_os = expand_language_fixture(
            &model,
            Some(&inputs),
            Some("de-DE"),
            Some("ko"),
            &out("cli-a.json"),
        );
        let cli_en_os = expand_language_fixture(
            &model,
            Some(&inputs),
            Some("de-DE"),
            Some("en-US"),
            &out("cli-b.json"),
        );
        assert_eq!(cli_ko_os["environment"]["languageSource"], "cli");
        assert_eq!(cli_ko_os, cli_en_os);

        let cli_ko_host_en = expand_language_fixture(
            &model,
            None,
            Some("ko-KR"),
            Some("en-US"),
            &out("cli-ko.json"),
        );
        assert_eq!(
            cli_ko_host_en["environment"]["fontMinimums"]["logicalPx"],
            serde_json::json!(10),
            "the resolved expansion language, not the host fallback, selects Chromium resources: {cli_ko_host_en}"
        );

        let os = expand_language_fixture(&model, None, None, Some("ko"), &out("os.json"));
        assert_eq!(os["environment"]["language"], "ko");
        assert_eq!(os["environment"]["languageSource"], "os");
        assert_eq!(
            os["environment"]["fontMinimums"]["logicalPx"],
            serde_json::json!(10)
        );

        let unknown = expand_language_fixture(&model, None, None, None, &out("unknown.json"));
        assert_eq!(unknown["environment"]["language"], serde_json::Value::Null);
        assert_eq!(unknown["environment"]["languageSource"], "unknown");

        std::fs::write(
            &inputs,
            br#"{"defaultState":"default","states":{"default":{"environment":{"language":null}}}}"#,
        )
        .expect("null inputs");
        let null_state =
            expand_language_fixture(&model, Some(&inputs), None, Some("ko"), &out("null.json"));
        assert_eq!(
            null_state["environment"]["language"],
            serde_json::Value::Null
        );
        assert_ne!(
            null_state["environment"]["fontMinimums"]["logicalPx"],
            serde_json::json!(10),
            "an explicit unknown language must not inherit the host Korean resource override: {null_state}"
        );
    }
}

#[cfg(test)]
mod view_args_tests {
    use super::run_with;

    #[test]
    fn show_prints_stored_json_in_human_readable_form() {
        let dir = tempfile::tempdir().expect("dir");
        let file = dir.path().join("graph.json");
        let compact = br#"{"nodes":[{"id":"route:/","kind":"screen"}],"edges":[]}"#;
        std::fs::write(&file, compact).expect("write");
        let body = run_with(vec!["show".into(), file.into_os_string()]).expect("show");
        let text = body["__rawStdout"].as_str().expect("raw stdout");
        assert!(text.contains("\n  \"nodes\": ["), "{text}");
        assert!(text.ends_with('\n'), "{text}");
        let parsed: serde_json::Value = serde_json::from_str(text).expect("valid json");
        assert_eq!(
            parsed,
            serde_json::json!({"nodes":[{"id":"route:/","kind":"screen"}],"edges":[]})
        );
    }

    #[test]
    fn open_help_and_bad_arguments_never_start_a_viewer() {
        let args = |a: &[&str]| a.iter().map(std::ffi::OsString::from).collect::<Vec<_>>();
        for help in [["open", "--help"], ["serve", "-h"]] {
            let body = run_with(args(&help)).expect("help");
            assert!(
                body["__rawStdout"]
                    .as_str()
                    .is_some_and(|t| t.starts_with("Usage: dui open"))
            );
        }
        let (code, body) = run_with(args(&["open", "--bogus"])).expect_err("unknown option");
        assert_eq!(code, 2);
        assert!(
            body["reason"]
                .as_str()
                .is_some_and(|r| r.contains("--bogus"))
        );
        let empty = tempfile::tempdir().expect("dir");
        let path = empty.path().to_string_lossy().into_owned();
        let (code, body) = run_with(args(&["serve", &path])).expect_err("not a run");
        assert_eq!(code, 2);
        assert!(body["reason"].as_str().is_some_and(|r| r.contains(&path)));
    }

    #[test]
    fn viewer_selection_and_no_browser_alias() {
        for (name, expected) in [
            ("canvas", super::viewer::Preference::Canvas),
            ("gpui", super::viewer::Preference::Gpui),
        ] {
            let parsed = super::parse_view_args(
                &"open".into(),
                &["--viewer".into(), name.into(), "--no-browser".into()],
            )
            .expect("viewer");
            let super::ViewParse::Run(invocation) = parsed else {
                panic!("expected viewer")
            };
            assert_eq!(invocation.viewer, expected);
            assert!(!invocation.open_browser);
        }
        assert!(
            super::parse_view_args(&"open".into(), &["--viewer".into(), "unknown".into()]).is_err()
        );
        assert!(super::parse_view_args(&"open".into(), &["--viewer".into()]).is_err());
    }

    #[test]
    fn open_no_execute_parses_as_static_only() {
        let run = tempfile::tempdir().expect("dir");
        std::fs::write(run.path().join("graph.json"), "{}").expect("graph");
        let path = run.path().as_os_str().to_owned();
        let parsed = super::parse_view_args(
            &std::ffi::OsString::from("open"),
            &[path, "--no-execute".into()],
        )
        .expect("valid viewer arguments");
        let super::ViewParse::Run(invocation) = parsed else {
            panic!("expected viewer invocation");
        };
        assert!(!invocation.execution_enabled);
        let parsed = super::parse_view_args(&std::ffi::OsString::from("open"), &[])
            .expect("default viewer arguments");
        let super::ViewParse::Run(invocation) = parsed else {
            panic!("expected viewer invocation");
        };
        assert!(invocation.execution_enabled);
    }
}

#[cfg(test)]
mod compiler_support_tests {
    use super::is_supported_ts;

    #[test]
    fn accepts_only_stable_six_and_seven() {
        for version in ["6.0.2", "6.0.3", "7.0.2"] {
            assert!(is_supported_ts(version));
        }
        for version in [
            "5.9.3",
            "8.0.0",
            "6.0.0-beta",
            "7.1.0-rc.1",
            "6.00.1",
            "6.0",
        ] {
            assert!(!is_supported_ts(version), "{version}");
        }
    }
}
