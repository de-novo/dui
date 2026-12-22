//! Turns arrays of route objects that reach a router package into screens.

use super::{
    expressions::{
        MAX_STATIC_DEPTH, descendants, identifier_expression_located, object_value, unwrap_static,
    },
    markup::open_tag,
    paths::{join_route, normalize_route, parameterized_route, wildcard_route},
    static_values::{static_string, string_literal},
};
use crate::{
    symbols::{Files, symbol},
    syntax::{File, children, field, first},
};
use dui_core::source_model as m;
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::Node as Ast;

pub(super) struct RouteCandidate {
    route: String,
    component: String,
    location: m::Location,
    depth: usize,
    template: bool,
}

pub(super) struct RouteScan<'a> {
    pub(super) files: &'a Files,
    pub(super) components: &'a BTreeSet<String>,
    pub(super) candidates: Vec<RouteCandidate>,
    pub(super) diagnostics: Vec<m::Diagnostic>,
    pub(super) scanned_arrays: BTreeSet<(String, usize)>,
}

fn pair_value<'a>(file: &File, object: Ast<'a>, key: &str) -> Option<Ast<'a>> {
    object_value(file, object, key)
}

fn external_import(files: &Files, file: &File, local: &str) -> bool {
    let Some((module, _)) = file.bindings.get(local) else {
        return false;
    };
    module.contains("node_modules/") || !files.contains_key(module)
}

fn external_callee(files: &Files, file: &File, call: Ast<'_>) -> bool {
    let Some(function) = field(call, "function").map(unwrap_static) else {
        return false;
    };
    match function.kind() {
        "identifier" => external_import(files, file, file.text(function)),
        "member_expression" => field(function, "object")
            .map(unwrap_static)
            .is_some_and(|object| {
                object.kind() == "identifier" && external_import(files, file, file.text(object))
            }),
        _ => false,
    }
}

fn external_jsx_tag(files: &Files, file: &File, open: Ast<'_>) -> bool {
    let Some(name) = field(open, "name") else {
        return false;
    };
    match name.kind() {
        "identifier" => external_import(files, file, file.text(name)),
        "member_expression" => field(name, "object")
            .map(unwrap_static)
            .is_some_and(|object| {
                object.kind() == "identifier" && external_import(files, file, file.text(object))
            }),
        _ => false,
    }
}

fn arrays_in_expression<'a>(
    files: &'a Files,
    file: &'a File,
    node: Ast<'a>,
    depth: usize,
    out: &mut Vec<(&'a File, Ast<'a>)>,
) {
    if depth > MAX_STATIC_DEPTH {
        return;
    }
    let node = unwrap_static(node);
    if node.kind() == "array" {
        out.push((file, node));
        return;
    }
    if node.kind() == "identifier" {
        if let Some((owner, expression)) =
            identifier_expression_located(files, file, node, file.text(node), depth + 1)
        {
            arrays_in_expression(files, owner, expression, depth + 1, out);
        }
        return;
    }
    if node.kind() == "object" {
        for pair in children(node) {
            if pair.kind() != "pair" {
                continue;
            }
            if let Some(value) = field(pair, "value") {
                arrays_in_expression(files, file, value, depth + 1, out);
            }
        }
    }
}

fn expression_arrays<'a>(
    files: &'a Files,
    file: &'a File,
    node: Ast<'a>,
) -> Vec<(&'a File, Ast<'a>)> {
    let mut out = Vec::new();
    arrays_in_expression(files, file, node, 0, &mut out);
    out
}

fn array_node<'a>(
    files: &'a Files,
    file: &'a File,
    node: Ast<'a>,
    depth: usize,
) -> Option<(&'a File, Ast<'a>)> {
    if depth > MAX_STATIC_DEPTH {
        return None;
    }
    let node = unwrap_static(node);
    if node.kind() == "array" {
        return Some((file, node));
    }
    if node.kind() == "identifier" {
        return identifier_expression_located(files, file, node, file.text(node), depth + 1)
            .and_then(|(owner, expression)| array_node(files, owner, expression, depth + 1));
    }
    None
}

