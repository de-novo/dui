//! Turns extracted page and layout modules into route screens and redirect edges of the source model.

use super::{
    discovery::{app_root, route_entries, route_entries_for_app},
    states,
};
use dui_core::{nextjs::NextAppRoute, source_model as sm};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
};

enum DefaultPageResolution {
    Component(String),
    Redirect(dui_lang_typescript::ModuleDefaultRedirect),
    NonRenderable,
}

fn resolve_default_page(
    model: &sm::SourceModel,
    defaults: &dui_lang_typescript::ModuleDefaultExports,
    file: &str,
) -> Result<DefaultPageResolution, sm::Diagnostic> {
    match defaults.get(file) {
        Some(dui_lang_typescript::ModuleDefaultExport::Resolved {
            file,
            name,
            renderable: true,
            ..
        }) => {
            let id = format!("{file}#{name}");
            Ok(model
                .component(&id)
                .map(|_| DefaultPageResolution::Component(id))
                .unwrap_or(DefaultPageResolution::NonRenderable))
        }
        Some(dui_lang_typescript::ModuleDefaultExport::Resolved {
            renderable: false,
            redirect: Some(redirect),
            ..
        }) => Ok(DefaultPageResolution::Redirect(redirect.clone())),
        Some(dui_lang_typescript::ModuleDefaultExport::Resolved {
            renderable: false,
            redirect: None,
            ..
        }) => Ok(DefaultPageResolution::NonRenderable),
        Some(dui_lang_typescript::ModuleDefaultExport::Unresolved { reason, location }) => {
            Err(sm::Diagnostic {
                code: "unresolved-default-export".into(),
                message: format!("{file}: {reason}"),
                location: location.clone(),
            })
        }
        None => Err(sm::Diagnostic {
            code: "unresolved-default-export".into(),
            message: format!("{file}: parsed module export evidence is missing"),
            location: None,
        }),
    }
}

fn default_component_id(
    model: &sm::SourceModel,
    defaults: &dui_lang_typescript::ModuleDefaultExports,
    file: &str,
) -> Result<Option<String>, sm::Diagnostic> {
    match resolve_default_page(model, defaults, file)? {
        DefaultPageResolution::Component(id) => Ok(Some(id)),
        DefaultPageResolution::Redirect(_) | DefaultPageResolution::NonRenderable => Ok(None),
    }
}

fn push_unique_diagnostic(model: &mut sm::SourceModel, diagnostic: sm::Diagnostic) {
    if !model
        .diagnostics
        .iter()
        .any(|existing| existing.code == diagnostic.code && existing.message == diagnostic.message)
    {
        model.diagnostics.push(diagnostic);
    }
}

fn compose_instance(
    chain: &[String],
    index: usize,
    component_id: &str,
    suffix: String,
    location: &sm::Location,
) -> sm::Node {
    let id = format!("{component_id}@{suffix}");
    let children = if index + 1 < chain.len() {
        vec![compose_instance(
            chain,
            index + 1,
            component_id,
            format!("{suffix}.0"),
            location,
        )]
    } else {
        vec![]
    };
    sm::Node::Instance(sm::Instance {
        prop_sources: Vec::new(),
        id,
        component: chain[index].clone(),
        props: BTreeMap::new(),
        children,
        location: location.clone(),
    })
}

fn copy_screen_style_evidence(
    document: &mut sm::DocumentStyle,
    screen: &str,
    sources: &[sm::ScreenStyleEvidence],
) {
    for source in sources {
        for kind in &source.observed {
            document.record_style_evidence(screen, Some(*kind), None);
        }
        for sheet in &source.unreadable_stylesheets {
            document.record_style_evidence(screen, None, Some(sheet.clone()));
        }
        for sheet in &source.readable_stylesheets {
            document.record_readable_stylesheet(screen, None, sheet.clone());
        }
    }
}

/// Attach Next.js App Router page modules and their nested layout chain as explicit route screens.
/// Redirect-only page entries are recorded as `RedirectEdge` declarations rather than screens.
/// Unsupported default-export shapes simply produce no composed route rather than invented UI.
pub(crate) fn attach_route_model(
    project: &Path,
    model: sm::SourceModel,
    routes: &[NextAppRoute],
    default_exports: &dui_lang_typescript::ModuleDefaultExports,
) -> Result<sm::SourceModel, String> {
    let app = app_root(project)?;
    attach_route_model_for_app(project, &app, model, routes, default_exports)
}

