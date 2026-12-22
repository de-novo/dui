//! Turns a generated TanStack route tree into screens.

use super::{
    expressions::{descendants, object_value, pair_key, unwrap_static},
    object_routes::RouteScan,
    paths::normalize_route,
    static_values::static_string,
};
use crate::{
    symbols::Files,
    syntax::{children, field, first},
};
use dui_core::source_model as m;
use std::collections::{BTreeMap, BTreeSet};

struct TanstackRoute {
    local: String,
    module: String,
    path: String,
    parent: String,
    location: m::Location,
}

fn tanstack_updates(files: &Files) -> Vec<TanstackRoute> {
    let mut routes = Vec::new();
    for file in files.values().filter(|file| !file.path.ends_with(".css")) {
        for declaration in file.declarations() {
            if declaration.kind() != "variable_declarator" {
                continue;
            }
            let Some(local) = file
                .name(declaration, "name")
                .filter(|name| {
                    !name.is_empty()
                        && name
                            .bytes()
                            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
                })
                .map(str::to_owned)
            else {
                continue;
            };
            let Some(call) = field(declaration, "value").map(unwrap_static) else {
                continue;
            };
            if call.kind() != "call_expression" {
                continue;
            }
            let Some(function) = field(call, "function").map(unwrap_static) else {
                continue;
            };
            if function.kind() != "member_expression"
                || file.name(function, "property") != Some("update")
            {
                continue;
            }
            let Some(receiver) = field(function, "object").map(unwrap_static) else {
                continue;
            };
            if receiver.kind() != "identifier" {
                continue;
            }
            let Some((module, exported)) = file.bindings.get(file.text(receiver)) else {
                continue;
            };
            if exported != "Route" {
                continue;
            }
            let Some(options) = field(call, "arguments")
                .and_then(first)
                .map(unwrap_static)
                .filter(|node| node.kind() == "object")
            else {
                continue;
            };
            let Some(parent_node) = object_value(file, options, "getParentRoute") else {
                continue;
            };
            // Pathless TanStack layout routes omit `path` but still participate in the
            // generated parent chain. Keep them as zero-width segments rather than dropping
            // the whole subtree; route nodes themselves are filtered out below.
            let path = object_value(file, options, "path")
                .and_then(|node| static_string(files, file, node))
                .unwrap_or_default();
            let parent = descendants(parent_node)
                .into_iter()
                .find(|node| node.kind() == "identifier" && file.text(*node) != "getParentRoute")
                .map(|node| file.text(node).to_owned())
                .unwrap_or_default();
            routes.push(TanstackRoute {
                local,
                module: module.clone(),
                path,
                parent,
                location: file.loc(options),
            });
        }
    }
    routes
}

