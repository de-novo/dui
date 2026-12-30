//! Adapter route-outlet marker tests: data-driven rules, aliased imports, local barrel
//! re-exports, undeclared modules, TypeOracle semantic resolution, and layoutChain expansion.
use dui_core::source_model as m;
use dui_expand::{ExpandOptions, InputValues, expand_model};
use dui_lang_typescript::{
    extract, extract_with_oracle, route_outlets, semantic_oracle::TypeScriptSemanticOracle,
};
use dui_ports::{TypeOracle, TypeOracleSession};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    time::Duration,
};

fn write_file(root: &Path, rel: &str, contents: &str) {
    let full = root.join(rel);
    if let Some(parent) = full.parent() {
        fs::create_dir_all(parent).expect("create parent dirs");
    }
    fs::write(full, contents).expect("write fixture file");
}

fn collect_elements<'a>(node: &'a m::Node, out: &mut Vec<&'a m::Element>) {
    match node {
        m::Node::Element(el) => {
            out.push(el);
            for child in &el.children {
                collect_elements(child, out);
            }
        }
        m::Node::Fragment(fragment) => {
            for child in &fragment.children {
                collect_elements(child, out);
            }
        }
        m::Node::Layer(layer) => {
            for child in &layer.children {
                collect_elements(child, out);
            }
        }
        m::Node::Instance(instance) => {
            for child in &instance.children {
                collect_elements(child, out);
            }
        }
        m::Node::Branch(branch) => {
            for arm in &branch.arms {
                for child in &arm.children {
                    collect_elements(child, out);
                }
            }
        }
        m::Node::List(list) => {
            for child in &list.children {
                collect_elements(child, out);
            }
        }
        m::Node::RenderFunction(function) => {
            for child in &function.children {
                collect_elements(child, out);
            }
        }
        m::Node::CreateElement(create) => {
            for child in &create.children {
                collect_elements(child, out);
            }
        }
        m::Node::Text(_) | m::Node::Outlet(_) | m::Node::Invoke(_) | m::Node::Placeholder(_) => {}
    }
}

fn component_elements<'a>(model: &'a m::SourceModel, suffix: &str) -> Vec<&'a m::Element> {
    let component = model
        .components
        .iter()
        .find(|component| component.id.ends_with(suffix))
        .unwrap_or_else(|| panic!("component ending with {suffix} not found"));
    let mut elements = Vec::new();
    collect_elements(&component.root, &mut elements);
    elements
}

fn node_and_ts7_available() -> Option<PathBuf> {
    if !Command::new("node")
        .arg("--version")
        .output()
        .is_ok_and(|output| output.status.success())
    {
        return None;
    }
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .ok()?;
    if !workspace
        .join("node_modules/typescript/package.json")
        .is_file()
    {
        return None;
    }
    Some(workspace)
}

fn start_oracle(project: &Path) -> Box<dyn TypeOracleSession> {
    TypeScriptSemanticOracle
        .type_service(
            project,
            Path::new("tsconfig.json"),
            512 * 1024 * 1024,
            Duration::from_secs(15),
        )
        .expect("oracle start result")
        .expect("official TypeScript 7 compiler service")
}

#[test]
fn route_outlet_rule_pack_loads_and_matches_data() {
    let rules = route_outlets::default_rules();
    assert!(
        !rules.is_empty(),
        "default route-outlet rule pack must declare outlet exports"
    );
    let custom = route_outlets::parse_rules(
        r#"{
          "schemaVersion": 1,
          "routeOutletRules": [
            { "id": "neutral-router-slot", "module": "@neutral/router", "symbol": "RouteSlot" }
          ]
        }"#,
    )
    .expect("parse custom rule pack");
    assert_eq!(
        route_outlets::match_rule(&custom, "@neutral/router", "RouteSlot").map(|r| r.id.as_str()),
        Some("neutral-router-slot")
    );
    assert!(route_outlets::match_rule(&custom, "@neutral/other", "RouteSlot").is_none());
}

