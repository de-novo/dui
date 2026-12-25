//! Screens and navigation edges that router configuration declares in source.
//!
//! This module reads syntax only. `static_values` evaluates a deliberately small constant-expression
//! subset, so route configuration files can be read without running project code. `object_routes`
//! and `tanstack` add screens; `links`, `navigation` and `redirects` add or resolve edges.

mod edges;
mod expressions;
mod links;
mod markup;
mod navigation;
mod object_routes;
mod parameter_values;
mod paths;
mod redirects;
mod route_lists;
mod screens;
mod static_values;
mod tanstack;
#[cfg(test)]
mod test_support;

use crate::symbols::Files;
use dui_core::source_model as m;
use links::resolve_link_targets;
use navigation::discover_navigate_edges;
use object_routes::discover_object_routes;
pub(crate) use paths::internal_route;
use redirects::discover_next_redirect_edges;
pub(crate) use static_values::static_string;
use tanstack::discover_tanstack_routes;

/// Adds React Router object-route screens and imperative navigation edges, then improves
/// declarative link targets that use the same constant-expression subset.
pub(crate) fn discover(files: &Files, model: &mut m::SourceModel) {
    discover_object_routes(files, model);
    discover_tanstack_routes(files, model);
    resolve_link_targets(files, model);
    discover_navigate_edges(files, model);
    discover_next_redirect_edges(files, model);
}

#[cfg(test)]
mod tests {
    use super::test_support::write;
    use dui_core::source_model as m;
    use std::path::Path;

