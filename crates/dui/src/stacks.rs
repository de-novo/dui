//! Compiled stack metadata loaded from `stacks.toml` at build time.
//!
//! Framework detection packages, route-discovery entry points, router factories,
//! and client bootstrap mount libraries are declared once in `stacks.toml` and
//! consumed by both the CLI shell and adapters.
use serde::Deserialize;
use serde_json::Value;
use std::sync::OnceLock;

pub(crate) const METADATA_JSON: &str =
    include_str!(concat!(env!("OUT_DIR"), "/stacks-metadata.json"));

#[derive(Clone, Debug, Default, Deserialize)]
pub(crate) struct DetectionSpec {
    #[serde(default)]
    pub(crate) surface: Option<String>,
    #[serde(default)]
    pub(crate) config_prefixes: Vec<String>,
    #[serde(default)]
    pub(crate) config_extensions: Vec<String>,
    #[serde(default)]
    pub(crate) route_dirs: Vec<String>,
    #[serde(default)]
    pub(crate) route_file_extensions: Vec<String>,
    #[serde(default)]
    pub(crate) package_prefixes: Vec<String>,
    #[serde(default)]
    pub(crate) main_entries: Vec<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub(crate) struct RouteExecutionSpec {
    #[serde(default)]
    pub(crate) primary_package: String,
    #[serde(default)]
    pub(crate) dom_subpath: String,
    #[serde(default)]
    pub(crate) runtime_package: String,
    #[serde(default)]
    pub(crate) dom_client_package: String,
    #[serde(default)]
    pub(crate) factories: Vec<String>,
    #[serde(default)]
    pub(crate) path_factories: Vec<String>,
    #[serde(default)]
    pub(crate) hash_factories: Vec<String>,
    #[serde(default)]
    pub(crate) declarative_markers: Vec<String>,
    #[serde(default)]
    pub(crate) routes_component: String,
    #[serde(default)]
    pub(crate) routes_hook: String,
    #[serde(default)]
    pub(crate) path_router_components: Vec<String>,
    #[serde(default)]
    pub(crate) hash_router_components: Vec<String>,
    #[serde(default)]
    pub(crate) route_component: String,
    #[serde(default)]
    pub(crate) redirect_component: String,
}

/// Where a framework leaves its route table and which of its packages can bundle one.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub(crate) struct RouteInventorySpec {
    pub(crate) strategy: String,
    pub(crate) server_manifest: String,
    pub(crate) full_manifest: String,
    pub(crate) client_root: String,
    pub(crate) client_entry: String,
    pub(crate) node_dirs: Vec<String>,
    pub(crate) fallback_page_path: String,
    pub(crate) server_contract_key: String,
    pub(crate) source_dir: String,
    pub(crate) provider_calls: Vec<String>,
    pub(crate) entry_candidates: Vec<String>,
    pub(crate) bundler_packages: Vec<String>,
    /// Packages that load before the routes if the project has them.
    pub(crate) compiler_packages: Vec<String>,
}

/// The field of an executed route record that declares a redirect, and how to name that proof.
#[derive(Clone, Debug, Default, Deserialize)]
pub(crate) struct RouteRecordSpec {
    pub(crate) redirect_target_key: String,
    pub(crate) redirect_evidence: String,
}

/// Which route a router takes when several fit an address.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "lowercase")]
pub(crate) enum RouteOrderRule {
    /// The one that names the address most closely.
    Closest,
    /// The first one in the order of their declarations.
    Declared,
}

#[derive(Clone, Copy, Debug, Deserialize)]
pub(crate) struct RouteMatchingSpec {
    pub(crate) order: RouteOrderRule,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub(crate) struct BootstrapSpec {
    #[serde(default)]
    pub(crate) module: String,
    #[serde(default)]
    pub(crate) mount_methods_min1: Vec<String>,
    #[serde(default)]
    pub(crate) mount_methods_min2: Vec<String>,
    #[serde(default)]
    pub(crate) ambient_globals: Vec<String>,
}

#[derive(Clone, Debug, Deserialize)]
pub(crate) struct StackMetadata {
    pub(crate) id: String,
    #[serde(default)]
    pub(crate) adapter: String,
    #[serde(default)]
    pub(crate) packages: Vec<String>,
    /// The elements that its development server puts into every page and no build has.
    #[serde(default)]
    pub(crate) dev_elements: Vec<String>,
    /// Those of them in which the server also tells the developer about an error of the page.
    #[serde(default)]
    pub(crate) dev_message_elements: Vec<String>,
    #[serde(default)]
    pub(crate) detection: Option<DetectionSpec>,
    #[serde(default)]
    pub(crate) route_execution: Option<RouteExecutionSpec>,
    #[serde(default)]
    pub(crate) route_matching: Option<RouteMatchingSpec>,
    #[serde(default)]
    pub(crate) bootstrap: Option<BootstrapSpec>,
    #[serde(default)]
    pub(crate) route_inventory: Option<RouteInventorySpec>,
    #[serde(default)]
    pub(crate) route_records: Option<RouteRecordSpec>,
}

pub(crate) fn all() -> &'static [StackMetadata] {
    static STACKS: OnceLock<Vec<StackMetadata>> = OnceLock::new();
    STACKS
        .get_or_init(|| {
            serde_json::from_str(METADATA_JSON)
                .unwrap_or_else(|error| panic!("invalid compiled stacks-metadata.json: {error}"))
        })
        .as_slice()
}

