use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
    process::Command,
};

fn write(root: &Path, relative: &str, content: &str) {
    let path = root.join(relative);
    fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
    fs::write(path, content).expect("write");
}

fn write_app_router_fixture(root: &Path, app_prefix: &str, with_package_json: bool) {
    if with_package_json {
        write(
            root,
            "package.json",
            r#"{"name":"next-app-router-fixture","private":true,"dependencies":{"next":"16.0.0","react":"19.0.0"}}"#,
        );
    }
    write(
        root,
        &format!("{app_prefix}/layout.tsx"),
        r#"import Link from "next/link";
export default function RootLayout({ children }: { children: React.ReactNode }) {
  return (
    <html lang="en">
      <body>
        <header>
          <Link href="/dashboard">Dashboard</Link>
          <Link href="/pricing">Pricing</Link>
          <Link href="/pricing">Compare plans</Link>
        </header>
        {children}
      </body>
    </html>
  );
}
"#,
    );
    write(
        root,
        &format!("{app_prefix}/page.tsx"),
        r#"import { redirect } from "next/navigation";
export default function RootRedirect() {
  redirect("/dashboard");
}
"#,
    );
    write(
        root,
        &format!("{app_prefix}/legacy/page.ts"),
        r#"import { permanentRedirect } from "next/navigation";
export default function LegacyRedirect() {
  permanentRedirect("/pricing");
}
"#,
    );
    write(
        root,
        &format!("{app_prefix}/jump/page.tsx"),
        r#"import { redirect } from "next/navigation";
export default function DynamicRedirect({ searchParams }: { searchParams: { target: string } }) {
  redirect(searchParams.target);
}
"#,
    );
    write(
        root,
        &format!("{app_prefix}/(marketing)/layout.tsx"),
        r#"import Link from "next/link";
export default function MarketingLayout({ children }: { children: React.ReactNode }) {
  return (
    <section>
      <nav>
        <Link href="/about">About</Link>
      </nav>
      {children}
    </section>
  );
}
"#,
    );
    write(
        root,
        &format!("{app_prefix}/(marketing)/pricing/layout.tsx"),
        r#"export default function PricingLayout({ children }: { children: React.ReactNode }) {
  return <div className="pricing-shell">{children}</div>;
}
"#,
    );
    write(
        root,
        &format!("{app_prefix}/(marketing)/pricing/page.tsx"),
        r#"import Link from "next/link";
export default function PricingPage({ orderId }: { orderId: string }) {
  return (
    <main>
      <h1>Pricing</h1>
      <a href="/dashboard">Start</a>
      <Link href={`/orders/${orderId}`}>Order Detail</Link>
      <Link href="/orders/42">Concrete Dynamic Link</Link>
    </main>
  );
}
"#,
    );
    write(
        root,
        &format!("{app_prefix}/(marketing)/about/page.tsx"),
        r#"export default function AboutPage() {
  return <main><h1>About</h1></main>;
}
"#,
    );
    write(
        root,
        &format!("{app_prefix}/dashboard/page.tsx"),
        r#"export default function DashboardPage() {
  return <main><h1>Dashboard</h1></main>;
}
"#,
    );
    write(
        root,
        &format!("{app_prefix}/orders/[id]/page.tsx"),
        r#"export default function OrderPage() {
  return <main><h1>Order</h1></main>;
}
"#,
    );
    write(
        root,
        &format!("{app_prefix}/docs/[...slug]/page.tsx"),
        r#"export default function DocsPage() {
  return <main><h1>Docs</h1></main>;
}
"#,
    );
    write(
        root,
        &format!("{app_prefix}/help/[[...slug]]/page.tsx"),
        r#"export default function HelpPage() {
  return <main><h1>Help</h1></main>;
}
"#,
    );
    write(
        root,
        &format!("{app_prefix}/_components/page.tsx"),
        r#"export default function PrivateComponentPage() {
  return <main><h1>Private</h1></main>;
}
"#,
    );
    write(
        root,
        &format!("{app_prefix}/@modal/login/page.tsx"),
        r#"export default function ParallelModalLogin() {
  return <main><h1>Modal Login</h1></main>;
}
"#,
    );
}