    fn write_router_project(root: &Path) {
        write(
            root,
            "tsconfig.json",
            r#"{"compilerOptions":{"baseUrl":".","paths":{"@/*":["./src/*"]}}}"#,
        );
        write(
            root,
            "src/main.tsx",
            r#"import { createRouter } from "./router";
createRouter();
"#,
        );
        write(
            root,
            "src/config/paths.ts",
            r#"export const paths = {
  home: { path: "/", getHref: () => "/" },
  login: {
    path: "/login",
    getHref: (next?: string) => `/login${next ? `?next=${next}` : ""}`,
  },
  app: {
    root: { path: "/app", getHref: () => "/app" },
    dashboard: { path: "", getHref: () => "/app" },
    users: { path: "users", getHref: () => "/app/users" },
  },
} as const;
"#,
        );
        write(
            root,
            "src/router.tsx",
            r#"import { createBrowserRouter } from "react-router";
import { paths } from "@/config/paths";
import Shell from "./shell";

export const createRouter = () => createBrowserRouter([
  { path: paths.home.path, lazy: () => import("./routes/home").then((m) => m) },
  { path: paths.login.path, lazy: () => import("./routes/login").then((m) => m) },
  {
    path: paths.app.root.path,
    element: <Shell />,
    children: [
      { path: paths.app.dashboard.path, lazy: () => import("./routes/dashboard").then((m) => m) },
      { path: paths.app.users.path, lazy: () => import("./routes/users").then((m) => m) },
      { path: "*", lazy: () => import("./routes/missing").then((m) => m) },
    ],
  },
]);
"#,
        );
        write(
            root,
            "src/shell.tsx",
            "export default function Shell() { return <main />; }\n",
        );
        write(
            root,
            "src/button.tsx",
            r#"import * as React from "react";
const Button = React.forwardRef(function Button(props, ref) {
  return <button ref={ref} {...props} />;
});
export { Button };
"#,
        );
        write(
            root,
            "src/routes/home.tsx",
            r#"import { NavLink, useNavigate } from "react-router";
import { paths } from "@/config/paths";
import { Button } from "../button";

const HomeRoute = () => {
  const go = useNavigate();
  const start = () => {
    if (ready) {
      go(paths.app.dashboard.getHref());
    } else {
      go(paths.login.getHref());
    }
  };
  return <>
    <Button onClick={start}>Start</Button>
    <NavLink to={paths.login.getHref()}>Sign in</NavLink>
  </>;
};
export default HomeRoute;
"#,
        );
        for (file, name) in [
            ("login", "LoginRoute"),
            ("dashboard", "DashboardRoute"),
            ("users", "UsersRoute"),
            ("missing", "MissingRoute"),
        ] {
            write(
                root,
                &format!("src/routes/{file}.tsx"),
                &format!("export default function {name}() {{ return <main />; }}\n"),
            );
        }
    }

    #[test]
    fn object_routes_and_navigation_edges_use_statically_declared_syntax() {
        let project = tempfile::tempdir().expect("tempdir");
        let root = project.path();
        write_router_project(root);

        let model = crate::extract(root, Path::new("src/main.tsx")).expect("extract");
        let routes: Vec<_> = model
            .screens
            .iter()
            .filter_map(|screen| screen.route.as_deref())
            .collect();
        assert_eq!(routes, ["/", "/app", "/app/users", "/login"]);
        let app = model
            .screens
            .iter()
            .find(|screen| screen.route.as_deref() == Some("/app"))
            .expect("app screen");
        assert!(app.component.ends_with("dashboard.tsx#DashboardRoute"));
        assert!(
            model
                .diagnostics
                .iter()
                .any(|diagnostic| diagnostic.code == "duplicate-route")
        );
        assert!(
            model
                .diagnostics
                .iter()
                .any(|diagnostic| diagnostic.code == "unsupported-route")
        );

        let navigate: Vec<_> = model
            .edges
            .iter()
            .filter(|edge| edge.kind == m::EdgeKind::Navigate)
            .collect();
        assert_eq!(navigate.len(), 2);
        let destinations: Vec<_> = navigate
            .iter()
            .map(|edge| match &edge.to {
                m::EdgeTarget::Screen { screen } => screen.as_str(),
                _ => "unresolved",
            })
            .collect();
        assert_eq!(destinations, ["route:/app", "route:/login"]);
        assert!(
            model.edges.iter().any(|edge| {
                edge.kind == m::EdgeKind::Link
                    && matches!(&edge.to, m::EdgeTarget::Screen { screen } if screen == "route:/login")
            }),
            "NavLink target resolves to the login screen"
        );
        let relations = model.screen_edges();
        for edge in &navigate {
            assert!(
                relations
                    .iter()
                    .any(|relation| relation.from == "route:/" && relation.edge == edge.id),
                "landing relation for {}",
                edge.id
            );
        }
    }

    #[test]
    fn next_link_and_navigation_redirects_distinguish_static_and_dynamic_targets() {
        let project = tempfile::tempdir().expect("fixture");
        let root = project.path();
        write(
            root,
            "src/app/layout.tsx",
            r#"import Link from "next/link";
import { redirect } from "next/navigation";
const DOCS_URL = "/docs";
declare const signedIn: boolean;
declare const dynamicTarget: string;
export default function RootLayout({ children }: { children: React.ReactNode }) {
  if (!signedIn) {
    redirect("/login");
  }
  return (
    <div>
      <Link href="/pricing">Pricing</Link>
      <Link href={DOCS_URL}>Docs</Link>
      <Link href={dynamicTarget}>Dynamic</Link>
      <Link href={`/orders/${dynamicTarget}`}>Template</Link>
      <a href="/about">About</a>
      {children}
    </div>
  );
}
"#,
        );
        write(
            root,
            "src/app/page.tsx",
            r#"import { redirect } from "next/navigation";
export default function Home() {
  redirect("/dashboard");
}
"#,
        );
        write(
            root,
            "src/app/legacy/page.ts",
            r#"import { permanentRedirect } from "next/navigation";
export default function Legacy() {
  permanentRedirect("/pricing");
}
"#,
        );
        write(
            root,
            "src/app/jump/page.tsx",
            r#"import { redirect } from "next/navigation";
export default function Jump({ searchParams }: { searchParams: { next: string } }) {
  redirect(searchParams.next);
}
"#,
        );
        let entries = vec![
            std::path::PathBuf::from("src/app/layout.tsx"),
            std::path::PathBuf::from("src/app/page.tsx"),
            std::path::PathBuf::from("src/app/legacy/page.ts"),
            std::path::PathBuf::from("src/app/jump/page.tsx"),
        ];
        let (model, defaults) =
            crate::extract_entries_with_oracle_and_defaults(root, &entries, None)
                .expect("extract next entries");

        let route_targets: Vec<&str> = model
            .edges
            .iter()
            .filter_map(|edge| match &edge.to {
                dui_core::source_model::EdgeTarget::Route { route } => Some(route.as_str()),
                dui_core::source_model::EdgeTarget::Screen { .. }
                | dui_core::source_model::EdgeTarget::Opaque { .. } => None,
            })
            .collect();
        assert!(route_targets.contains(&"/pricing"));
        assert!(route_targets.contains(&"/docs"));
        assert!(route_targets.contains(&"/about"));
        assert!(route_targets.contains(&"/login"));

        let opaque_links = model
            .edges
            .iter()
            .filter(|edge| {
                edge.kind == dui_core::source_model::EdgeKind::Link
                    && matches!(edge.to, dui_core::source_model::EdgeTarget::Opaque { .. })
            })
            .count();
        assert_eq!(opaque_links, 2);

        assert!(matches!(
            defaults.get("src/app/page.tsx"),
            Some(crate::module_exports::ModuleDefaultExport::Resolved {
                renderable: false,
                redirect: Some(crate::module_exports::ModuleDefaultRedirect::Route { route, evidence, .. }),
                ..
            }) if route == "/dashboard" && evidence == "next/navigation:redirect"
        ));
        assert!(matches!(
            defaults.get("src/app/legacy/page.ts"),
            Some(crate::module_exports::ModuleDefaultExport::Resolved {
                renderable: false,
                redirect: Some(crate::module_exports::ModuleDefaultRedirect::Route { route, evidence, .. }),
                ..
            }) if route == "/pricing" && evidence == "next/navigation:permanentRedirect"
        ));
        assert!(matches!(
            defaults.get("src/app/jump/page.tsx"),
            Some(crate::module_exports::ModuleDefaultExport::Resolved {
                renderable: false,
                redirect: Some(crate::module_exports::ModuleDefaultRedirect::Unresolved { evidence, .. }),
                ..
            }) if evidence == "next/navigation:redirect"
        ));
    }
}