pub(crate) fn attach_route_model_for_app(
    project: &Path,
    app: &Path,
    mut model: sm::SourceModel,
    routes: &[NextAppRoute],
    default_exports: &dui_lang_typescript::ModuleDefaultExports,
) -> Result<sm::SourceModel, String> {
    let prior_style_evidence = model
        .document_style
        .as_ref()
        .map(|document| document.style_evidence.clone())
        .unwrap_or_default();
    if let Some(document) = model.document_style.as_mut() {
        document.style_evidence.clear();
    }
    model.screens.clear();
    // component() uses sorted IDs. Keep synthetic roots separate until every
    // page (including repeated instances of the same page) has been resolved.
    let mut route_components = Vec::new();
    let mut seen_screens = BTreeSet::new();
    let mut seen_redirects = BTreeSet::new();
    let (_, chains) = route_entries_for_app(project, app, routes);
    for route in routes {
        let page = match resolve_default_page(&model, default_exports, &route.file) {
            Ok(DefaultPageResolution::Component(page)) => page,
            Ok(DefaultPageResolution::Redirect(redirect)) => {
                let (to, evidence, location) = match redirect {
                    dui_lang_typescript::ModuleDefaultRedirect::Route {
                        route: target,
                        evidence,
                        location,
                    } => (
                        sm::RedirectTarget::Route { route: target },
                        evidence,
                        location,
                    ),
                    dui_lang_typescript::ModuleDefaultRedirect::Unresolved {
                        reason,
                        evidence,
                        location,
                    } => (
                        sm::RedirectTarget::Unresolved { reason },
                        evidence,
                        location,
                    ),
                };
                if route.is_dynamic {
                    push_unique_diagnostic(
                        &mut model,
                        sm::Diagnostic {
                            code: "dynamic-redirect-page".into(),
                            message: format!(
                                "{}: dynamic route template {} redirects via {evidence}; concrete redirect source paths are not invented",
                                route.file, route.path
                            ),
                            location: Some(location),
                        },
                    );
                    continue;
                }
                let redirect_id = format!("redirect:{}", route.path);
                if !seen_redirects.insert(redirect_id.clone())
                    || seen_screens.contains(&format!("route:{}", route.path))
                {
                    push_unique_diagnostic(
                        &mut model,
                        sm::Diagnostic {
                            code: "duplicate-route".into(),
                            message: route.path.clone(),
                            location: Some(location),
                        },
                    );
                    continue;
                }
                model.redirect_edges.push(sm::RedirectEdge {
                    id: redirect_id,
                    from: route.path.clone(),
                    to,
                    origin: sm::Origin::Syntax,
                    evidence,
                    location,
                });
                continue;
            }
            Ok(DefaultPageResolution::NonRenderable) => {
                push_unique_diagnostic(
                    &mut model,
                    sm::Diagnostic {
                        code: "unsupported-next-page-export".into(),
                        message: route.file.clone(),
                        location: None,
                    },
                );
                continue;
            }
            Err(diagnostic) => {
                push_unique_diagnostic(&mut model, diagnostic);
                continue;
            }
        };
        let screen_id = format!("route:{}", route.path);
        if !seen_screens.insert(screen_id.clone())
            || seen_redirects.contains(&format!("redirect:{}", route.path))
        {
            let location = model.component(&page).map(|c| c.location.clone());
            push_unique_diagnostic(
                &mut model,
                sm::Diagnostic {
                    code: "duplicate-route".into(),
                    message: route.path.clone(),
                    location,
                },
            );
            continue;
        }
        let mut layout_ids = Vec::new();
        for layout in chains.get(&route.file).into_iter().flatten() {
            match default_component_id(&model, default_exports, layout) {
                Ok(Some(component)) => layout_ids.push(component),
                Ok(None) => push_unique_diagnostic(
                    &mut model,
                    sm::Diagnostic {
                        code: "unsupported-next-page-export".into(),
                        message: layout.clone(),
                        location: None,
                    },
                ),
                Err(diagnostic) => push_unique_diagnostic(&mut model, diagnostic),
            }
        }
        let mut chain = layout_ids.clone();
        chain.push(page.clone());
        let (page_name, page_location) = model
            .component(&page)
            .map(|component| (component.name.clone(), component.location.clone()))
            .ok_or_else(|| format!("missing extracted page component {page}"))?;
        let component_id = format!("next-app-router:{}#route", route.path);
        let root = compose_instance(&chain, 0, &component_id, "0".into(), &page_location);
        route_components.push(sm::Component {
            id: component_id.clone(),
            name: format!("{} route", route.path),
            location: page_location.clone(),
            slots: vec![],
            root,
        });
        model.screens.push(sm::Screen {
            route_template: route.is_dynamic.then(|| route.path.clone()),
            id: screen_id.clone(),
            name: page_name,
            route: (!route.is_dynamic).then(|| route.path.clone()),
            component: component_id,
            layout_chain: layout_ids,
            origin: sm::Origin::Syntax,
            location: page_location,
        });
        // The extracted document evidence is global to the generated documents; the pre-composition
        // screen id is only the carrier required by the schema. Route composition replaces those
        // component screens, so reunite the deduplicated document evidence with every composed route.
        if !prior_style_evidence.is_empty() {
            copy_screen_style_evidence(
                model
                    .document_style
                    .get_or_insert_with(sm::DocumentStyle::default),
                &screen_id,
                &prior_style_evidence,
            );
        }
    }
    let concrete_screens: BTreeMap<&str, String> = model
        .screens
        .iter()
        .filter_map(|screen| {
            screen
                .route
                .as_deref()
                .map(|route| (sm::normalize_route(route), screen.id.clone()))
        })
        .collect();
    for edge in &mut model.edges {
        if let sm::EdgeTarget::Route { route } = &edge.to
            && let Some(screen) = concrete_screens.get(sm::normalize_route(route))
        {
            edge.to = sm::EdgeTarget::Screen {
                screen: screen.clone(),
            };
        }
    }
    model.components.extend(route_components);
    model.components.sort_by(|a, b| a.id.cmp(&b.id));
    model.screens.sort_by(|a, b| a.id.cmp(&b.id));
    model.edges.sort_by(|a, b| a.id.cmp(&b.id));
    model.redirect_edges.sort_by(|a, b| a.id.cmp(&b.id));
    model
        .diagnostics
        .sort_by(|a, b| a.code.cmp(&b.code).then(a.message.cmp(&b.message)));
    dui_lang_typescript::attach_next_display_styles(project, &mut model);
    sm::validate(&model).map_err(|errs| format!("invalid Next.js route source model: {errs:?}"))?;
    Ok(model)
}