/// Read a finite object map whose values are statically resolvable components. Dynamic
/// routes often select their error/status body through such a closed map keyed by the one
/// route parameter. Only maps with multiple component-valued entries are evidence; ordinary
/// one-entry config objects are not treated as route values.
fn finite_component_map_keys(
    files: &Files,
    scan: &RouteScan<'_>,
    path: &str,
    parameter: &str,
) -> Vec<String> {
    let Some(file) = files.get(path) else {
        return Vec::new();
    };
    let Some(component) = tanstack_component(files, scan, path) else {
        return Vec::new();
    };
    let Some((_, view)) = file
        .functions()
        .into_iter()
        .find(|(name, _)| format!("{path}#{name}") == component)
    else {
        return Vec::new();
    };
    let Some(body) = field(view, "body") else {
        return Vec::new();
    };
    let declarations: Vec<_> = children(body)
        .into_iter()
        .filter(|statement| {
            statement.kind() == "lexical_declaration" && file.text(*statement).starts_with("const ")
        })
        .flat_map(children)
        .filter(|n| n.kind() == "variable_declarator")
        .collect();
    let from_route = declarations.iter().any(|n| {
        field(*n, "name")
            .filter(|p| p.kind() == "object_pattern")
            .is_some_and(|p| {
                children(p).into_iter().any(|k| {
                    k.kind() == "shorthand_property_identifier_pattern" && file.text(k) == parameter
                })
            })
            && field(*n, "value")
                .filter(|v| v.kind() == "call_expression")
                .and_then(|call| field(call, "function"))
                .is_some_and(|callee| {
                    callee.kind() == "member_expression"
                        && file.name(callee, "object") == Some("Route")
                        && file.name(callee, "property") == Some("useParams")
                })
    });
    if !from_route {
        return Vec::new();
    }
    let returned_tags: BTreeSet<_> = children(body)
        .into_iter()
        .filter(|n| n.kind() == "return_statement")
        .flat_map(descendants)
        .filter(|n| matches!(n.kind(), "jsx_self_closing_element" | "jsx_opening_element"))
        .filter_map(|n| file.name(n, "name"))
        .collect();
    for decl in &declarations {
        if !file
            .name(*decl, "name")
            .is_some_and(|n| returned_tags.contains(n))
        {
            continue;
        }
        let Some(mut value) = field(*decl, "value").map(unwrap_static) else {
            continue;
        };
        if value.kind() == "binary_expression"
            && matches!(file.name(value, "operator"), Some("||" | "??"))
        {
            let Some(left) = field(value, "left").map(unwrap_static) else {
                continue;
            };
            value = left;
        }
        if value.kind() != "subscript_expression" || file.name(value, "index") != Some(parameter) {
            continue;
        }
        let Some(map_name) = file.name(value, "object") else {
            continue;
        };
        let Some(map) = declarations
            .iter()
            .find(|n| file.name(**n, "name") == Some(map_name))
            .and_then(|n| field(*n, "value"))
            .map(unwrap_static)
            .filter(|n| n.kind() == "object")
        else {
            continue;
        };
        let keys: Option<Vec<_>> = children(map)
            .into_iter()
            .filter(|n| n.kind() != "comment")
            .map(|pair| {
                let key = pair_key(file, pair)?;
                if key.is_empty() || key.contains(['/', '$', '*', '?', '#']) {
                    return None;
                }
                let value = field(pair, "value").map(unwrap_static)?;
                if value.kind() != "identifier" {
                    return None;
                }
                scan.component_id(file, file.text(value))?;
                Some(key)
            })
            .collect();
        if let Some(keys) = keys
            && keys.len() >= 2
        {
            return keys;
        }
    }
    Vec::new()
}

fn concrete_dynamic_paths(
    files: &Files,
    scan: &RouteScan<'_>,
    route: &TanstackRoute,
    full: &str,
) -> Vec<String> {
    let segments: Vec<&str> = full.split('/').filter(|part| !part.is_empty()).collect();
    let dynamic: Vec<usize> = segments
        .iter()
        .enumerate()
        .filter_map(|(index, part)| part.starts_with('$').then_some(index))
        .collect();
    if dynamic.len() != 1 || full.contains('*') {
        return Vec::new();
    }
    finite_component_map_keys(files, scan, &route.module, &segments[dynamic[0]][1..])
        .into_iter()
        .map(|key| {
            let mut parts = segments.clone();
            parts[dynamic[0]] = key.as_str();
            format!("/{}", parts.join("/"))
        })
        .collect()
}

fn generated_layout_route(
    route: &TanstackRoute,
    by_local: &BTreeMap<String, TanstackRoute>,
) -> bool {
    let layout_module = route
        .module
        .rsplit('/')
        .next()
        .is_some_and(|name| matches!(name, "route.ts" | "route.tsx"));
    by_local
        .values()
        .any(|child| child.parent == route.local && (layout_module || child.path == "/"))
}

fn tanstack_component(files: &Files, scan: &RouteScan<'_>, path: &str) -> Option<String> {
    let file = files.get(path)?;
    for node in descendants(file.tree.root_node()) {
        if node.kind() != "object" {
            continue;
        }
        let Some(component) = object_value(file, node, "component").map(unwrap_static) else {
            continue;
        };
        if component.kind() == "identifier"
            && let Some(id) = scan.component_id(file, file.text(component))
        {
            return Some(id);
        }
        if matches!(component.kind(), "arrow_function" | "function_expression") {
            let id = format!("{}#Route", file.path);
            if scan.components.contains(&id) {
                return Some(id);
            }
        }
    }
    None
}