impl<'a> RouteScan<'a> {
    pub(super) fn component_id(&self, file: &File, name: &str) -> Option<String> {
        let (target, exported) = symbol(self.files, file, name)?;
        let id = format!("{}#{exported}", target.path);
        self.components.contains(&id).then_some(id)
    }

    fn lazy_component(
        &self,
        file: &'a File,
        lazy: Ast<'a>,
    ) -> Result<Option<String>, m::Diagnostic> {
        for node in descendants(lazy) {
            if node.kind() != "call_expression"
                || field(node, "function").is_none_or(|f| f.kind() != "import")
            {
                continue;
            }
            let Some(request) = field(node, "arguments")
                .and_then(first)
                .and_then(|argument| string_literal(file, argument))
            else {
                continue;
            };
            let Some(module) = file.dynamic_imports.get(&request) else {
                continue;
            };
            let Some(target) = self.files.get(module) else {
                continue;
            };
            let resolved = crate::module_exports::resolve_default_export(self.files, target)
                .map_err(|error| m::Diagnostic {
                    code: "unresolved-default-export".into(),
                    message: format!("{}: {}", target.path, error.reason),
                    location: error.location,
                })?;
            let (target, exported) = resolved;
            if target.renderable_component_declaration(exported).is_none() {
                return Ok(None);
            }
            let id = format!("{}#{exported}", target.path);
            return Ok(self.components.contains(&id).then_some(id));
        }
        Ok(None)
    }

    fn expression_component(
        &mut self,
        file: &'a File,
        expression: Ast<'a>,
        depth: usize,
    ) -> Option<String> {
        if depth > MAX_STATIC_DEPTH {
            return None;
        }
        let expression = unwrap_static(expression);
        if expression.kind() == "identifier" {
            let name = file.text(expression);
            if let Some(component) = self.component_id(file, name) {
                return Some(component);
            }
            let (owner, resolved) =
                identifier_expression_located(self.files, file, expression, name, depth + 1)?;
            if owner.path == file.path && resolved.id() == expression.id() {
                return None;
            }
            if let Some(component) = self.expression_component(owner, resolved, depth + 1) {
                return Some(component);
            }
            return self.lazy_component_checked(owner, resolved);
        }
        if matches!(
            expression.kind(),
            "jsx_element" | "jsx_self_closing_element"
        ) {
            return self.jsx_component(file, expression);
        }
        self.lazy_component_checked(file, expression)
    }

    fn lazy_component_checked(&mut self, file: &'a File, lazy: Ast<'a>) -> Option<String> {
        match self.lazy_component(file, lazy) {
            Ok(component) => component,
            Err(diagnostic) => {
                self.diagnostics.push(diagnostic);
                None
            }
        }
    }

    fn jsx_component(&self, file: &'a File, jsx: Ast<'a>) -> Option<String> {
        let jsx = unwrap_static(jsx);
        if !matches!(jsx.kind(), "jsx_element" | "jsx_self_closing_element") {
            return None;
        }
        descendants(jsx).into_iter().find_map(|node| {
            if !matches!(node.kind(), "jsx_element" | "jsx_self_closing_element") {
                return None;
            }
            let open = field(node, "open_tag").unwrap_or(node);
            let name = file.name(open, "name")?;
            self.component_id(file, name)
        })
    }

    fn object_component(&mut self, file: &'a File, object: Ast<'a>) -> Option<String> {
        if let Some(lazy) = pair_value(file, object, "lazy")
            && let Some(component) = self.lazy_component_checked(file, lazy)
        {
            return Some(component);
        }
        if let Some(element) = pair_value(file, object, "element")
            && let Some(component) = self.jsx_component(file, element)
        {
            return Some(component);
        }
        for key in ["Component", "component"] {
            if let Some(component) = pair_value(file, object, key)
                && let Some(component) = self.expression_component(file, component, 0)
            {
                return Some(component);
            }
        }
        None
    }