#[cfg(test)]
fn extracted_route_model(
    project: &Path,
) -> Result<Option<(sm::SourceModel, Vec<PathBuf>)>, String> {
    extract_inventory(
        project,
        &states::Inventory::load(project)?.routes,
        &mut json!({}),
    )
}

pub(super) fn extract_inventory(
    project: &Path,
    routes: &[NextAppRoute],
    discovery: &mut Value,
) -> Result<Option<(sm::SourceModel, Vec<PathBuf>)>, String> {
    if routes.is_empty() {
        return Ok(None);
    }
    let (entries, _) = route_entries(project, routes);
    if entries.is_empty() {
        return Ok(None);
    }
    let mut semantic_service = crate::tsx_map::start_semantic_service(project);
    let (extracted, default_exports) =
        dui_lang_typescript::extract_entries_with_oracle_and_defaults(
            project,
            &entries,
            semantic_service.as_deref_mut(),
        )?;
    if let Ok(Some(oracle)) =
        crate::tsx_map::query_semantic_overlay_once(semantic_service, project, &extracted)
    {
        let domains =
            crate::source_inputs::compiler_state_domains(&extracted, Some(&oracle), project);
        if !domains.is_empty() {
            discovery["compilerStateDomains"] = json!(domains);
        }
    }
    attach_route_model(project, extracted, routes, &default_exports)
        .map(|model| Some((model, entries)))
}

#[cfg(test)]
mod tests {
    use super::extracted_route_model;
    use crate::nextjs::discovery::{discover_app_routes, route_entries};
    use dui_core::source_model as sm;
    use std::{
        collections::{BTreeMap, BTreeSet},
        fs,
    };