pub(crate) fn by_adapter(adapter: &str) -> impl Iterator<Item = &'static StackMetadata> {
    all().iter().filter(move |stack| stack.adapter == adapter)
}

/// The names of the elements that hold nothing of the application. In a page that `has_failed`
/// some can hold the message about it.
pub(crate) fn dev_elements(has_failed: bool) -> impl Iterator<Item = &'static str> {
    let of = move |stack: &'static StackMetadata| {
        let quiet = (!has_failed).then_some(&stack.dev_message_elements);
        stack.dev_elements.iter().chain(quiet.into_iter().flatten())
    };
    all().iter().flat_map(of).map(String::as_str)
}

pub(crate) fn surface_stacks(surface: &str) -> impl Iterator<Item = &'static StackMetadata> {
    all().iter().filter(move |stack| {
        stack
            .detection
            .as_ref()
            .and_then(|detection| detection.surface.as_deref())
            == Some(surface)
    })
}

pub(crate) fn route_inventory_packages() -> &'static [String] {
    static PACKAGES: OnceLock<Vec<String>> = OnceLock::new();
    PACKAGES
        .get_or_init(|| {
            let mut out = Vec::new();
            for stack in by_adapter("route-inventory") {
                for pkg in &stack.packages {
                    if !out.contains(pkg) {
                        out.push(pkg.clone());
                    }
                }
            }
            out
        })
        .as_slice()
}

pub(crate) fn route_execution_stacks()
-> impl Iterator<Item = (&'static StackMetadata, &'static RouteExecutionSpec)> {
    all()
        .iter()
        .filter_map(|stack| stack.route_execution.as_ref().map(|spec| (stack, spec)))
}

/// The rule that the chosen stacks agree on. A router without a documented order has none.
pub(crate) fn route_order_rule(
    is_chosen: impl Fn(&StackMetadata) -> bool,
) -> Option<RouteOrderRule> {
    let chosen = all().iter().filter(|stack| is_chosen(stack));
    let mut rules = chosen.filter_map(|stack| stack.route_matching.map(|spec| spec.order));
    let rule = rules.next()?;
    rules.all(|other| other == rule).then_some(rule)
}

pub(crate) fn route_factories() -> &'static [String] {
    static FACTORIES: OnceLock<Vec<String>> = OnceLock::new();
    FACTORIES
        .get_or_init(|| {
            let mut out = Vec::new();
            for (_, exec) in route_execution_stacks() {
                for factory in &exec.factories {
                    if !out.contains(factory) {
                        out.push(factory.clone());
                    }
                }
            }
            out
        })
        .as_slice()
}

pub(crate) fn bootstrap_specs() -> &'static [BootstrapSpec] {
    static SPECS: OnceLock<Vec<BootstrapSpec>> = OnceLock::new();
    SPECS
        .get_or_init(|| {
            all()
                .iter()
                .filter_map(|stack| stack.bootstrap.clone())
                .collect()
        })
        .as_slice()
}

