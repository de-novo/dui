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

use crate::{Reply, analysis, archive, failure, replay::io};
pub(crate) use entry_choice::{entry, unproven_entry_diagnostic};
pub(crate) use font_assets::copy_font_assets;
pub(crate) use project_files::project_relative_entry;
pub(crate) use projection::{SourceProjection, project_model, record_member};
pub(crate) use semantic::{
    apply_semantic_overlay_with_service, query_semantic_overlay_once, query_semantic_service,
    semantic_memory_cap_bytes, semantic_queries, semantic_timeout, start_semantic_service,
};
use serde_json::json;
use std::{fs, path::Path};
use timing::log_map_timing;

pub(crate) fn publish(project: &Path, entry: &Path) -> Reply {
    let publish_started = std::time::Instant::now();
    let project_dir = project.canonicalize().map_err(io)?;
    let source_root =
        dui_lang_typescript::source_workspace(&project_dir).unwrap_or_else(|| project_dir.clone());
    let member_entry = project_relative_entry(&project_dir, entry)
        .ok_or_else(|| failure(2, "entry outside selected project"))?;
    let source_entry = project_relative_entry(&source_root, &project_dir.join(&member_entry))
        .ok_or_else(|| failure(2, "entry outside source root"))?;
    let semantic_service_started = std::time::Instant::now();
    let mut semantic_service = start_semantic_service(&project_dir);
    log_map_timing(json!({
        "kind":"map-semantic-start",
        "serviceStartMs":semantic_service_started.elapsed().as_secs_f64()*1000.0,
        "started":semantic_service.is_some(),
    }));
    let next_app =
        crate::nextjs::discover_for_layout_entry(&project_dir, &source_root, &member_entry);
    let extraction_started = std::time::Instant::now();
    let (model, next_entries) = if let Some(discovery) = &next_app {
        let (extracted, defaults) = dui_lang_typescript::extract_entries_with_oracle_and_defaults(
            &source_root,
            &discovery.entries,
            semantic_service.as_deref_mut(),
        )
        .map_err(|e| failure(2, &e))?;
        let attached = crate::nextjs::attach_route_model_for_app(
            &source_root,
            &discovery.app_dir,
            extracted,
            &discovery.routes,
            &defaults,
        )
        .map_err(|e| failure(2, &e))?;
        let entry_strings: Vec<String> = discovery
            .entries
            .iter()
            .filter_map(|p| p.to_str().map(str::to_owned))
            .collect();
        (attached, Some(entry_strings))
    } else {
        let mut cache =
            dui_lang_typescript::ParseCache::for_source_root(&source_root, &project_dir);
        let (extracted, _) = dui_lang_typescript::extract_incremental_watched_with_oracle(
            &source_root,
            Path::new(&source_entry),
            &mut cache,
            true,
            semantic_service.as_deref_mut(),
            &[],
            false,
        )
        .map_err(|e| failure(2, &e))?;
        (extracted, None)
    };
    log_map_timing(json!({
        "kind":"map-extraction",
        "extractionMs":extraction_started.elapsed().as_secs_f64()*1000.0,
    }));
    let syntax_model = model.clone();
    let mut model = model;
    let oracle = apply_semantic_overlay_with_service(semantic_service, &source_root, &mut model);
    let executed_routes_started = std::time::Instant::now();
    let executed_routes = if next_app.is_some() {
        crate::executed_routes::ExecutedRouteReport::default()
    } else {
        crate::executed_routes::apply(&project_dir, &source_root, entry, &mut model)
    };
    log_map_timing(json!({
        "kind":"map-executed-routes",
        "executedRoutesMs":executed_routes_started.elapsed().as_secs_f64()*1000.0,
        "attempted":executed_routes.attempted,
        "executed":executed_routes.executed,
        "screens":executed_routes.screens,
        "unresolved":executed_routes.unresolved,
        "redirects":executed_routes.redirects,
    }));
    let inputs_started = std::time::Instant::now();
    let source_inputs = crate::source_inputs::configured_with_root_and_oracle(
        &project_dir,
        &source_root,
        &syntax_model,
        oracle.as_ref(),
    )?;
    log_map_timing(json!({
        "kind":"map-source-inputs",
        "sourceInputsMs":inputs_started.elapsed().as_secs_f64()*1000.0,
    }));
    let projection_started = std::time::Instant::now();
    let mut projection = project_model(&model);
    record_member(&mut projection.discovery, &source_root, &project_dir);
    let domains =
        crate::source_inputs::compiler_state_domains(&syntax_model, oracle.as_ref(), &source_root);
    if !domains.is_empty() {
        projection.discovery["compilerStateDomains"] = json!(domains);
    }
    if executed_routes.attempted {
        projection.discovery["routeExecution"] = json!({
            "executed":executed_routes.executed,
            "screens":executed_routes.screens,
            "unresolved":executed_routes.unresolved,
            "redirects":executed_routes.redirects,
            "reason":executed_routes.reason,
            "resourceLimit":executed_routes.reason.as_deref().and_then(dui_render_browserless::budget::resource_limit_of),
        });
        if !executed_routes.parameter_inputs.is_empty() {
            projection.discovery["routeParameterInputs"] = json!(executed_routes.parameter_inputs);
        }
        if !executed_routes.capture_summaries.is_empty() {
            projection.discovery["routeCaptures"] = json!(executed_routes.capture_summaries);
        }
        if !executed_routes.session_input_provenance.is_empty() {
            projection.discovery["mockSessionInputProvenance"] = json!(
                executed_routes
                    .session_input_provenance
                    .iter()
                    .map(|(key, value)| json!({"input":key,"provenance":value}))
                    .collect::<Vec<_>>()
            );
        }
    }
    if let Some(entries) = &next_entries {
        projection.discovery["kind"] = json!("next-app-router");
        projection.discovery["sourceEntries"] = json!(entries);
    }
    let mut graph = json!({"nodes":projection.nodes,"edges":projection.edges,"cells":[],"overview":[],"screenDiscovery":projection.discovery,
         "sourceModel":"source-model.json","sourceEntry":source_entry});
    let mut report = json!({"screenDiscovery":projection.discovery,"sourceModel":"source-model.json","sourceEntry":source_entry,"browser":null,
        "sourceFiles":model.files.iter().map(|f| &f.path).collect::<Vec<_>>(),"cells":[],
        "coverage":crate::coverage::base(&[])});
    if let Some(entries) = &next_entries {
        graph["sourceEntries"] = json!(entries);
        report["sourceEntries"] = json!(entries);
    }
    let (language, language_source) = crate::os_language::report_language();
    report["language"] = json!(language);
    report["languageSource"] = json!(language_source);
    if source_inputs.is_some() {
        graph["sourceInputs"] = json!(crate::source_inputs::ARCHIVE_FILE);
        report["sourceInputs"] = json!(crate::source_inputs::ARCHIVE_FILE);
    }
    log_map_timing(json!({
        "kind":"map-projection",
        "projectionMs":projection_started.elapsed().as_secs_f64()*1000.0,
    }));
    let archive_started = std::time::Instant::now();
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
        "archiveMs":archive_started.elapsed().as_secs_f64()*1000.0,
        "totalMs":publish_started.elapsed().as_secs_f64()*1000.0,
    }));
    result
}