fn tanstack_full_path(
    local: &str,
    by_local: &BTreeMap<String, TanstackRoute>,
    memo: &mut BTreeMap<String, Option<String>>,
    active: &mut BTreeSet<String>,
) -> Option<String> {
    if let Some(path) = memo.get(local) {
        return path.clone();
    }
    if !active.insert(local.to_owned()) {
        return None;
    }
    let route = by_local.get(local)?;
    let parent = if route.parent.to_ascii_lowercase().contains("rootroute") {
        Some(String::new())
    } else if by_local.contains_key(&route.parent) {
        tanstack_full_path(&route.parent, by_local, memo, active)
    } else {
        None
    }?;
    let child = route.path.trim_matches('/');
    let full = if child.is_empty() {
        if parent.is_empty() {
            "/".into()
        } else {
            parent
        }
    } else if parent.is_empty() {
        normalize_route(&route.path)
    } else {
        normalize_route(&format!("{}/{child}", parent.trim_end_matches('/')))
    };
    active.remove(local);
    memo.insert(local.to_owned(), Some(full.clone()));
    Some(full)
}

pub(super) fn discover_tanstack_routes(files: &Files, model: &mut m::SourceModel) {
    let updates = tanstack_updates(files);
    if updates.is_empty() {
        return;
    }
    let components: BTreeSet<String> = model
        .components
        .iter()
        .map(|component| component.id.clone())
        .collect();
    let scan = RouteScan {
        files,
        components: &components,
        candidates: Vec::new(),
        diagnostics: Vec::new(),
        scanned_arrays: BTreeSet::new(),
    };
    let by_local: BTreeMap<_, _> = updates
        .into_iter()
        .map(|route| (route.local.clone(), route))
        .collect();
    let mut memo = BTreeMap::new();
    for local in by_local.keys().cloned().collect::<Vec<_>>() {
        let mut active = BTreeSet::new();
        tanstack_full_path(&local, &by_local, &mut memo, &mut active);
    }
    for (local, route) in &by_local {
        let Some(full) = memo.get(local).cloned().flatten() else {
            continue;
        };
        // Zero-width pathless layout segments exist only to join their children in the
        // generated parent chain. They are not independently addressable screens.
        if route.path.is_empty() || full.contains('*') || generated_layout_route(route, &by_local) {
            continue;
        }
        let parameterized = full.contains('$');
        let paths = if parameterized {
            if full
                .split('/')
                .filter(|part| part.contains('$'))
                .any(|part| {
                    part.strip_prefix('$').is_none_or(|name| {
                        name.is_empty()
                            || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
                    })
                })
            {
                continue;
            }
            concrete_dynamic_paths(files, &scan, route, &full)
        } else {
            vec![full.clone()]
        };
        let Some(component) = tanstack_component(files, &scan, &route.module) else {
            continue;
        };
        if parameterized && paths.is_empty() {
            let id = format!("route-template:{full}");
            if !model.screens.iter().any(|screen| screen.id == id) {
                model.screens.push(m::Screen {
                    id,
                    name: full.clone(),
                    route_template: Some(full),
                    route: None,
                    component,
                    layout_chain: Vec::new(),
                    origin: m::Origin::Syntax,
                    location: route.location.clone(),
                });
            }
            continue;
        }
        for full in paths {
            if model
                .screens
                .iter()
                .any(|screen| screen.route.as_deref() == Some(full.as_str()))
            {
                continue;
            }
            let name = component
                .rsplit_once('#')
                .map(|(_, name)| name)
                .unwrap_or(component.as_str());
            model.screens.push(m::Screen {
                route_template: None,
                id: format!("route:{full}"),
                name: name.into(),
                route: Some(full),
                component: component.clone(),
                layout_chain: Vec::new(),
                origin: m::Origin::Syntax,
                location: route.location.clone(),
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::routes::test_support::write;
    use std::{fs, path::Path};

    #[test]
    fn tanstack_generated_pathless_inline_and_finite_dynamic_routes() {
        let project = tempfile::tempdir().expect("tempdir");
        let root = project.path();
        write(
            root,
            "tsconfig.json",
            r#"{"compilerOptions":{"baseUrl":".","paths":{"@/*":["./src/*"]}}}"#,
        );
        write(
            root,
            "src/main.tsx",
            "import { routeTree } from './routeTree.gen';\nconsole.log(routeTree);\n",
        );
        write(
            root,
            "src/routeTree.gen.ts",
            r#"import { Route as rootRouteImport } from './routes/__root'
import { Route as ClerkRouteRouteImport } from './routes/clerk/route'
import { Route as AuthenticatedRouteRouteImport } from './routes/_authenticated/route'
import { Route as ClerkauthRouteRouteImport } from './routes/clerk/(auth)/route'
import { Route as AuthenticatedSettingsRouteRouteImport } from './routes/_authenticated/settings/route'
import { Route as ClerkauthSignInRouteImport } from './routes/clerk/(auth)/sign-in'
import { Route as AuthenticatedErrorsErrorRouteImport } from './routes/_authenticated/errors/$error'
import { Route as AuthenticatedSettingsIndexRouteImport } from './routes/_authenticated/settings/index'

const ClerkRouteRoute = ClerkRouteRouteImport.update({
  id: '/clerk',
  path: '/clerk',
  getParentRoute: () => rootRouteImport,
} as any)
const AuthenticatedRouteRoute = AuthenticatedRouteRouteImport.update({
  id: '/_authenticated',
  getParentRoute: () => rootRouteImport,
} as any)
const ClerkauthRouteRoute = ClerkauthRouteRouteImport.update({
  id: '/(auth)',
  getParentRoute: () => ClerkRouteRoute,
} as any)
const AuthenticatedSettingsRouteRoute =
  AuthenticatedSettingsRouteRouteImport.update({
    id: '/settings',
    path: '/settings',
    getParentRoute: () => AuthenticatedRouteRoute,
  } as any)
const ClerkauthSignInRoute = ClerkauthSignInRouteImport.update({
  id: '/sign-in',
  path: '/sign-in',
  getParentRoute: () => ClerkauthRouteRoute,
} as any)
const AuthenticatedErrorsErrorRoute =
  AuthenticatedErrorsErrorRouteImport.update({
    id: '/errors/$error',
    path: '/errors/$error',
    getParentRoute: () => AuthenticatedRouteRoute,
  } as any)
const AuthenticatedSettingsIndexRoute =
  AuthenticatedSettingsIndexRouteImport.update({
    id: '/',
    path: '/',
    getParentRoute: () => AuthenticatedSettingsRouteRoute,
  } as any)

export const routeTree = rootRouteImport
"#,
        );
        write(
            root,
            "src/routes/__root.tsx",
            "export const Route = { component: () => <main /> };\n",
        );
        write(
            root,
            "src/routes/clerk/route.tsx",
            r#"import { createFileRoute, Outlet } from '@tanstack/react-router'
export const Route = createFileRoute('/clerk')({
  component: RouteComponent,
})
function RouteComponent() {
  return <Outlet />
}
"#,
        );
        write(
            root,
            "src/routes/_authenticated/route.tsx",
            r#"import { createFileRoute, Outlet } from '@tanstack/react-router'
export const Route = createFileRoute('/_authenticated')({
  component: RouteComponent,
})
function RouteComponent() {
  return <Outlet />
}
"#,
        );
        write(
            root,
            "src/routes/clerk/(auth)/route.tsx",
            r#"import { createFileRoute, Outlet } from '@tanstack/react-router'
export const Route = createFileRoute('/clerk/(auth)')({
  component: RouteComponent,
})
function RouteComponent() {
  return <Outlet />
}
"#,
        );
        write(
            root,
            "src/routes/clerk/(auth)/sign-in.tsx",
            r#"import { createFileRoute } from '@tanstack/react-router'
export const Route = createFileRoute('/clerk/(auth)/sign-in')({
  component: () => <main>Sign in</main>,
})
"#,
        );
        write(
            root,
            "src/routes/_authenticated/settings/route.tsx",
            r#"import { createFileRoute, Outlet } from '@tanstack/react-router'
export const Route = createFileRoute('/_authenticated/settings')({
  component: RouteComponent,
})
function RouteComponent() {
  return <Outlet />
}
"#,
        );
        write(
            root,
            "src/routes/_authenticated/settings/index.tsx",
            r#"import { createFileRoute } from '@tanstack/react-router'
export const Route = createFileRoute('/_authenticated/settings/')({
  component: () => <main>Settings</main>,
})
"#,
        );
        for (file, component) in [
            ("unauthorized-error", "UnauthorisedError"),
            ("forbidden", "ForbiddenError"),
            ("not-found-error", "NotFoundError"),
            ("general-error", "GeneralError"),
            ("maintenance-error", "MaintenanceError"),
        ] {
            write(
                root,
                &format!("src/features/errors/{file}.tsx"),
                &format!("export function {component}() {{ return <main /> }}\n"),
            );
        }
        write(
            root,
            "src/routes/_authenticated/errors/$error.tsx",
            r#"import { createFileRoute } from '@tanstack/react-router'
import type { ComponentType } from 'react'
import { UnauthorisedError } from '@/features/errors/unauthorized-error'
import { ForbiddenError } from '@/features/errors/forbidden'
import { NotFoundError } from '@/features/errors/not-found-error'
import { GeneralError } from '@/features/errors/general-error'
import { MaintenanceError } from '@/features/errors/maintenance-error'

export const Route = createFileRoute('/_authenticated/errors/$error')({
  component: RouteComponent,
})

function RouteComponent() {
  const errorMap: Record<string, ComponentType> = {
    unauthorized: UnauthorisedError,
    forbidden: ForbiddenError,
    'not-found': NotFoundError,
    'internal-server-error': GeneralError,
    'maintenance-error': MaintenanceError,
  }
  const { error } = Route.useParams()
  const ErrorView = errorMap[error] || NotFoundError
  return <ErrorView />
}
"#,
        );
        let model = crate::extract(root, Path::new("src/main.tsx")).expect("extract");
        let mut routes: Vec<_> = model
            .screens
            .iter()
            .filter_map(|screen| screen.route.as_deref())
            .collect();
        routes.sort();
        assert_eq!(
            routes,
            [
                "/clerk/sign-in",
                "/errors/forbidden",
                "/errors/internal-server-error",
                "/errors/maintenance-error",
                "/errors/not-found",
                "/errors/unauthorized",
                "/settings",
            ]
        );
        let sign_in = model
            .screens
            .iter()
            .find(|screen| screen.route.as_deref() == Some("/clerk/sign-in"))
            .expect("sign-in screen");
        assert!(sign_in.component.ends_with("sign-in.tsx#Route"));
        let settings = model
            .screens
            .iter()
            .find(|screen| screen.route.as_deref() == Some("/settings"))
            .expect("settings screen");
        assert!(settings.component.contains("settings/index.tsx#"));
    }

    #[test]
    fn named_parameters_link_the_index_leaf_without_concrete_values() {
        let root = tempfile::tempdir().expect("fixture");
        let write =
            |path: &str, text: &str| fs::write(root.path().join(path), text).expect("write");
        write("main.tsx", "import './tree';");
        write(
            "tree.ts",
            r#"import {Route as rootRoute} from './root';
import {Route as HouseSource} from './house';
import {Route as IndexSource} from './index';
import {Route as WildSource} from './wild';
const HouseRoute=HouseSource.update({getParentRoute:()=>rootRoute,path:'/houses/$houseId'});
const IndexRoute=IndexSource.update({getParentRoute:()=>HouseRoute,path:'/'});
const WildRoute=WildSource.update({getParentRoute:()=>rootRoute,path:'/$'});"#,
        );
        for (path, name) in [
            ("root.tsx", "Root"),
            ("house.tsx", "Frame"),
            ("index.tsx", "Inventory"),
            ("wild.tsx", "Wildcard"),
        ] {
            write(
                path,
                &format!(
                    "export const Route={{component:{name}}}; export function {name}(){{return <main>{name}</main>;}}"
                ),
            );
        }
        let model = crate::extract(root.path(), Path::new("main.tsx")).expect("model");
        let templates: Vec<_> = model
            .screens
            .iter()
            .filter(|s| s.route_template.is_some())
            .collect();
        assert_eq!(templates.len(), 1);
        assert_eq!(
            templates[0].route_template.as_deref(),
            Some("/houses/$houseId")
        );
        assert_eq!(templates[0].component, "index.tsx#Inventory");
        assert!(templates[0].route.is_none());
    }
}