pub(crate) fn package_declares_any(
    package: &Value,
    names: &[String],
    require_string: bool,
) -> bool {
    ["dependencies", "devDependencies", "peerDependencies"]
        .iter()
        .any(|group| {
            names.iter().any(|name| {
                if require_string {
                    package[group][name.as_str()].is_string()
                } else {
                    package[group].get(name.as_str()).is_some()
                }
            })
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn stacks_metadata_parses_cleanly_without_duplicates_or_empty_entries() {
        let raw: Value =
            serde_json::from_str(METADATA_JSON).expect("compiled stacks-metadata.json is JSON");
        let rows = raw
            .as_array()
            .expect("stacks-metadata.json must be an array");
        assert!(!rows.is_empty(), "stacks.toml must declare stacks");

        let stacks = all();
        assert_eq!(stacks.len(), rows.len());

        let mut ids = BTreeSet::new();
        for (stack, raw_row) in stacks.iter().zip(rows.iter()) {
            assert!(!stack.id.trim().is_empty(), "stack id must not be empty");
            assert!(
                ids.insert(stack.id.as_str()),
                "duplicate stack id {}",
                stack.id
            );
            assert!(
                !stack.adapter.trim().is_empty(),
                "stack {} must declare an adapter",
                stack.id
            );
            let mut seen_packages = BTreeSet::new();
            for pkg in &stack.packages {
                assert!(
                    !pkg.trim().is_empty(),
                    "stack {} has empty package entry",
                    stack.id
                );
                assert!(
                    seen_packages.insert(pkg.as_str()),
                    "stack {} has duplicate package {}",
                    stack.id,
                    pkg
                );
            }
            if let Some(obj) = raw_row.as_object() {
                for (sub_name, sub_val) in obj {
                    let Some(sub_obj) = sub_val.as_object() else {
                        continue;
                    };
                    for (field, field_val) in sub_obj {
                        if let Some(text) = field_val.as_str() {
                            assert!(
                                !text.trim().is_empty(),
                                "stack {} subtable {sub_name}.{field} is empty",
                                stack.id
                            );
                        } else if let Some(items) = field_val.as_array() {
                            let mut seen = BTreeSet::new();
                            for item in items {
                                let text = item.as_str().unwrap_or_else(|| {
                                    panic!(
                                        "stack {} subtable {sub_name}.{field} contains non-string",
                                        stack.id
                                    )
                                });
                                assert!(
                                    !text.trim().is_empty(),
                                    "stack {} subtable {sub_name}.{field} has empty item",
                                    stack.id
                                );
                                assert!(
                                    seen.insert(text),
                                    "stack {} subtable {sub_name}.{field} has duplicate item {text:?}",
                                    stack.id
                                );
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn stacks_metadata_covers_all_expected_frameworks_and_router_factories() {
        assert_eq!(
            route_inventory_packages(),
            &["@sveltejs/kit".to_owned(), "@angular/router".to_owned()]
        );
        assert_eq!(
            route_factories(),
            &[
                "createBrowserRouter".to_owned(),
                "createHashRouter".to_owned(),
                "createMemoryRouter".to_owned(),
            ]
        );

        let raw: Value =
            serde_json::from_str(METADATA_JSON).expect("compiled stacks-metadata.json is JSON");
        let rows = raw.as_array().expect("stacks array");

        let svelte = rows
            .iter()
            .find(|row| row["id"] == "sveltekit-route-inventory")
            .expect("sveltekit-route-inventory stack");
        assert_eq!(
            svelte["route_inventory"]["server_manifest"],
            ".svelte-kit/output/server/manifest.js"
        );
        assert_eq!(
            svelte["route_inventory"]["client_root"],
            ".svelte-kit/generated/build/client"
        );

        let angular = rows
            .iter()
            .find(|row| row["id"] == "angular-route-inventory")
            .expect("angular-route-inventory stack");
        assert_eq!(
            angular["route_inventory"]["provider_calls"],
            serde_json::json!(["provideRouter"])
        );
        assert_eq!(
            angular["route_inventory"]["entry_candidates"],
            serde_json::json!([
                "src/app/app.routes.ts",
                "src/app/app-routing.module.ts",
                "src/app/routes.ts",
            ])
        );

        let bootstrap_modules: Vec<&str> = bootstrap_specs()
            .iter()
            .map(|spec| spec.module.as_str())
            .collect();
        assert_eq!(
            bootstrap_modules,
            vec!["react-dom", "react-dom/client", "preact", "solid-js/web"]
        );

        let ts_specs = dui_lang_typescript::bootstrap::specs();
        assert_eq!(ts_specs.len(), bootstrap_specs().len());
        for (ts_spec, cli_spec) in ts_specs.iter().zip(bootstrap_specs().iter()) {
            assert_eq!(ts_spec.module, cli_spec.module);
            assert_eq!(ts_spec.mount_methods_min1, cli_spec.mount_methods_min1);
            assert_eq!(ts_spec.mount_methods_min2, cli_spec.mount_methods_min2);
            assert_eq!(ts_spec.ambient_globals, cli_spec.ambient_globals);
            for method in ts_spec
                .root_factory_methods
                .iter()
                .chain(ts_spec.element_arg0_methods.iter())
                .chain(ts_spec.element_arg1_methods.iter())
            {
                assert!(
                    ts_spec.mount_methods_min1.contains(method)
                        || ts_spec.mount_methods_min2.contains(method),
                    "bootstrap method {method} in {} must be declared in mount_methods_min1/min2",
                    ts_spec.module
                );
            }
        }
    }
}
