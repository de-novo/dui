//! Turns a generated TanStack route tree into screens.

use super::{
    expressions::{descendants, object_value, unwrap_static},
    parameter_values::finite_parameter_values,
    paths::normalize_route,
    screens::{Address, Components, has_screen, screen},
    static_values::static_string,
};
use crate::{
    symbols::Files,
    syntax::{File, field, first},
};
use dui_core::source_model as m;
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::Node as Ast;

/// One `const Local = Source.update({ … })` of a generated route tree.
struct TanstackRoute {
    local: String,
    module: String,
    path: String,
    parent: String,
    location: m::Location,
}

fn tanstack_updates(files: &Files) -> Vec<TanstackRoute> {
    files
        .values()
        .filter(|file| !file.path.ends_with(".css"))
        .flat_map(|file| {
            file.declarations()
                .into_iter()
                .filter_map(|declaration| tanstack_update(files, file, declaration))
        })
        .collect()
}

fn tanstack_update(files: &Files, file: &File, declaration: Ast<'_>) -> Option<TanstackRoute> {
    if declaration.kind() != "variable_declarator" {
        return None;
    }
    let local = file.name(declaration, "name").filter(|name| {
        !name.is_empty()
            && name
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
    })?;
    let call = field(declaration, "value")
        .map(unwrap_static)
        .filter(|call| call.kind() == "call_expression")?;
    let module = updated_route_module(file, call)?;
    let options = field(call, "arguments")
        .and_then(first)
        .map(unwrap_static)
        .filter(|node| node.kind() == "object")?;
    let parent = descendants(object_value(file, options, "getParentRoute")?)
        .into_iter()
        .find(|node| node.kind() == "identifier" && file.text(*node) != "getParentRoute")
        .map(|node| file.text(node).to_owned())
        .unwrap_or_default();
    // Pathless TanStack layout routes omit `path` but still participate in the
    // generated parent chain. Keep them as zero-width segments rather than dropping
    // the whole subtree; route nodes themselves are filtered out below.
    let path = object_value(file, options, "path")
        .and_then(|node| static_string(files, file, node))
        .unwrap_or_default();
    Some(TanstackRoute {
        local: local.to_owned(),
        module: module.to_owned(),
        path,
        parent,
        location: file.loc(options),
    })
}

/// The module whose exported `Route` the call updates.
fn updated_route_module<'a>(file: &'a File, call: Ast<'a>) -> Option<&'a str> {
    let method = field(call, "function")
        .map(unwrap_static)
        .filter(|method| method.kind() == "member_expression")?;
    if file.name(method, "property") != Some("update") {
        return None;
    }
    let receiver = field(method, "object")
        .map(unwrap_static)
        .filter(|receiver| receiver.kind() == "identifier")?;
    let (module, exported) = file.bindings.get(file.text(receiver))?;
    (exported == "Route").then_some(module)
}