    fn scan_arrays(&mut self, arrays: Vec<(&'a File, Ast<'a>)>) {
        for (owner, array) in arrays {
            if self
                .scanned_arrays
                .insert((owner.path.clone(), array.start_byte()))
            {
                self.visit_array(owner, array, "", 0);
            }
        }
    }

    fn scan_call(&mut self, file: &'a File, call: Ast<'a>) {
        if !external_callee(self.files, file, call) {
            return;
        }
        let arrays = field(call, "arguments")
            .map(children)
            .unwrap_or_default()
            .into_iter()
            .flat_map(|argument| expression_arrays(self.files, file, argument))
            .collect();
        self.scan_arrays(arrays);
    }

    fn scan_jsx(&mut self, file: &'a File, jsx: Ast<'a>) {
        let open = open_tag(jsx);
        if !external_jsx_tag(self.files, file, open) {
            return;
        }
        let arrays = children(open)
            .into_iter()
            .filter(|node| node.kind() == "jsx_attribute")
            .filter_map(|attribute| children(attribute).get(1).copied())
            .flat_map(|value| expression_arrays(self.files, file, value))
            .collect();
        self.scan_arrays(arrays);
    }

    fn visit_array(&mut self, file: &'a File, array: Ast<'a>, parent: &str, depth: usize) {
        for child in children(array) {
            if child.kind() == "object" {
                self.visit_object(file, child, parent, depth);
            }
        }
    }

    fn visit_object(&mut self, file: &'a File, object: Ast<'a>, parent: &str, depth: usize) {
        let path_node = pair_value(file, object, "path");
        let path = path_node.and_then(|node| static_string(self.files, file, node));
        let location = path_node
            .map(|node| file.loc(node))
            .unwrap_or_else(|| file.loc(object));
        if path_node.is_some() && path.is_none() {
            self.diagnostics.push(m::Diagnostic {
                code: "unresolved-route".into(),
                message: "Route path must be a statically resolvable string".into(),
                location: Some(location.clone()),
            });
        }
        let index = pair_value(file, object, "index")
            .is_some_and(|node| unwrap_static(node).kind() == "true");
        let mut base = parent.to_owned();
        let mut declares_screen = false;
        if let Some(path) = path {
            if wildcard_route(&path) {
                self.diagnostics.push(m::Diagnostic {
                    code: "unsupported-route".into(),
                    message: "Wildcard routes are not named screens".into(),
                    location: Some(location),
                });
                return;
            }
            base = join_route(parent, &path);
            declares_screen = true;
        } else if index {
            base = normalize_route(parent);
            declares_screen = true;
        }
        if declares_screen && let Some(component) = self.object_component(file, object) {
            self.candidates.push(RouteCandidate {
                template: parameterized_route(&base),
                route: base.clone(),
                component,
                location,
                depth,
            });
        }
        if let Some(children_node) = pair_value(file, object, "children")
            && let Some((owner, children_array)) = array_node(self.files, file, children_node, 0)
        {
            self.visit_array(owner, children_array, &base, depth + 1);
        }
    }
}

fn renders_no_ui(model: &m::SourceModel, component: &str) -> bool {
    let Some(component) = model
        .components
        .iter()
        .find(|candidate| candidate.id == component)
    else {
        return false;
    };
    match &component.root {
        m::Node::Text(text) => text
            .parts
            .iter()
            .all(|part| matches!(part, m::Expr::Literal { value } if value.is_null())),
        m::Node::Fragment(fragment) => fragment.children.is_empty(),
        _ => false,
    }
}

