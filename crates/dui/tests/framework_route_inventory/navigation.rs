//! Links between the routes.

use super::runtime_targets::temp_fixture_copy;
use super::successful_model;
use dui_core::source_model as m;
use serde_json::Value;
use std::fs;

#[test]
fn sveltekit_navigation_extracts_provable_links_and_keeps_dynamic_and_script_unresolved() {
    let (_dir, project) = temp_fixture_copy("sveltekit", "sveltekit-nav-");
    fs::write(
        project.join("src/routes/+layout.svelte"),
        "<nav><a href=\"/\">Home</a><a href=\"/users\">Users</a></nav><slot />\n",
    )
    .expect("write layout");
    fs::write(
        project.join("src/routes/(app)/+page.svelte"),
        concat!(
            "<script lang=\"ts\">\n",
            "  import { goto } from '$app/navigation';\n",
            "  const userId = '42';\n",
            "  function openProfile() { goto('/users'); }\n",
            "</script>\n",
            "<h1>Home</h1>\n",
            "<a href=\"/users\">Directory</a>\n",
            "<a href=\"/users/42\">User 42</a>\n",
            "<a href={`/users/${userId}`}>Dynamic Profile</a>\n",
        ),
    )
    .expect("write home page");

    let (report, model, graph) = successful_model(&project);
    assert_eq!(report["browser"], Value::Null);
    assert!(
        model.edges.iter().any(|edge| {
            edge.kind == m::EdgeKind::Link
                && edge.origin == m::Origin::Syntax
                && edge.location.file == "src/routes/(app)/+page.svelte"
                && edge.location.line == 7
                && matches!(&edge.to, m::EdgeTarget::Screen { screen } if screen == "route:/users")
        }),
        "provable static literal link recorded with provenance: {:?}",
        model.edges
    );
    assert!(
        model.edges.iter().any(|edge| {
            edge.kind == m::EdgeKind::Link
                && edge.location.file == "src/routes/(app)/+page.svelte"
                && edge.address.as_deref() == Some("/users/42")
                && matches!(&edge.to, m::EdgeTarget::Screen { screen } if screen == "route:/users/[id]")
        }),
        "no element keeps this address, so the edge does: {:?}",
        model.edges
    );
    assert_eq!(
        (model.edges.iter())
            .filter(|edge| edge.address.is_some())
            .count(),
        1,
        "only that link needs it: {:?}",
        model.edges
    );
    assert!(
        !(model.diagnostics.iter()).any(|one| one.code == "unresolved-link"),
        "{:?}",
        model.diagnostics
    );
    assert!(
        model.edges.iter().any(|edge| {
            edge.kind == m::EdgeKind::Link
                && edge.location.file == "src/routes/(app)/+page.svelte"
                && matches!(&edge.to, m::EdgeTarget::Opaque { .. })
        }),
        "dynamic template href stays explicitly unresolved: {:?}",
        model.edges
    );
    assert!(
        model.edges.iter().any(|edge| {
            edge.kind == m::EdgeKind::Navigate
                && edge.location.file == "src/routes/(app)/+page.svelte"
                && matches!(&edge.to, m::EdgeTarget::Opaque { .. })
        }),
        "script-only goto navigation stays explicitly unresolved: {:?}",
        model.edges
    );

    let links: Vec<&Value> = graph["edges"]
        .as_array()
        .expect("graph edges")
        .iter()
        .filter(|edge| edge["kind"] == "linksTo")
        .collect();
    assert!(
        links.iter().any(|edge| {
            edge["source"] == "route:/"
                && edge["target"] == "route:/users"
                && edge["origin"] == "syntax"
                && edge["location"]["file"] == "src/routes/(app)/+page.svelte"
        }),
        "graph projects provable page link: {links:?}"
    );
    assert!(
        links.iter().any(|edge| {
            edge["source"] == "route:/users/[id]"
                && edge["target"] == "route:/users"
                && edge["location"]["file"] == "src/routes/+layout.svelte"
        }),
        "layout chain links propagate to wrapped screens: {links:?}"
    );
    let unresolved = report["screenDiscovery"]["unresolvedRelations"]
        .as_array()
        .expect("unresolvedRelations");
    assert_eq!(
        unresolved.len(),
        2,
        "dynamic href + goto remain unresolved: {unresolved:?}"
    );
}

