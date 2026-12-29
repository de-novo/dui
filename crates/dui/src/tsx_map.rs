//! Publish the source model and its declared screen relations without starting a host.

mod bootstrap;
mod bundler;
mod entry_choice;
mod font_assets;
mod metadata;
mod project_files;
mod projection;
mod scripts;
mod semantic;
#[cfg(test)]
mod test_support;
mod timing;
mod tsconfig;

use crate::{
    Reply, analysis, archive, executed_routes::ExecutedRouteReport, failure,
    nextjs::LayoutAppDiscovery, replay::io,
};
use dui_core::source_model::SourceModel;
use dui_ports::TypeOracleSession;
pub(crate) use entry_choice::{entry, unproven_entry_diagnostic};
pub(crate) use font_assets::copy_font_assets;
pub(crate) use project_files::project_relative_entry;
pub(crate) use projection::{SourceProjection, project_model, record_member};
pub(crate) use semantic::{
    apply_semantic_overlay_with_service, query_semantic_overlay_once, query_semantic_service,
    semantic_memory_cap_bytes, semantic_queries, semantic_timeout, start_semantic_service,
};
use serde_json::{Value, json};
use std::{fs, path::Path, time::Instant};
use timing::{elapsed_ms, log_map_timing};

/// The model of an entry and, for a Next.js app, the source files its routes start from.
struct Extraction {
    model: SourceModel,
    next_entries: Option<Vec<String>>,
}

pub(crate) fn publish(project: &Path, entry: &Path) -> Reply {
    let started = Instant::now();
    let project_dir = project.canonicalize().map_err(io)?;
    let source_root =
        dui_lang_typescript::source_workspace(&project_dir).unwrap_or_else(|| project_dir.clone());
    let member_entry = project_relative_entry(&project_dir, entry)
        .ok_or_else(|| failure(2, "entry outside selected project"))?;
    let source_entry = project_relative_entry(&source_root, &project_dir.join(&member_entry))
        .ok_or_else(|| failure(2, "entry outside source root"))?;
    let service_started = Instant::now();
    let mut semantic_service = start_semantic_service(&project_dir);
    log_map_timing(json!({
        "kind":"map-semantic-start",
        "serviceStartMs":elapsed_ms(service_started),
        "started":semantic_service.is_some(),
    }));
    let next_app =
        crate::nextjs::discover_for_layout_entry(&project_dir, &source_root, &member_entry);
    let extraction_started = Instant::now();
    let compiler = semantic_service.as_deref_mut();
    let Extraction {
        mut model,
        next_entries,
    } = match &next_app {
        Some(app) => extract_next_app(&source_root, app, compiler),
        None => extract_entry(&project_dir, &source_root, &source_entry, compiler),
    }
    .map_err(|e| failure(2, &e))?;
    log_map_timing(json!({
        "kind":"map-extraction",
        "extractionMs":elapsed_ms(extraction_started),
    }));
    let syntax_model = model.clone();
    let oracle = apply_semantic_overlay_with_service(semantic_service, &source_root, &mut model);
    let executed_routes = if next_app.is_some() {
        ExecutedRouteReport::default()
    } else {
        let executed = execute_routes(&project_dir, &source_root, entry, &mut model);
        crate::map_links::resolve(&project_dir, &mut model, &executed.others);
        executed
    };
    let inputs_started = Instant::now();
    let source_inputs = crate::source_inputs::configured_with_root_and_oracle(
        &project_dir,
        &source_root,
        &syntax_model,
        oracle.as_ref(),
    )?;
    log_map_timing(json!({
        "kind":"map-source-inputs",
        "sourceInputsMs":elapsed_ms(inputs_started),
    }));
    let projection_started = Instant::now();
    let mut projection = project_model(&model);
    let discovery = &mut projection.discovery;
    record_member(discovery, &source_root, &project_dir);
    let domains =
        crate::source_inputs::compiler_state_domains(&syntax_model, oracle.as_ref(), &source_root);
    if !domains.is_empty() {
        discovery["compilerStateDomains"] = json!(domains);
    }
    record_route_execution(discovery, &executed_routes);
    if let Some(entries) = &next_entries {
        discovery["kind"] = json!("next-app-router");
        discovery["sourceEntries"] = json!(entries);
    }
    let (mut graph, mut report) = graph_and_report(
        &model,
        projection,
        &source_entry,
        next_entries.as_deref(),
        source_inputs.is_some(),
    );
    log_map_timing(json!({
        "kind":"map-projection",
        "projectionMs":elapsed_ms(projection_started),
    }));
    let archive_started = Instant::now();
    let result = archive::publish(archive::provenance(project)?, |out| {
        fs::create_dir_all(out).map_err(io)?;
        analysis::store_serialized(&out.join("source-model.json"), &model)?;
        if let Some(inputs) = &source_inputs {
            crate::source_inputs::store_archive(
                &out.join(crate::source_inputs::ARCHIVE_FILE),
                inputs,
            )?;
        }
        copy_font_assets(&source_root, out, &model).map_err(|e| failure(2, &e))?;
        crate::expanded_archive::attach_to_archive(
            out,
            &model,
            source_inputs.as_ref(),
            &mut graph,
            &mut report,
        )?;
        analysis::store(&out.join("graph.json"), &graph)?;
        analysis::store(&out.join("report.json"), &report)?;
        Ok(report)
    });
    log_map_timing(json!({
        "kind":"map-archive",
        "archiveMs":elapsed_ms(archive_started),
        "totalMs":elapsed_ms(started),
    }));
    result
}