pub(super) fn discover_object_routes(files: &Files, model: &mut m::SourceModel) {
    let components: BTreeSet<String> = model
        .components
        .iter()
        .map(|component| component.id.clone())
        .collect();
    let mut scan = RouteScan {
        files,
        components: &components,
        candidates: Vec::new(),
        diagnostics: Vec::new(),
        scanned_arrays: BTreeSet::new(),
    };
    for file in files.values().filter(|file| !file.path.ends_with(".css")) {
        for node in descendants(file.tree.root_node()) {
            match node.kind() {
                "call_expression" => scan.scan_call(file, node),
                "jsx_element" | "jsx_self_closing_element" => scan.scan_jsx(file, node),
                _ => {}
            }
        }
    }
    let mut by_route: BTreeMap<String, Vec<RouteCandidate>> = BTreeMap::new();
    for candidate in scan.candidates {
        by_route
            .entry(candidate.route.clone())
            .or_default()
            .push(candidate);
    }
    for (route, candidates) in by_route {
        let mut chosen_index = 0;
        for (index, candidate) in candidates.iter().enumerate() {
            if candidate.depth > candidates[chosen_index].depth {
                chosen_index = index;
            }
        }
        let chosen = &candidates[chosen_index];
        for (index, duplicate) in candidates.iter().enumerate() {
            if index != chosen_index {
                scan.diagnostics.push(m::Diagnostic {
                    code: "duplicate-route".into(),
                    message: format!(
                        "{route}: using the deepest declaration; parent layout composition is not represented"
                    ),
                    location: Some(duplicate.location.clone()),
                });
            }
        }
        if renders_no_ui(model, &chosen.component) {
            scan.diagnostics.push(m::Diagnostic {
                code: "unresolved-route".into(),
                message: format!(
                    "{route}: route component renders no UI; redirect-only or behavior-only routes are not screens"
                ),
                location: Some(chosen.location.clone()),
            });
            continue;
        }
        let id = if chosen.template {
            format!("route-template:{route}")
        } else {
            format!("route:{route}")
        };
        if model.screens.iter().any(|screen| screen.id == id) {
            continue;
        }
        let name = chosen
            .component
            .rsplit_once('#')
            .map(|(_, name)| name)
            .unwrap_or(chosen.component.as_str());
        model.screens.push(m::Screen {
            route_template: chosen.template.then(|| route.clone()),
            id,
            name: name.into(),
            route: (!chosen.template).then(|| route.clone()),
            component: chosen.component.clone(),
            layout_chain: Vec::new(),
            origin: m::Origin::Syntax,
            location: chosen.location.clone(),
        });
    }
    model.diagnostics.extend(scan.diagnostics);
}

#[cfg(test)]
mod tests {
    use crate::routes::test_support::write;
    use std::path::Path;

    fn routed(model: &dui_core::source_model::SourceModel) -> Vec<(Option<&str>, Option<&str>)> {
        let mut out: Vec<_> = model
            .screens
            .iter()
            .map(|screen| (screen.route.as_deref(), screen.route_template.as_deref()))
            .filter(|(route, template)| route.is_some() || template.is_some())
            .collect();
        out.sort_unstable();
        out
    }