#[test]
fn syntax_fallback_marks_declared_outlets_aliases_and_local_barrels_only() {
    let project = tempfile::tempdir().expect("tempdir");
    write_file(
        project.path(),
        "src/barrel-reexport.ts",
        r#"export { Outlet, Outlet as AppSlot } from "react-router";
"#,
    );
    write_file(
        project.path(),
        "src/barrel-local.ts",
        r#"import { Outlet } from "@tanstack/react-router";
export { Outlet as LocalSlot };
export const ConstSlot = Outlet;
"#,
    );
    write_file(
        project.path(),
        "src/barrel-star.ts",
        r#"export * from "./barrel-reexport";
"#,
    );
    write_file(
        project.path(),
        "src/App.tsx",
        r#"import { Outlet } from "react-router";
import { Outlet as AliasedSlot } from "react-router-dom";
import * as RouterNs from "react-router/dom";
import { AppSlot } from "./barrel-reexport";
import { LocalSlot, ConstSlot } from "./barrel-local";
import { Outlet as StarBarrelSlot } from "./barrel-star";
import { Outlet as UndeclaredOutlet } from "undeclared-ui-kit";

export function DirectLayout() {
  return <main><Outlet /></main>;
}

export function AliasedLayout() {
  return <main><AliasedSlot /></main>;
}

export function NamespaceLayout() {
  return <main><RouterNs.Outlet /></main>;
}

export function BarrelLayout() {
  return (
    <main>
      <AppSlot />
      <LocalSlot />
      <ConstSlot />
      <StarBarrelSlot />
    </main>
  );
}

export function UndeclaredLayout() {
  return <main><UndeclaredOutlet /></main>;
}

export function ShadowedLayout({ Outlet }: { Outlet: () => null }) {
  return <main><Outlet /></main>;
}

export default function App() {
  return (
    <div>
      <DirectLayout />
      <AliasedLayout />
      <NamespaceLayout />
      <BarrelLayout />
      <UndeclaredLayout />
      <ShadowedLayout Outlet={() => null} />
    </div>
  );
}
"#,
    );

    let model = extract(project.path(), Path::new("src/App.tsx")).expect("extract syntax model");
    assert!(
        dui_core::source_model::validate(&model).is_ok(),
        "extracted model must validate"
    );

    let direct = component_elements(&model, "#DirectLayout");
    let direct_outlet = direct.iter().find(|el| el.tag == "Outlet").expect("direct");
    assert_eq!(direct_outlet.role, Some(m::ElementRole::RouteOutlet));
    assert_eq!(
        direct_outlet.role_provenance.as_deref(),
        Some(&m::ElementRoleProvenance {
            origin: m::Origin::Syntax,
            rule: Some("react-router-outlet".into()),
            module: Some("react-router".into()),
            symbol: Some("Outlet".into()),
        })
    );

    let aliased = component_elements(&model, "#AliasedLayout");
    let aliased_outlet = aliased
        .iter()
        .find(|el| el.tag == "AliasedSlot")
        .expect("aliased source spelling preserved");
    assert_eq!(aliased_outlet.role, Some(m::ElementRole::RouteOutlet));
    assert_eq!(
        aliased_outlet.role_provenance.as_deref(),
        Some(&m::ElementRoleProvenance {
            origin: m::Origin::Syntax,
            rule: Some("react-router-dom-outlet".into()),
            module: Some("react-router-dom".into()),
            symbol: Some("Outlet".into()),
        })
    );

    let ns = component_elements(&model, "#NamespaceLayout");
    let ns_outlet = ns
        .iter()
        .find(|el| el.role == Some(m::ElementRole::RouteOutlet))
        .expect("namespace outlet");
    assert_eq!(
        ns_outlet.role_provenance.as_deref(),
        Some(&m::ElementRoleProvenance {
            origin: m::Origin::Syntax,
            rule: Some("react-router-dom-subpath-outlet".into()),
            module: Some("react-router/dom".into()),
            symbol: Some("Outlet".into()),
        })
    );

    let barrel = component_elements(&model, "#BarrelLayout");
    for (tag, module, rule) in [
        ("AppSlot", "react-router", "react-router-outlet"),
        (
            "LocalSlot",
            "@tanstack/react-router",
            "tanstack-react-router-outlet",
        ),
        (
            "ConstSlot",
            "@tanstack/react-router",
            "tanstack-react-router-outlet",
        ),
        ("StarBarrelSlot", "react-router", "react-router-outlet"),
    ] {
        let el = barrel
            .iter()
            .find(|el| el.tag == tag)
            .unwrap_or_else(|| panic!("barrel element {tag} missing"));
        assert_eq!(
            el.role,
            Some(m::ElementRole::RouteOutlet),
            "barrel element {tag} must be marked routeOutlet"
        );
        assert_eq!(
            el.role_provenance.as_deref(),
            Some(&m::ElementRoleProvenance {
                origin: m::Origin::Syntax,
                rule: Some(rule.into()),
                module: Some(module.into()),
                symbol: Some("Outlet".into()),
            })
        );
    }

    let undeclared = component_elements(&model, "#UndeclaredLayout");
    let undeclared_el = undeclared
        .iter()
        .find(|el| el.tag == "UndeclaredOutlet")
        .expect("undeclared element");
    assert_eq!(undeclared_el.role, None);
    assert_eq!(undeclared_el.role_provenance, None);
    assert_eq!(undeclared_el.module.as_deref(), Some("undeclared-ui-kit"));

    let shadowed = component_elements(&model, "#ShadowedLayout");
    assert!(
        shadowed
            .iter()
            .all(|el| el.role != Some(m::ElementRole::RouteOutlet)),
        "shadowed prop named Outlet must not be marked routeOutlet"
    );
}