/// The routes a template stands for when its one parameter selects from a closed map.
fn concrete_dynamic_paths(
    file: &File,
    component: &str,
    full: &str,
    components: &Components<'_>,
) -> Vec<String> {
    let segments: Vec<&str> = full.split('/').filter(|part| !part.is_empty()).collect();
    let dynamic: Vec<usize> = segments
        .iter()
        .enumerate()
        .filter_map(|(index, part)| part.starts_with('$').then_some(index))
        .collect();
    let &[dynamic] = dynamic.as_slice() else {
        return Vec::new();
    };
    finite_parameter_values(file, component, &segments[dynamic][1..], components)
        .into_iter()
        .map(|key| {
            let mut parts = segments.clone();
            parts[dynamic] = key.as_str();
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

/// The component of the first object in the file that names one.
fn tanstack_component(file: &File, components: &Components<'_>) -> Option<String> {
    descendants(file.tree.root_node())
        .into_iter()
        .filter(|node| node.kind() == "object")
        .filter_map(|options| object_value(file, options, "component"))
        .map(unwrap_static)
        .find_map(|component| match component.kind() {
            "identifier" => components.named(file, file.text(component)),
            "arrow_function" | "function_expression" => components.exported(file, "Route"),
            _ => None,
        })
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
    let by_local: BTreeMap<_, _> = tanstack_updates(files)
        .into_iter()
        .map(|route| (route.local.clone(), route))
        .collect();
    if by_local.is_empty() {
        return;
    }
    let components = Components::of(files, model);
    let mut memo = BTreeMap::new();
    for local in by_local.keys() {
        tanstack_full_path(local, &by_local, &mut memo, &mut BTreeSet::new());
    }
    for (local, route) in &by_local {
        let Some(full) = memo.remove(local).flatten() else {
            continue;
        };
        // Zero-width pathless layout segments exist only to join their children in the
        // generated parent chain. They are not independently addressable screens.
        if route.path.is_empty()
            || full.contains('*')
            || generated_layout_route(route, &by_local)
            || !parameters_are_named(&full)
        {
            continue;
        }
        let Some((file, component)) = files
            .get(&route.module)
            .and_then(|file| Some((file, tanstack_component(file, &components)?)))
        else {
            continue;
        };
        if !full.contains('$') {
            add_route_screens(model, vec![full], &component, &route.location);
            continue;
        }
        let paths = concrete_dynamic_paths(file, &component, &full, &components);
        if paths.is_empty() {
            add_template_screen(model, full, component, &route.location);
        } else {
            add_route_screens(model, paths, &component, &route.location);
        }
    }
}

fn parameters_are_named(full: &str) -> bool {
    full.split('/')
        .filter(|part| part.contains('$'))
        .all(|part| {
            part.strip_prefix('$').is_some_and(|name| {
                !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
            })
        })
}

fn add_template_screen(
    model: &mut m::SourceModel,
    template: String,
    component: String,
    location: &m::Location,
) {
    let screen = m::Screen {
        name: template.clone(),
        ..screen(Address::Template(template), component, location.clone())
    };
    if !has_screen(model, &screen.id) {
        model.screens.push(screen);
    }
}

fn add_route_screens(
    model: &mut m::SourceModel,
    routes: Vec<String>,
    component: &str,
    location: &m::Location,
) {
    for route in routes {
        let is_known = model
            .screens
            .iter()
            .any(|screen| screen.route.as_deref() == Some(route.as_str()));
        if !is_known {
            model.screens.push(screen(
                Address::Route(route),
                component.to_owned(),
                location.clone(),
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::routes::test_support::write;
    use std::{fs, path::Path};

    const GENERATED_TREE: &str = r#"import { Route as rootRouteImport } from './routes/__root'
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
"#;

    fn write_generated_routes(root: &Path) {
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
        write(root, "src/routeTree.gen.ts", GENERATED_TREE);
        write(
            root,
            "src/routes/__root.tsx",
            "export const Route = { component: () => <main /> };\n",
        );
        for (directory, route) in [
            ("clerk", "/clerk"),
            ("_authenticated", "/_authenticated"),
            ("clerk/(auth)", "/clerk/(auth)"),
            ("_authenticated/settings", "/_authenticated/settings"),
        ] {
            write(
                root,
                &format!("src/routes/{directory}/route.tsx"),
                &format!(
                    r#"import {{ createFileRoute, Outlet }} from '@tanstack/react-router'
export const Route = createFileRoute('{route}')({{
  component: RouteComponent,
}})
function RouteComponent() {{
  return <Outlet />
}}
"#
                ),
            );
        }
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
            "src/routes/_authenticated/settings/index.tsx",
            r#"import { createFileRoute } from '@tanstack/react-router'
export const Route = createFileRoute('/_authenticated/settings/')({
  component: () => <main>Settings</main>,
})
"#,
        );
    }

    /// A route whose one parameter selects its component from a closed map.
    fn write_error_route(root: &Path) {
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
    }

    #[test]
    fn tanstack_generated_pathless_inline_and_finite_dynamic_routes() {
        let project = tempfile::tempdir().expect("tempdir");
        let root = project.path();
        write_generated_routes(root);
        write_error_route(root);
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
