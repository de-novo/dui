//! Turn a selected build's route evidence into concrete model and planning inputs.
use super::{
    discovery::{app_root, discover_in_app},
    prerender,
};
use dui_core::{
    nextjs::NextAppRoute,
    route_state::{RouteState, unique_routes},
};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

pub(super) struct Inventory {
    pub app: PathBuf,
    pub declared: Vec<NextAppRoute>,
    pub routes: Vec<NextAppRoute>,
    pub states: Vec<RouteState>,
    diagnostic: Option<String>,
}

impl Inventory {
    pub fn load(project: &Path) -> Result<Self, String> {
        let app = app_root(project)?;
        let declared = discover_in_app(project, &app);
        let (states, diagnostic) = match prerender::witnesses(&app, &declared) {
            Ok(rows) => (
                unique_routes(declared.iter().map(|r| r.path.as_str()), rows),
                None,
            ),
            Err(reason) => (Vec::new(), Some(reason)),
        };
        let mut routes = Vec::new();
        for source in &declared {
            let start = routes.len();
            if source.is_dynamic {
                // unique_routes sorts by template, then path. Locate only
                // this declaration's contiguous range of complete tuples.
                let first = states.partition_point(|row| row.template < source.path);
                for state in states[first..]
                    .iter()
                    .take_while(|row| row.template == source.path)
                {
                    routes.push(NextAppRoute {
                        path: state.path.clone(),
                        is_dynamic: false,
                        ..source.clone()
                    });
                }
            }
            // An unwitnessed declaration remains available as a template.
            if start == routes.len() {
                routes.push(source.clone());
            }
        }
        Ok(Self {
            app,
            declared,
            routes,
            states,
            diagnostic,
        })
    }

    pub fn record(&self, discovery: &mut Value) {
        if let Some(reason) = &self.diagnostic {
            discovery["routeStateDiagnostic"] = json!(reason);
        }
        if !self.states.is_empty() {
            discovery["routeStates"] = json!({
                "evidence":"prerendered",
                "sources":[".next/app-path-routes-manifest.json",".next/prerender-manifest.json",".next/server/app"],
                "rows":self.states,
            });
        }
    }
}