#[test]
fn compiler_oracle_marks_declared_outlets_aliases_and_barrels_with_compiler_origin() {
    let Some(workspace) = node_and_ts7_available() else {
        return;
    };
    let target = workspace.join("target/route-outlet-oracle-test");
    fs::create_dir_all(&target).expect("target dir");
    let project = tempfile::tempdir_in(target).expect("temp project");
    write_file(
        project.path(),
        "tsconfig.json",
        r#"{
  "compilerOptions": {
    "target": "ES2022",
    "module": "ESNext",
    "moduleResolution": "Bundler",
    "jsx": "react-jsx",
    "strict": true,
    "noEmit": true
  },
  "include": ["src/**/*.ts", "src/**/*.tsx", "src/**/*.d.ts"]
}"#,
    );
    write_file(
        project.path(),
        "src/router-types.d.ts",
        r#"declare module "react-router" {
  export function Outlet(): null;
}
declare module "@tanstack/react-router" {
  export function Outlet(): null;
}
declare module "undeclared-ui-kit" {
  export function Outlet(): null;
}
"#,
    );
    write_file(
        project.path(),
        "src/barrel-named.ts",
        r#"export { Outlet as NamedBarrelSlot } from "react-router";
"#,
    );
    write_file(
        project.path(),
        "src/barrel-star.ts",
        r#"export * from "@tanstack/react-router";
"#,
    );
    write_file(
        project.path(),
        "src/App.tsx",
        r#"import { Outlet as AliasedSlot } from "react-router";
import { NamedBarrelSlot } from "./barrel-named";
import { Outlet as StarExportSlot } from "./barrel-star";
import { Outlet as ForeignOutlet } from "undeclared-ui-kit";

export function Layout() {
  return (
    <section>
      <AliasedSlot />
      <NamedBarrelSlot />
      <StarExportSlot />
      <ForeignOutlet />
    </section>
  );
}

export default function App() {
  return <Layout />;
}
"#,
    );

    let mut oracle = start_oracle(project.path());
    let model = extract_with_oracle(
        project.path(),
        Path::new("src/App.tsx"),
        Some(oracle.as_mut()),
    )
    .expect("extract with compiler oracle");
    assert!(
        dui_core::source_model::validate(&model).is_ok(),
        "compiler-backed model must validate"
    );

    let elements = component_elements(&model, "#Layout");
    for (tag, module, rule) in [
        ("AliasedSlot", "react-router", "react-router-outlet"),
        ("NamedBarrelSlot", "react-router", "react-router-outlet"),
        (
            "StarExportSlot",
            "@tanstack/react-router",
            "tanstack-react-router-outlet",
        ),
    ] {
        let el = elements
            .iter()
            .find(|el| el.tag == tag)
            .unwrap_or_else(|| panic!("compiler element {tag} missing"));
        assert_eq!(el.role, Some(m::ElementRole::RouteOutlet));
        assert_eq!(
            el.role_provenance.as_deref(),
            Some(&m::ElementRoleProvenance {
                origin: m::Origin::Compiler,
                rule: Some(rule.into()),
                module: Some(module.into()),
                symbol: Some("Outlet".into()),
            }),
            "expected compiler provenance for {tag}"
        );
    }

    let foreign = elements
        .iter()
        .find(|el| el.tag == "ForeignOutlet")
        .expect("foreign element");
    assert_eq!(foreign.role, None);
    assert_eq!(foreign.role_provenance, None);
}