fn extract_next_app(
    source_root: &Path,
    app: &LayoutAppDiscovery,
    compiler: Option<&mut (dyn TypeOracleSession + 'static)>,
) -> Result<Extraction, String> {
    let (extracted, defaults) = dui_lang_typescript::extract_entries_with_oracle_and_defaults(
        source_root,
        &app.entries,
        compiler,
    )?;
    let model = crate::nextjs::attach_route_model_for_app(
        source_root,
        &app.app_dir,
        extracted,
        &app.routes,
        &defaults,
    )?;
    let entries = app
        .entries
        .iter()
        .filter_map(|path| path.to_str().map(str::to_owned))
        .collect();
    Ok(Extraction {
        model,
        next_entries: Some(entries),
    })
}

fn extract_entry(
    project_dir: &Path,
    source_root: &Path,
    source_entry: &str,
    compiler: Option<&mut (dyn TypeOracleSession + 'static)>,
) -> Result<Extraction, String> {
    let mut cache = dui_lang_typescript::ParseCache::for_source_root(source_root, project_dir);
    let (model, _) = dui_lang_typescript::extract_incremental_watched_with_oracle(
        source_root,
        Path::new(source_entry),
        &mut cache,
        true,
        compiler,
        &[],
        false,
    )?;
    Ok(Extraction {
        model,
        next_entries: None,
    })
}

fn execute_routes(
    project_dir: &Path,
    source_root: &Path,
    entry: &Path,
    model: &mut SourceModel,
) -> ExecutedRouteReport {
    let started = Instant::now();
    let executed = crate::executed_routes::apply(project_dir, source_root, entry, model);
    log_map_timing(json!({
        "kind":"map-executed-routes",
        "executedRoutesMs":elapsed_ms(started),
        "attempted":executed.attempted,
        "executed":executed.executed,
        "screens":executed.screens,
        "unresolved":executed.unresolved,
        "redirects":executed.redirects,
    }));
    executed
}

fn record_route_execution(discovery: &mut Value, routes: &ExecutedRouteReport) {
    if !routes.attempted {
        return;
    }
    discovery["routeExecution"] = json!({
        "executed":routes.executed,
        "screens":routes.screens,
        "unresolved":routes.unresolved,
        "redirects":routes.redirects,
        "reason":routes.reason,
        "resourceLimit":routes.reason.as_deref().and_then(dui_render_browserless::budget::resource_limit_of),
    });
    if !routes.parameter_inputs.is_empty() {
        discovery["routeParameterInputs"] = json!(routes.parameter_inputs);
    }
    if !routes.capture_summaries.is_empty() {
        discovery["routeCaptures"] = json!(routes.capture_summaries);
    }
    if !routes.session_input_provenance.is_empty() {
        discovery["mockSessionInputProvenance"] = routes
            .session_input_provenance
            .iter()
            .map(|(key, value)| json!({"input":key,"provenance":value}))
            .collect();
    }
}

fn graph_and_report(
    model: &SourceModel,
    projection: SourceProjection,
    source_entry: &str,
    next_entries: Option<&[String]>,
    has_inputs: bool,
) -> (Value, Value) {
    let mut graph = json!({"nodes":projection.nodes,"edges":projection.edges,"cells":[],"overview":[],"screenDiscovery":projection.discovery,
         "sourceModel":"source-model.json","sourceEntry":source_entry});
    let mut report = json!({"screenDiscovery":projection.discovery,"sourceModel":"source-model.json","sourceEntry":source_entry,"browser":null,
        "sourceFiles":model.files.iter().map(|f| &f.path).collect::<Vec<_>>(),"cells":[],
        "coverage":crate::coverage::base(&[])});
    if let Some(entries) = next_entries {
        graph["sourceEntries"] = json!(entries);
        report["sourceEntries"] = json!(entries);
    }
    let (language, language_source) = crate::os_language::report_language();
    report["language"] = json!(language);
    report["languageSource"] = json!(language_source);
    if has_inputs {
        graph["sourceInputs"] = json!(crate::source_inputs::ARCHIVE_FILE);
        report["sourceInputs"] = json!(crate::source_inputs::ARCHIVE_FILE);
    }
    (graph, report)
}