    #[test]
    fn object_arrays_flowing_to_an_imported_factory_become_screens() {
        let project = tempfile::tempdir().expect("fixture");
        let root = project.path();
        write(
            root,
            "src/main.tsx",
            r#"import { boot } from "./router";
boot();
"#,
        );
        write(
            root,
            "src/router.tsx",
            r#"import { createRouter } from "router-package";
import { lazy } from "view-runtime";
import Home from "./pages/home";
import Settings from "./pages/settings";
import GeneralSettings from "./pages/general-settings";
import Missing from "./pages/missing";
import Redirective from "./pages/redirective";
import NullRedirect from "./pages/null-redirect";
const lazyProject = (load: () => Promise<unknown>) => lazy(load);
const Details = lazyProject(() => import("./pages/details"));
export function boot() {
  return createRouter({
    routes: [
      { path: "/", component: Home },
      { path: "/items/:itemId", component: Details },
      { path: "/settings", component: Settings, children: [
        { path: "general", component: GeneralSettings },
      ] },
      { path: "/missing", component: Missing },
      { path: "/redirect", component: Redirective },
      { path: "/null-redirect", component: NullRedirect },
      { path: "/*rest", component: Missing },
    ],
  });
}
"#,
        );
        for (path, name) in [
            ("home", "Home"),
            ("settings", "Settings"),
            ("general-settings", "GeneralSettings"),
            ("missing", "Missing"),
            ("redirective", "Redirective"),
        ] {
            write(
                root,
                &format!("src/pages/{path}.tsx"),
                &format!("export default function {name}() {{ return <main />; }}\n"),
            );
        }
        write(
            root,
            "src/pages/null-redirect.tsx",
            "import { useNavigate, onSettled } from \"runtime-package\";\nexport default function NullRedirect() { const navigate = useNavigate(); onSettled(() => { navigate('/'); }); return null; }\n",
        );
        write(
            root,
            "src/pages/details.tsx",
            "import { Details } from \"./details-impl\";\nexport default Details;\n",
        );
        write(
            root,
            "src/pages/details-impl.tsx",
            "export function Details() { return <main />; }\n",
        );

        let model = crate::extract(root, Path::new("src/main.tsx")).expect("extract");
        assert_eq!(
            routed(&model),
            [
                (None, Some("/items/:itemId")),
                (Some("/"), None),
                (Some("/missing"), None),
                (Some("/redirect"), None),
                (Some("/settings"), None),
                (Some("/settings/general"), None),
            ]
        );
        assert!(
            model
                .diagnostics
                .iter()
                .any(|diagnostic| diagnostic.code == "unresolved-route"
                    && diagnostic.message.contains("/null-redirect"))
        );

        let details = model
            .screens
            .iter()
            .find(|screen| screen.route_template.as_deref() == Some("/items/:itemId"))
            .expect("details template");
        assert_eq!(details.component, "src/pages/details-impl.tsx#Details");
        assert!(
            model
                .diagnostics
                .iter()
                .any(|diagnostic| diagnostic.code == "unsupported-route")
        );
    }

    #[test]
    fn object_arrays_flowing_to_an_imported_jsx_prop_become_screens() {
        let project = tempfile::tempdir().expect("fixture");
        let root = project.path();
        write(
            root,
            "src/main.tsx",
            r#"import { Router } from "router-package";
import Home from "./home";
const routes = [{ path: "/", component: Home }];
export function App() { return <Router routes={routes} />; }
"#,
        );
        write(
            root,
            "src/home.tsx",
            "export default function Home() { return <main />; }
",
        );
        let model = crate::extract(root, Path::new("src/main.tsx")).expect("extract");
        assert_eq!(routed(&model), [(Some("/"), None)]);
    }

    #[test]
    fn arrays_without_router_flow_do_not_become_screens() {
        for (name, body) in [
            (
                "links",
                r#"export function App() {
  const items = [
    { path: "/", component: Home, icon: "home" },
    { path: "/settings", component: Settings, icon: "settings" },
  ];
  return <nav>{items.map((item) => <a href={item.path}>{item.icon}</a>)}</nav>;
}
function Home() { return <main />; }
function Settings() { return <main />; }
"#,
            ),
            (
                "local",
                r#"import Home from "./home";
const routes = [{ path: "/", component: Home }];
function useLocal(value: unknown) { return value; }
useLocal(routes);
export function App() { return <Home />; }
"#,
            ),
        ] {
            let project = tempfile::tempdir().expect(name);
            let root = project.path();
            write(root, "src/main.tsx", body);
            write(
                root,
                "src/home.tsx",
                "export default function Home() { return <main />; }\n",
            );
            let model = crate::extract(root, Path::new("src/main.tsx")).expect(name);
            assert_eq!(routed(&model), [], "{name}");
        }
    }

    #[test]
    fn non_literal_paths_do_not_become_screens() {
        let project = tempfile::tempdir().expect("fixture");
        let root = project.path();
        write(
            root,
            "src/main.tsx",
            r#"import { createRouter } from "router-package";
import Home from "./home";
declare const runtimePath: string;
createRouter([{ path: runtimePath, component: Home }]);
export function App() { return <Home />; }
"#,
        );
        write(
            root,
            "src/home.tsx",
            "export default function Home() { return <main />; }\n",
        );
        let model = crate::extract(root, Path::new("src/main.tsx")).expect("extract");
        assert_eq!(routed(&model), []);
        assert!(
            model
                .diagnostics
                .iter()
                .any(|diagnostic| diagnostic.code == "unresolved-route")
        );
    }
}