#[test]
fn adapter_and_expander_compose_marked_alias_and_reject_undeclared_outlet() {
    let project = tempfile::tempdir().expect("tempdir");
    write_file(
        project.path(),
        "src/barrel.ts",
        r#"export { Outlet as RouteViewport } from "react-router";
"#,
    );
    write_file(
        project.path(),
        "src/App.tsx",
        r#"import { RouteViewport } from "./barrel";
import { Outlet } from "undeclared-ui-kit";

export function DeclaredShell() {
  return (
    <div data-shell="declared">
      <header>Top</header>
      <RouteViewport />
    </div>
  );
}

export function UndeclaredShell() {
  return (
    <div data-shell="undeclared">
      <header>Top</header>
      <Outlet />
    </div>
  );
}

export function LeafPage() {
  return <article><h1>Leaf</h1></article>;
}

export default function App() {
  return (
    <div>
      <DeclaredShell />
      <UndeclaredShell />
      <LeafPage />
    </div>
  );
}
"#,
    );

    let mut declared_model = extract(project.path(), Path::new("src/App.tsx")).expect("extract");
    let leaf_loc = declared_model
        .components
        .iter()
        .find(|c| c.id == "src/App.tsx#LeafPage")
        .expect("leaf")
        .location
        .clone();
    declared_model.screens = vec![m::Screen {
        id: "route:/leaf".into(),
        name: "LeafPage".into(),
        route: Some("/leaf".into()),
        route_template: None,
        component: "src/App.tsx#LeafPage".into(),
        layout_chain: vec!["src/App.tsx#DeclaredShell".into()],
        ends_at: None,
        shown_state: None,
        departures: Vec::new(),
        origin: m::Origin::Syntax,
        location: leaf_loc.clone(),
    }];

    let expanded_declared = expand_model(
        &declared_model,
        &ExpandOptions {
            component: "src/App.tsx#LeafPage".into(),
            values: InputValues::default(),
            viewport: None,
            root_font_size: None,
            settled_execution: false,
            proven_container_inline_sizes: Default::default(),
        },
    )
    .expect("expand declared layoutChain");
    assert_eq!(expanded_declared.report.placeholders, 0);
    let mut elements = Vec::new();
    collect_elements(&expanded_declared.model.components[0].root, &mut elements);
    assert!(elements.iter().any(|el| el.tag == "header"));
    assert!(elements.iter().any(|el| el.tag == "article"));
    assert!(elements.iter().all(|el| el.tag != "RouteViewport"));

    let mut undeclared_model = declared_model;
    undeclared_model.screens[0].layout_chain = vec!["src/App.tsx#UndeclaredShell".into()];
    let expanded_undeclared = expand_model(
        &undeclared_model,
        &ExpandOptions {
            component: "src/App.tsx#LeafPage".into(),
            values: InputValues::default(),
            viewport: None,
            root_font_size: None,
            settled_execution: false,
            proven_container_inline_sizes: Default::default(),
        },
    )
    .expect("expand undeclared layoutChain");
    assert_eq!(expanded_undeclared.report.placeholders, 1);
    assert!(
        expanded_undeclared
            .report
            .placeholders_by_reason
            .keys()
            .any(|reason| reason.contains("missing route outlet")),
        "undeclared outlet must degrade to missing route outlet, got {:?}",
        expanded_undeclared.report.placeholders_by_reason
    );
    let mut undeclared_elements = Vec::new();
    collect_elements(
        &expanded_undeclared.model.components[0].root,
        &mut undeclared_elements,
    );
    assert!(undeclared_elements.iter().any(|el| el.tag == "Outlet"));
    assert!(undeclared_elements.iter().all(|el| el.tag != "article"));
}