#[test]
fn angular_navigation_extracts_router_links_redirects_and_keeps_dynamic_and_imperative_unresolved()
{
    let (_dir, project) = temp_fixture_copy("angular", "angular-nav-");
    fs::write(
        project.join("src/app/layout/app-shell.component.html"),
        concat!(
            "<nav>\n",
            "  <a routerLink=\"/dashboard\">Dashboard</a>\n",
            "  <button [routerLink]=\"['/library', 'list']\">Library</button>\n",
            "  <a routerLink=\"/legacy\">Legacy</a>\n",
            "</nav>\n",
        ),
    )
    .expect("write shell html");
    fs::write(
        project.join("src/app/layout/app-shell.component.ts"),
        concat!(
            "function Component(_meta: Record<string, unknown>) {\n",
            "  return (target: unknown) => target;\n",
            "}\n",
            "@Component({ selector: 'app-shell', templateUrl: './app-shell.component.html' })\n",
            "export class AppShellComponent {}\n",
        ),
    )
    .expect("write shell ts");
    fs::write(
        project.join("src/app/dashboard.component.ts"),
        concat!(
            "function Component(_meta: Record<string, unknown>) {\n",
            "  return (target: unknown) => target;\n",
            "}\n",
            "@Component({\n",
            "  selector: 'app-dashboard',\n",
            "  template: `\n",
            "    <a href=\"/library/list\">Static Anchor</a>\n",
            "    <a [routerLink]=\"['/library', selectedId]\">Parameterized</a>\n",
            "  `,\n",
            "})\n",
            "export class DashboardComponent {\n",
            "  router: { navigate: (commands: unknown[]) => void } = { navigate: () => {} };\n",
            "  selectedId = '1';\n",
            "  go(id: string) { this.router.navigate(['/library', id]); }\n",
            "}\n",
        ),
    )
    .expect("write dashboard ts");

    let (report, model, graph) = successful_model(&project);
    assert_eq!(report["browser"], Value::Null);
    assert!(
        model.files.iter().any(|file| {
            file.path == "src/app/layout/app-shell.component.html"
                && file.language == m::Language::Html
        }),
        "external Angular templateUrl is registered as html file: {:?}",
        model.files
    );
    assert!(
        model.edges.iter().any(|edge| {
            edge.kind == m::EdgeKind::Link
                && edge.location.file == "src/app/layout/app-shell.component.html"
                && edge.location.line == 3
                && matches!(&edge.to, m::EdgeTarget::Screen { screen } if screen == "route:/library/list")
        }),
        "static [routerLink] array resolves to concrete screen: {:?}",
        model.edges
    );
    assert!(
        model.edges.iter().any(|edge| {
            edge.kind == m::EdgeKind::Link
                && edge.location.file == "src/app/layout/app-shell.component.html"
                && edge.location.line == 4
                && matches!(&edge.to, m::EdgeTarget::Screen { screen } if screen == "route:/dashboard")
        }),
        "static routerLink to declared redirect resolves through redirect to concrete screen: {:?}",
        model.edges
    );
    assert!(
        model.edges.iter().any(|edge| {
            edge.kind == m::EdgeKind::Link
                && edge.location.file == "src/app/dashboard.component.ts"
                && matches!(&edge.to, m::EdgeTarget::Opaque { .. })
        }),
        "parameterized [routerLink] stays explicitly unresolved: {:?}",
        model.edges
    );
    assert!(
        model.edges.iter().any(|edge| {
            edge.kind == m::EdgeKind::Navigate
                && edge.location.file == "src/app/dashboard.component.ts"
                && matches!(&edge.to, m::EdgeTarget::Opaque { .. })
        }),
        "imperative router.navigate stays explicitly unresolved: {:?}",
        model.edges
    );

    let edges = graph["edges"].as_array().expect("graph edges");
    assert!(
        edges.iter().any(|edge| {
            edge["kind"] == "linksTo"
                && edge["source"] == "route:/dashboard"
                && edge["target"] == "route:/library/list"
                && edge["location"]["file"] == "src/app/dashboard.component.ts"
        }),
        "inline template static anchor projects into graph linksTo: {edges:?}"
    );
    assert_eq!(
        edges
            .iter()
            .filter(|edge| edge["kind"] == "redirectsTo")
            .count(),
        3,
        "declared Angular route redirects remain redirectsTo edges: {edges:?}"
    );
    assert_eq!(
        report["screenDiscovery"]["unresolvedRelations"]
            .as_array()
            .expect("unresolvedRelations")
            .len(),
        2
    );
}

#[test]
fn angular_takes_the_first_declared_route_that_fits() {
    let (_dir, project) = temp_fixture_copy("angular", "angular-order-");
    fs::write(
        project.join("src/app/dashboard.component.ts"),
        concat!(
            "function Component(_meta: Record<string, unknown>) {\n",
            "  return (target: unknown) => target;\n",
            "}\n",
            "@Component({ selector: 'app-dashboard', template: `<a routerLink=\"/library/list\">All</a><a routerLink=\"/library/42\">One</a>` })\n",
            "export class DashboardComponent {}\n",
        ),
    )
    .expect("write dashboard ts");
    let routes = project.join("src/app/library/routes.ts");
    let declared = fs::read_to_string(&routes).expect("routes");
    let to = |model: &m::SourceModel| {
        let edge = model
            .edges
            .iter()
            .find(|edge| edge.location.file == "src/app/dashboard.component.ts");
        edge.expect("link").to.clone()
    };
    let (_, model, _) = successful_model(&project);
    assert_eq!(
        to(&model),
        m::EdgeTarget::Screen {
            screen: "route:/library/list".into()
        }
    );
    assert!(
        model.edges.iter().any(|edge| {
            edge.address.as_deref() == Some("/library/42")
                && matches!(&edge.to, m::EdgeTarget::Screen { screen } if screen == "route:/library/:id")
        }),
        "{:?}",
        model.edges
    );

    let (first, second) = ("path: \"list\"", "path: \":id\"");
    let swapped = declared
        .replace(first, "path: \"swap\"")
        .replace(second, first)
        .replace("path: \"swap\"", second);
    fs::write(&routes, swapped).expect("write routes");
    let (_, model, _) = successful_model(&project);
    assert_eq!(
        to(&model),
        m::EdgeTarget::Route {
            route: "/library/list".into()
        },
        "/library/:id takes the address, and the source may write it otherwise"
    );
    assert!(
        model
            .diagnostics
            .iter()
            .any(|one| one.code == "unresolved-link")
    );
}