fn run_map(project: &Path, home: &Path, entry: Option<&str>) -> (Value, PathBuf) {
    run_map_with_args(project, home, entry, &[])
}

fn run_map_with_args(
    project: &Path,
    home: &Path,
    entry: Option<&str>,
    args: &[&str],
) -> (Value, PathBuf) {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_dui"));
    cmd.arg("map").arg(project).args(args);
    if let Some(entry) = entry {
        cmd.arg("--entry").arg(entry);
    }
    let output = cmd
        .env("HOME", home)
        .env("XDG_DATA_HOME", home.join("data"))
        .env("DUI_CHROMIUM", home.join("no-chromium-browser"))
        .output()
        .expect("run dui map");
    assert!(
        output.status.success(),
        "dui map failed (status {:?})\nstdout:\n{}\nstderr:\n{}",
        output.status.code(),
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let reply: Value = serde_json::from_slice(&output.stdout).expect("dui map json");
    let archive = PathBuf::from(reply["output"].as_str().expect("archive path"));
    (reply, archive)
}

fn assert_discovered_archive(archive: &Path, app_prefix: &str) {
    let model: Value = serde_json::from_slice(
        &fs::read(archive.join("source-model.json")).expect("source-model.json"),
    )
    .expect("parse source-model.json");
    let graph: Value =
        serde_json::from_slice(&fs::read(archive.join("graph.json")).expect("graph.json"))
            .expect("parse graph.json");
    let report: Value =
        serde_json::from_slice(&fs::read(archive.join("report.json")).expect("report.json"))
            .expect("parse report.json");

    // Browserless default guarantee: no browser invoked or recorded.
    assert!(
        report["browser"].is_null(),
        "default map must remain browserless: {report}"
    );

    assert_screens(&model, app_prefix);
    assert_screen_nodes(&model, &graph);
    assert_redirects(&model, &graph);
    assert_layout_links(&graph);
    assert_dynamic_links_stay_unresolved(&model, app_prefix);
}

fn assert_screens(model: &Value, app_prefix: &str) {
    let screens = model["screens"].as_array().expect("screens array");
    let screen_ids: Vec<&str> = screens
        .iter()
        .map(|s| s["id"].as_str().expect("screen id"))
        .collect();
    assert_eq!(
        screen_ids,
        [
            "route:/about",
            "route:/dashboard",
            "route:/docs/*slug",
            "route:/help/*slug?",
            "route:/orders/:id",
            "route:/pricing",
        ],
        "expected concrete pages + parameterized dynamic templates, excluding redirects, _components, and @modal"
    );

    // Dynamic segments must stay parameterized routeTemplate entries with no invented concrete route.
    for (id, expected_template) in [
        ("route:/orders/:id", "/orders/:id"),
        ("route:/docs/*slug", "/docs/*slug"),
        ("route:/help/*slug?", "/help/*slug?"),
    ] {
        let screen = screens
            .iter()
            .find(|s| s["id"] == id)
            .expect("dynamic screen");
        assert!(
            screen.get("route").is_none(),
            "dynamic route {id} must not fabricate a concrete route: {screen}"
        );
        assert_eq!(screen["routeTemplate"], expected_template);
    }

    // Route group stripped from URL while preserving nested layoutChain provenance.
    let pricing = screens
        .iter()
        .find(|s| s["id"] == "route:/pricing")
        .expect("pricing screen");
    assert_eq!(pricing["route"], "/pricing");
    assert_eq!(
        pricing["layoutChain"],
        serde_json::json!([
            format!("{app_prefix}/layout.tsx#RootLayout"),
            format!("{app_prefix}/(marketing)/layout.tsx#MarketingLayout"),
            format!("{app_prefix}/(marketing)/pricing/layout.tsx#PricingLayout"),
        ])
    );

    let about = screens
        .iter()
        .find(|s| s["id"] == "route:/about")
        .expect("about screen");
    assert_eq!(
        about["layoutChain"],
        serde_json::json!([
            format!("{app_prefix}/layout.tsx#RootLayout"),
            format!("{app_prefix}/(marketing)/layout.tsx#MarketingLayout"),
        ])
    );

    let dashboard = screens
        .iter()
        .find(|s| s["id"] == "route:/dashboard")
        .expect("dashboard screen");
    assert_eq!(
        dashboard["layoutChain"],
        serde_json::json!([format!("{app_prefix}/layout.tsx#RootLayout")])
    );
}

fn assert_screen_nodes(model: &Value, graph: &Value) {
    // Graph nodes mirror screens + layoutChain provenance and omit redirect-only routes.
    let nodes = graph["nodes"].as_array().expect("graph nodes");
    let node_ids: BTreeSet<&str> = nodes
        .iter()
        .filter(|node| node["kind"] == "screen")
        .map(|n| n["id"].as_str().expect("node id"))
        .collect();
    assert_eq!(
        node_ids,
        BTreeSet::from([
            "route:/about",
            "route:/dashboard",
            "route:/docs/*slug",
            "route:/help/*slug?",
            "route:/orders/:id",
            "route:/pricing",
        ])
    );
    let pricing_node = nodes
        .iter()
        .find(|n| n["id"] == "route:/pricing")
        .expect("pricing node");
    let pricing = model["screens"]
        .as_array()
        .expect("screens array")
        .iter()
        .find(|s| s["id"] == "route:/pricing")
        .expect("pricing screen");
    assert_eq!(pricing_node["layoutChain"], pricing["layoutChain"]);
}

fn assert_redirects(model: &Value, graph: &Value) {
    // Redirect-only pages become redirectEdges in source-model.json and redirectsTo in graph.json.
    let redirect_edges = model["redirectEdges"]
        .as_array()
        .expect("redirectEdges array");
    let redirect_by_id: BTreeMap<&str, &Value> = redirect_edges
        .iter()
        .map(|edge| (edge["id"].as_str().expect("redirect id"), edge))
        .collect();
    assert_eq!(
        redirect_by_id.keys().copied().collect::<Vec<_>>(),
        ["redirect:/", "redirect:/jump", "redirect:/legacy"]
    );
    assert_eq!(redirect_by_id["redirect:/"]["to"]["kind"], "route");
    assert_eq!(redirect_by_id["redirect:/"]["to"]["route"], "/dashboard");
    assert_eq!(redirect_by_id["redirect:/legacy"]["to"]["kind"], "route");
    assert_eq!(
        redirect_by_id["redirect:/legacy"]["to"]["route"],
        "/pricing"
    );
    assert_eq!(redirect_by_id["redirect:/jump"]["to"]["kind"], "unresolved");

    let graph_edges = graph["edges"].as_array().expect("graph edges");
    let redirects_to: BTreeMap<&str, &Value> = graph_edges
        .iter()
        .filter(|e| e["kind"] == "redirectsTo")
        .map(|e| (e["source"].as_str().expect("source"), e))
        .collect();
    assert_eq!(redirects_to["redirect:/"]["target"], "route:/dashboard");
    assert_eq!(redirects_to["redirect:/legacy"]["target"], "route:/pricing");
    assert!(redirects_to["redirect:/jump"].get("target").is_none());
    assert!(redirects_to["redirect:/jump"]["reason"].is_string());
}

fn assert_layout_links(graph: &Value) {
    let graph_edges = graph["edges"].as_array().expect("graph edges");
    // Shared layout navigation projection + owner attribution:
    // - RootLayout links to /dashboard & /pricing on every wrapped screen.
    // - MarketingLayout links to /about ONLY on /pricing and /about, NOT on /dashboard.
    let links_from = |source: &str| -> BTreeSet<&str> {
        graph_edges
            .iter()
            .filter(|e| e["kind"] == "linksTo" && e["source"] == source)
            .filter_map(|e| e["target"].as_str())
            .collect()
    };
    assert!(links_from("route:/pricing").contains("route:/dashboard"));
    assert!(links_from("route:/pricing").contains("route:/about"));
    assert!(links_from("route:/about").contains("route:/dashboard"));
    assert!(links_from("route:/about").contains("route:/pricing"));
    assert!(links_from("route:/dashboard").contains("route:/pricing"));
    assert!(!links_from("route:/dashboard").contains("route:/about"));

    let pricing_links: BTreeSet<_> = graph_edges
        .iter()
        .filter(|edge| {
            edge["kind"] == "linksTo"
                && edge["source"] == "route:/dashboard"
                && edge["target"] == "route:/pricing"
        })
        .filter_map(|edge| edge["modelEdge"].as_str())
        .collect();
    assert_eq!(
        pricing_links.len(),
        2,
        "preserve distinct links to the same route"
    );
}

/// The node of the model with this id.
fn find_node<'a>(value: &'a Value, id: &str) -> &'a Value {
    fn find<'a>(value: &'a Value, id: &str) -> Option<&'a Value> {
        match value {
            Value::Object(fields) if fields.get("tag").is_some() && fields["id"] == id => {
                Some(value)
            }
            Value::Object(fields) => fields.values().find_map(|field| find(field, id)),
            Value::Array(items) => items.iter().find_map(|item| find(item, id)),
            Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => None,
        }
    }
    find(&value["components"], id).expect(id)
}

