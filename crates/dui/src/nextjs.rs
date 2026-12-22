//! The Next.js web surface: maps App Router pages, layouts and redirects and captures them on request.

mod archive;
mod build_output;
mod discovery;
mod execution_inputs;
mod graph;
mod host;
mod prerender;
mod route_model;
mod states;

use crate::{
    Reply, analysis, failure,
    ports::{Renderer, TypeOracle},
    surface::{NoopOracle, SurfaceAdapter},
    universal_web::collect_static_source_files,
};
use archive::integrate_archive_model;
pub(crate) use discovery::{
    LayoutAppDiscovery, discover_app_routes, discover_for_layout_entry, discover_root_layout_entry,
};
use dui_core::{
    nextjs::NextAppRoute,
    surface::{
        SURFACE_NEXTJS_WEB, SupportTier, SurfaceCapabilities, SurfaceDescriptor, SurfaceKind,
        UnrenderableReason,
    },
};
pub(crate) use graph::merge_projected_graph;
use host::{LazyNextBrowser, next_host_spec};
use route_model::extract_inventory;
pub(crate) use route_model::{attach_route_model, attach_route_model_for_app};
use serde_json::{Value, json};
use std::{collections::BTreeSet, fs, path::Path};

pub(crate) fn model_routes(project: &Path) -> Result<Vec<NextAppRoute>, String> {
    Ok(states::Inventory::load(project)?.routes)
}

struct NextJsOracle;

impl TypeOracle for NextJsOracle {
    fn facts(&self, project: &Path, spec: &Path) -> Reply {
        let mut facts = NoopOracle.facts(project, spec)?;
        let routes = discover_app_routes(project);
        let server_components: Vec<&NextAppRoute> =
            routes.iter().filter(|r| !r.is_client_component).collect();
        facts["host"] = json!("next");
        facts["nextRoutes"] = json!(routes);
        facts["serverComponentBoundaries"] = json!(server_components);
        facts["sourceFiles"] = json!(collect_static_source_files(project, "."));
        Ok(facts)
    }
}

pub(crate) struct NextJsWebSurface;

impl SurfaceAdapter for NextJsWebSurface {
    fn descriptor(&self) -> SurfaceDescriptor {
        SurfaceDescriptor {
            id: SURFACE_NEXTJS_WEB.into(),
            kind: SurfaceKind::Web,
            tier: SupportTier::Universal,
            host_kinds: vec!["next".into(), "nextjs".into()],
            capabilities: SurfaceCapabilities {
                state_injection: false,
                live_edit: false,
                link_discovery: true,
                render_tree: true,
                box_model: true,
                pixel_capture: true,
            },
        }
    }

    fn oracle(&self) -> &dyn TypeOracle {
        &NextJsOracle
    }

    fn check_env(&self) -> Result<(), UnrenderableReason> {
        let exe = crate::chromium::executable();
        if exe.is_file() {
            Ok(())
        } else {
            Err(UnrenderableReason::new(
                "no-browser",
                crate::chromium::missing_detail(),
            ))
        }
    }

    fn run(&self, project: &Path, spec: &Path, out: &Path, force: bool) -> Reply {
        // Discovery turns an invalid appRoot into no routes, so the map would still
        // publish a successful plan. Fail the command before that plan is written.
        let inventory = states::Inventory::load(project).map_err(|error| failure(2, &error))?;
        let manifest_spec: Value =
            serde_json::from_slice(&fs::read(spec).map_err(|e| failure(2, &e.to_string()))?)
                .map_err(|e| failure(2, &e.to_string()))?;
        let plan_only = manifest_spec["capture"] == false;
        let host_spec = if plan_only {
            Value::Null
        } else {
            match next_host_spec(project, &manifest_spec) {
                Ok(h) => h,
                Err(reason) => {
                    let reply = crate::surface::unrenderable_reply(SURFACE_NEXTJS_WEB, &reason);
                    let _ = fs::create_dir_all(out);
                    let _ = analysis::store(&out.join("report.json"), &reply);
                    return Err((5, reply));
                }
            }
        };
        let facts = analysis::analyze_with_oracle(self.oracle(), project, spec)?;

        let mut source_discovery_notes = json!({});
        let extracted = extract_inventory(project, &inventory.routes, &mut source_discovery_notes);
        let redirect_routes: BTreeSet<String> = extracted
            .as_ref()
            .ok()
            .and_then(|opt| opt.as_ref())
            .map(|(model, _)| {
                model
                    .redirect_edges
                    .iter()
                    .map(|edge| edge.from.clone())
                    .collect()
            })
            .unwrap_or_default();

        let mut effective_spec = manifest_spec;
        let locale_evidence = analysis::resolve_locales(&effective_spec, Some(&inventory.app));
        analysis::plan_routes(
            &mut effective_spec,
            inventory
                .declared
                .iter()
                .filter(|r| !r.is_dynamic && !redirect_routes.contains(&r.path))
                .map(|r| r.path.as_str()),
            &inventory.states,
            &locale_evidence.0,
        )?;
        let discovered_routes = &inventory.declared;

        let exe = crate::chromium::executable();
        let browser_version = if plan_only {
            None
        } else {
            crate::chromium::version_tag(&exe)
        };
        let mut lazy = LazyNextBrowser {
            project,
            host_spec,
            exe: exe.clone(),
            profile: None,
            session: None,
            browser: None,
        };
        let renderer = (!plan_only && exe.is_file()).then_some(&mut lazy as &mut dyn Renderer);
        let mut report = analysis::exercise_manifest(
            renderer,
            facts,
            analysis::ResolvedManifest {
                path: spec,
                spec: effective_spec,
                locales: locale_evidence,
            },
            Some(project),
            out,
            browser_version,
            force,
        )?;
        if let Some(obj) = report.as_object_mut() {
            obj.insert("nextAppRoutes".into(), json!(discovered_routes));
            let server_boundaries: Vec<&NextAppRoute> = discovered_routes
                .iter()
                .filter(|r| !r.is_client_component)
                .collect();
            obj.insert("serverComponentBoundaries".into(), json!(server_boundaries));
        }
        inventory.record(&mut report["screenDiscovery"]);
        if let Some(notes) = source_discovery_notes.as_object()
            && let Some(target) = report["screenDiscovery"].as_object_mut()
        {
            for (key, value) in notes {
                target.insert(key.clone(), value.clone());
            }
        }
        match extracted {
            Ok(Some((model, entries))) => {
                if let Err(error) =
                    integrate_archive_model(&mut report, project, out, model, &entries)
                {
                    report["sourceModelError"] = json!(error);
                }
            }
            Ok(None) => {}
            Err(error) => {
                report["sourceModelError"] = json!(error);
            }
        }
        analysis::store(&out.join("report.json"), &report)?;
        Ok(report)
    }
}