    #[test]
    fn selected_workspace_member_keeps_the_complete_route_and_ignores_other_members() {
        let tmp = tempfile::tempdir().expect("workspace");
        let root = tmp.path();
        for member in ["bookshop", "library"] {
            let app = root.join("products").join(member).join("src/app");
            fs::create_dir_all(app.join("(store)/orders")).expect("dirs");
            for file in [
                "layout.tsx",
                "(store)/layout.tsx",
                "(store)/orders/page.tsx",
            ] {
                fs::write(
                    app.join(file),
                    "export default function Entry({children}) { return <main>{children}</main> }",
                )
                .expect("source")
            }
        }
        fs::write(root.join("dui.json"), r#"{"appRoot":"products/library"}"#).expect("profile");
        let routes = discover_app_routes(root);
        assert_eq!(routes.len(), 1);
        let page = "products/library/src/app/(store)/orders/page.tsx";
        assert_eq!(
            (&routes[0].path, &routes[0].file),
            (&"/orders".to_owned(), &page.to_owned())
        );
        let (_, chains) = route_entries(root, &routes);
        assert_eq!(
            chains[page],
            [
                "products/library/src/app/layout.tsx",
                "products/library/src/app/(store)/layout.tsx"
            ]
        );
        let (model, _) = extracted_route_model(root)
            .expect("extract")
            .expect("entry model");
        assert!(model.component("next-app-router:/orders#route").is_some());
        fs::write(root.join("dui.json"), r#"{"appRoot":"../library"}"#).expect("profile");
        assert!(extracted_route_model(root).is_err());
    }

    #[test]
    fn app_router_pages_use_parsed_default_exports_in_all_supported_shapes() {
        let tmp = tempfile::tempdir().expect("workspace");
        let root = tmp.path();
        let write = |file: &str, source: &str| {
            let path = root.join(file);
            fs::create_dir_all(path.parent().expect("parent")).expect("dirs");
            fs::write(path, source).expect("source");
        };
        write(
            "app/layout.tsx",
            "export default function Layout({children}) { return <main>{children}</main> }",
        );
        write(
            "app/lowercase/page.tsx",
            "const page = () => <section>lower</section>; export default page;",
        );
        write(
            "app/reexport/page.tsx",
            "export { default } from '../../components/target';",
        );
        write(
            "app/alias/page.tsx",
            "const aliased = () => <section>alias</section>; export { aliased as default };",
        );
        write(
            "app/anonymous/page.tsx",
            "export default function () { return <section>anon</section>; }",
        );
        write(
            "app/chain/page.tsx",
            "export { default } from '../../components/middle';",
        );
        write(
            "components/target.tsx",
            "const target = () => <section>target</section>; export default target;",
        );
        write(
            "components/middle.tsx",
            "export { default } from './target';",
        );
        let (model, _) = extracted_route_model(root)
            .expect("extract")
            .expect("route model");
        for route in ["/lowercase", "/reexport", "/alias", "/anonymous", "/chain"] {
            assert!(
                model
                    .screens
                    .iter()
                    .any(|screen| screen.route.as_deref() == Some(route)),
                "missing {route}: screens {:?}, diagnostics {:?}",
                model
                    .screens
                    .iter()
                    .map(|screen| screen.route.clone())
                    .collect::<Vec<_>>(),
                model.diagnostics
            );
        }
        assert!(
            !model.diagnostics.iter().any(|diagnostic| matches!(
                diagnostic.code.as_str(),
                "unsupported-next-page-export" | "unresolved-default-export"
            )),
            "{:?}",
            model.diagnostics
        );
    }

    #[test]
    fn app_router_source_model_records_layout_chain_redirects_templates_and_shared_links() {
        let tmp = tempfile::tempdir().expect("workspace");
        let root = tmp.path();
        let write = |file: &str, source: &str| {
            let path = root.join(file);
            fs::create_dir_all(path.parent().expect("parent")).expect("dirs");
            fs::write(path, source).expect("source");
        };
        write(
            "src/app/layout.tsx",
            r#"import Link from "next/link";
export default function RootLayout({ children }) {
  return (
    <div>
      <nav>
        <Link href="/dashboard">Dashboard</Link>
        <Link href="/pricing">Pricing</Link>
      </nav>
      {children}
    </div>
  );
}
"#,
        );
        write(
            "src/app/page.tsx",
            r#"import { redirect } from "next/navigation";
export default function Home() {
  redirect("/dashboard");
}
"#,
        );
        write(
            "src/app/(marketing)/layout.jsx",
            r#"import Link from "next/link";
export default function MarketingLayout({ children }) {
  return (
    <section>
      <Link href="/about">About</Link>
      {children}
    </section>
  );
}
"#,
        );
        write(
            "src/app/(marketing)/pricing/page.tsx",
            r#"import Link from "next/link";
export default function PricingPage({ id }: { id: string }) {
  return (
    <main>
      <a href="/dashboard">Go</a>
      <Link href={`/orders/${id}`}>Order</Link>
    </main>
  );
}
"#,
        );
        write(
            "src/app/(marketing)/about/page.tsx",
            "export default function AboutPage() { return <main>About</main>; }\n",
        );
        write(
            "src/app/dashboard/page.tsx",
            "export default function DashboardPage() { return <main>Dashboard</main>; }\n",
        );
        write(
            "src/app/orders/[id]/page.tsx",
            "export default function OrderPage() { return <main>Order</main>; }\n",
        );
        write(
            "src/app/docs/[...slug]/page.tsx",
            "export default function DocsPage() { return <main>Docs</main>; }\n",
        );
        write(
            "src/app/help/[[...slug]]/page.tsx",
            "export default function HelpPage() { return <main>Help</main>; }\n",
        );
        write(
            "src/app/_components/page.tsx",
            "export default function PrivatePage() { return <main>Private</main>; }\n",
        );
        write(
            "src/app/@modal/login/page.tsx",
            "export default function ModalLogin() { return <main>Modal</main>; }\n",
        );

        let (model, _) = extracted_route_model(root)
            .expect("extract")
            .expect("entry model");

        let screen_ids: Vec<&str> = model.screens.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(
            screen_ids,
            [
                "route:/about",
                "route:/dashboard",
                "route:/docs/*slug",
                "route:/help/*slug?",
                "route:/orders/:id",
                "route:/pricing",
            ]
        );

        let pricing = model
            .screens
            .iter()
            .find(|s| s.id == "route:/pricing")
            .expect("pricing screen");
        assert_eq!(pricing.route.as_deref(), Some("/pricing"));
        assert_eq!(pricing.route_template, None);
        assert_eq!(
            pricing.layout_chain,
            [
                "src/app/layout.tsx#RootLayout",
                "src/app/(marketing)/layout.jsx#MarketingLayout",
            ]
        );

        let dashboard = model
            .screens
            .iter()
            .find(|s| s.id == "route:/dashboard")
            .expect("dashboard screen");
        assert_eq!(dashboard.layout_chain, ["src/app/layout.tsx#RootLayout"]);

        let order = model
            .screens
            .iter()
            .find(|s| s.id == "route:/orders/:id")
            .expect("order template");
        assert_eq!(order.route, None);
        assert_eq!(order.route_template.as_deref(), Some("/orders/:id"));

        let docs = model
            .screens
            .iter()
            .find(|s| s.id == "route:/docs/*slug")
            .expect("docs template");
        assert_eq!(docs.route, None);
        assert_eq!(docs.route_template.as_deref(), Some("/docs/*slug"));

        assert_eq!(model.redirect_edges.len(), 1);
        assert_eq!(model.redirect_edges[0].id, "redirect:/");
        assert_eq!(model.redirect_edges[0].from, "/");
        assert_eq!(
            model.redirect_edges[0].to,
            sm::RedirectTarget::Route {
                route: "/dashboard".into(),
            }
        );

        let screen_edges = model.screen_edges();
        let edge_by_id: BTreeMap<&str, &sm::Edge> =
            model.edges.iter().map(|e| (e.id.as_str(), e)).collect();
        let targets_for = |screen_id: &str| -> BTreeSet<String> {
            screen_edges
                .iter()
                .filter(|rel| rel.from == screen_id)
                .filter_map(|rel| match &edge_by_id[rel.edge.as_str()].to {
                    sm::EdgeTarget::Screen { screen } => Some(screen.clone()),
                    sm::EdgeTarget::Route { .. } | sm::EdgeTarget::Opaque { .. } => None,
                })
                .collect()
        };
        assert!(targets_for("route:/pricing").contains("route:/about"));
        assert!(targets_for("route:/pricing").contains("route:/dashboard"));
        assert!(targets_for("route:/about").contains("route:/dashboard"));
        assert!(!targets_for("route:/dashboard").contains("route:/about"));
        assert!(targets_for("route:/dashboard").contains("route:/pricing"));

        let pricing_opaque = screen_edges
            .iter()
            .filter(|rel| rel.from == "route:/pricing")
            .any(|rel| {
                matches!(
                    edge_by_id[rel.edge.as_str()].to,
                    sm::EdgeTarget::Opaque { .. }
                )
            });
        assert!(pricing_opaque);
    }
}