fn assert_dynamic_links_stay_unresolved(model: &Value, app_prefix: &str) {
    // Dynamic link (`href={\`/orders/${orderId}\`}`) remains explicitly unresolved rather than
    // inventing a dynamic transition. The concrete one (`/orders/42`) leads to the screen of its
    // route, and its element keeps the address.
    let pricing_unresolved: Vec<&Value> = model["edges"]
        .as_array()
        .expect("model edges")
        .iter()
        .filter(|edge| {
            edge["location"]["file"] == format!("{app_prefix}/(marketing)/pricing/page.tsx")
                && matches!(edge["to"]["kind"].as_str(), Some("opaque") | Some("route"))
        })
        .collect();
    assert_eq!(
        pricing_unresolved.len(),
        1,
        "expected only the opaque dynamic link: {pricing_unresolved:?}"
    );
    let concrete: Vec<_> = model["edges"]
        .as_array()
        .expect("model edges")
        .iter()
        .filter(|edge| edge["to"]["screen"] == "route:/orders/:id")
        .collect();
    assert_eq!(concrete.len(), 1, "{concrete:?}");
    let from = concrete[0]["from"].as_str().expect("element");
    assert!(from.contains("/pricing/page.tsx"), "{from}");
    assert_eq!(
        find_node(model, from)["props"]["href"]["value"],
        "/orders/42"
    );
}

