//! Owns the `expand` command.

use crate::{
    archive_text, browserless_expand, document_ancestry, expand_font_assets, expand_image_assets,
    expanded_archive, expanded_json, os_language,
    ports::{Reply, failure},
    remote_resources, source_inputs,
};
use serde_json::{Value, json};
use sha2::Digest;
use std::{fs, path::Path};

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

pub(super) fn expand_command(tail: &[std::ffi::OsString]) -> Reply {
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
    let mut iter = tail.iter();
    while let Some(arg) = iter.next() {
        if arg == "--component" {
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
                "expected expand MODEL (--component ID | --screen ID) [--inputs FILE] [--state NAME] [--width PX] [--height PX] [--font-size PX] [--media-env NAME=VALUE] [--language TAG] [--resource-availability RESOURCE=STATE] [--out FILE [--omit-expansion-report]] [--cascade-report FILE] [--execute …]",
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
    let prepared = match execution_preparation.expanded.take() {
        Some(prepared) => prepared,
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
        Ok(summary)
    } else {
        let text = serde_json::to_string_pretty(&output).map_err(|e| failure(3, &e.to_string()))?;
        Ok(Value::Object(serde_json::Map::from_iter([(
            "__rawStdout".into(),
            Value::String(text),
        )])))
    }
}

#[cfg(test)]
mod tests {
    use crate::cli::run_with;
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
            super::expand_command(&args)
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
        super::expand_command_with_os_language(&args, || os.map(str::to_owned)).expect("expansion");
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