#[test]
fn discovers_src_app_and_app_entries_plus_project_root_deterministically_without_browser() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).expect("home");

    // 1. src/app/layout.tsx via --entry (with package.json) + determinism check.
    let src_app_project = tmp.path().join("src-app-next");
    write_app_router_fixture(&src_app_project, "src/app", true);
    let (_, src_entry_archive_1) = run_map(&src_app_project, &home, Some("src/app/layout.tsx"));
    assert_discovered_archive(&src_entry_archive_1, "src/app");

    let (_, src_entry_archive_2) = run_map(&src_app_project, &home, Some("src/app/layout.tsx"));
    assert_eq!(
        fs::read_to_string(src_entry_archive_1.join("source-model.json")).expect("model 1"),
        fs::read_to_string(src_entry_archive_2.join("source-model.json")).expect("model 2"),
        "repeated browserless App Router maps must produce byte-identical source-model.json"
    );
    let graph_1: Value =
        serde_json::from_slice(&fs::read(src_entry_archive_1.join("graph.json")).expect("graph 1"))
            .expect("parse graph 1");
    let graph_2: Value =
        serde_json::from_slice(&fs::read(src_entry_archive_2.join("graph.json")).expect("graph 2"))
            .expect("parse graph 2");
    assert_eq!(graph_1["nodes"], graph_2["nodes"]);
    assert_eq!(graph_1["edges"], graph_2["edges"]);

    // 2. Project-root invocation on the same Next.js project (with package.json).
    let (_, src_root_archive) = run_map(&src_app_project, &home, None);
    assert_discovered_archive(&src_root_archive, "src/app");

    // 3. app/layout.tsx via --entry AND project-root invocation (without package.json).
    let root_app_project = tmp.path().join("root-app-bare");
    write_app_router_fixture(&root_app_project, "app", false);
    let (_, app_entry_archive) = run_map(&root_app_project, &home, Some("app/layout.tsx"));
    assert_discovered_archive(&app_entry_archive, "app");

    let (_, app_root_archive) = run_map(&root_app_project, &home, None);
    assert_discovered_archive(&app_root_archive, "app");
    assert_eq!(
        fs::read_to_string(app_entry_archive.join("source-model.json")).expect("entry model"),
        fs::read_to_string(app_root_archive.join("source-model.json")).expect("root model"),
        "--entry app/layout.tsx and project-root invocation must produce identical source models"
    );
}

#[test]
fn redirects_require_an_unshadowed_navigation_import() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let root = tmp.path().join("project");
    write(
        &root,
        "package.json",
        r#"{"dependencies":{"next":"16.0.0","react":"19.0.0"}}"#,
    );
    write(
        &root,
        "app/layout.tsx",
        "export default function Layout({children}) { return <main>{children}</main> }",
    );
    write(
        &root,
        "app/ok/page.tsx",
        "export default function Ok(){return <p>OK</p>}",
    );
    for (path, import, params, body) in [
        (
            "",
            "{redirect}",
            "",
            "const redirect=(s:string)=>s; redirect('/ok');",
        ),
        ("param/", "{redirect}", "redirect", "redirect('/ok');"),
        (
            "alias/",
            "{redirect as go}",
            "",
            "function go(s:string){return s} go('/ok');",
        ),
        ("namespace/", "* as nav", "{nav}", "nav.redirect('/ok');"),
        (
            "conditional/",
            "{redirect}",
            "props",
            "if(props.go) redirect('/ok');",
        ),
        ("real/", "{redirect as go}", "", "go('/ok');"),
        (
            "permanent/",
            "* as nav",
            "",
            "nav.permanentRedirect('/ok');",
        ),
    ] {
        write(
            &root,
            &format!("app/{path}page.tsx"),
            &format!(
                "import {import} from 'next/navigation'; export default function Home({params}){{ {body} return <p>Hello</p> }}"
            ),
        );
    }
    let (_, archive) = run_map_with_args(
        &root,
        &tmp.path().join("home"),
        Some("app/layout.tsx"),
        &["--no-execute"],
    );
    let model: Value =
        serde_json::from_slice(&fs::read(archive.join("source-model.json")).expect("read model"))
            .expect("parse model");
    let ids = |key: &str| {
        model[key]
            .as_array()
            .expect("array")
            .iter()
            .map(|entry| entry["id"].as_str().expect("id"))
            .collect::<BTreeSet<_>>()
    };
    assert_eq!(
        ids("screens"),
        BTreeSet::from([
            "route:/",
            "route:/ok",
            "route:/param",
            "route:/alias",
            "route:/namespace",
            "route:/conditional"
        ])
    );
    assert_eq!(
        ids("redirectEdges"),
        BTreeSet::from(["redirect:/real", "redirect:/permanent"])
    );
}
