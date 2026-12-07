use dui_core::source_model as m;
use dui_lang_typescript::extract;
use std::fs;
use std::path::Path;

fn write(path: &Path, text: &str) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("parent");
    }
    fs::write(path, text).expect("write");
}

fn package(root: &Path, name: &str, version: &str) {
    write(
        &root.join("node_modules").join(name).join("package.json"),
        &format!(r#"{{"name":"{name}","version":"{version}"}}"#),
    );
}

fn find_registry(node: &m::Node, out: &mut Vec<m::RegistryClass>) {
    fn visit_expr(expr: &m::Expr, out: &mut Vec<m::RegistryClass>) {
        if let m::Expr::RegistryClass { registry_class } = expr {
            out.push((**registry_class).clone());
            for argument in &registry_class.arguments {
                visit_expr(argument, out);
            }
        }
    }
    match node {
        m::Node::Element(element) => {
            for value in element.props.values() {
                visit_expr(value, out);
            }
            for child in &element.children {
                find_registry(child, out);
            }
        }
        m::Node::Fragment(fragment) => {
            for child in &fragment.children {
                find_registry(child, out);
            }
        }
        m::Node::Branch(branch) => {
            for arm in &branch.arms {
                for child in &arm.children {
                    find_registry(child, out);
                }
            }
        }
        _ => {}
    }
}

fn extract_source(versioned: &[(&str, &str)], source: &str) -> m::SourceModel {
    let dir = tempfile::tempdir().expect("project");
    write(&dir.path().join("App.tsx"), source);
    for (name, version) in versioned {
        package(dir.path(), name, version);
    }
    extract(dir.path(), Path::new("App.tsx")).expect("extract")
}

fn registry_classes(model: &m::SourceModel) -> Vec<m::RegistryClass> {
    let mut out = Vec::new();
    for component in &model.components {
        find_registry(&component.root, &mut out);
    }
    out
}

#[test]
fn installed_class_helper_implementation_keeps_the_package_semantic_binding() {
    let dir = tempfile::tempdir().expect("project");
    let package = dir.path().join("node_modules/clsx");
    write(
        &package.join("package.json"),
        r#"{"name":"clsx","version":"2.1.1","main":"./dist/clsx.mjs"}"#,
    );
    write(
        &package.join("dist/clsx.mjs"),
        "export default function clsx() { return ''; }
",
    );
    write(
        &dir.path().join("App.tsx"),
        r#"import clsx from "clsx";
export default function App() {
  return <div className={clsx("a", "b")} />;
}
"#,
    );
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    let classes = registry_classes(&model);
    assert!(
        classes
            .iter()
            .any(|class| class.helper == m::RegistryClassHelper::Clsx
                && class.package == "clsx@2.1.1"),
        "the installed implementation must not hide the documented package binding: {classes:#?}"
    );
}

#[test]
fn installed_clsx_and_cn_calls_carry_versioned_provenance() {
    let model = extract_source(
        &[("clsx", "2.1.1"), ("cn", "0.5.2")],
        r#"import clsx from "clsx";
import { cn } from "cn";
export default function App({ className }: any) {
  return <div className={clsx("a", ["b"], { c: true }, className)}><em className={cn("d", className)} /></div>;
}
"#,
    );
    let classes = registry_classes(&model);
    assert!(
        classes
            .iter()
            .any(|class| class.helper == m::RegistryClassHelper::Clsx
                && class.package == "clsx@2.1.1"),
        "clsx must be recorded: {classes:#?}"
    );
    assert!(
        classes
            .iter()
            .any(|class| class.helper == m::RegistryClassHelper::Cn && class.package == "cn@0.5.2"),
        "cn must be recorded: {classes:#?}"
    );
}

#[test]
fn installed_cva_factories_carry_their_static_config() {
    let model = extract_source(
        &[("class-variance-authority", "0.7.1"), ("cn", "0.5.2")],
        r#"import { cva } from "class-variance-authority";
import { cn } from "cn";
const button = cva("base", {
  variants: { tone: { plain: "tone-plain", loud: "tone-loud" } },
  defaultVariants: { tone: "plain" },
  compoundVariants: [{ tone: ["loud"], class: "compound" }],
});
export default function App({ tone, className }: any) {
  return <button className={cn(button({ tone, className }))} />;
}
"#,
    );
    let classes = registry_classes(&model);
    let cva = classes
        .iter()
        .find(|class| class.helper == m::RegistryClassHelper::Cva)
        .expect("cva registry expression");
    assert_eq!(cva.package, "class-variance-authority@0.7.1");
    let Some(m::RegistryClassConfig::Cva {
        variants,
        default_variants,
        compound_variants,
        ..
    }) = &cva.config
    else {
        panic!("cva config must be structured")
    };
    assert_eq!(variants["tone"]["loud"], "tone-loud");
    assert_eq!(default_variants["tone"], "plain");
    assert_eq!(compound_variants[0].classes, vec!["compound"]);
}

#[test]
fn class_helper_arguments_compile_module_constant_indexing() {
    let model = extract_source(
        &[("cn", "0.5.2")],
        r#"import { cn } from "cn";
const tones = { warn: "text-warn", error: "text-error" };
export default function App({ tone }: { tone: "warn" | "error" }) {
  return <span className={cn("inline-flex", tones[tone])} />;
}
"#,
    );
    let classes = registry_classes(&model);
    let cn = classes
        .iter()
        .find(|class| class.helper == m::RegistryClassHelper::Cn)
        .expect("cn registry expression");
    let Some(m::Expr::Index { object, key }) = cn.arguments.get(1) else {
        panic!("module constant index must be structured: {cn:#?}")
    };
    let m::Expr::Literal { value } = object.as_ref() else {
        panic!("module constant must lower to a closed object literal: {cn:#?}")
    };
    assert_eq!(
        value.get("warn").and_then(|v| v.as_str()),
        Some("text-warn")
    );
    assert!(
        matches!(key.as_ref(), m::Expr::Slot { path, .. } if path.is_empty()),
        "the index key must stay prop evidence: {cn:#?}"
    );
}

#[test]
fn missing_or_out_of_range_packages_keep_legacy_uncertainty() {
    let source = r#"import clsx from "clsx";
export default function App({ className }: any) {
  return <div className={clsx("a", className)} />;
}
"#;
    for packages in [vec![], vec![("clsx", "1.9.9")], vec![("clsx", "3.0.0")]] {
        let model = extract_source(&packages, source);
        assert!(
            registry_classes(&model).is_empty(),
            "packages {packages:?} must not activate the versioned rule"
        );
        let app = model
            .components
            .iter()
            .find(|component| component.name == "App")
            .expect("App");
        let m::Node::Element(div) = &app.root else {
            panic!("div root")
        };
        assert!(
            matches!(div.props.get("className"), Some(m::Expr::Opaque { .. })),
            "unmodeled class helper call must stay opaque rather than matching by bare import name: {:?}",
            div.props.get("className")
        );
    }
}

#[test]
fn clsx_reexports_keep_the_documented_semantics() {
    let dir = tempfile::tempdir().expect("project");
    package(dir.path(), "clsx", "2.1.1");
    write(
        &dir.path().join("helper.ts"),
        r#"export { clsx as join } from "clsx";"#,
    );
    write(
        &dir.path().join("App.tsx"),
        r#"import { join } from "./helper";
export default function App() { return <div className={join("a", "b")} />; }
"#,
    );
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    assert!(
        registry_classes(&model)
            .iter()
            .any(|class| class.helper == m::RegistryClassHelper::Clsx),
        "the static re-export must resolve to the installed clsx rule"
    );
}

#[test]
fn project_local_cn_composes_installed_clsx_and_extended_tailwind_merge() {
    let dir = tempfile::tempdir().expect("project");
    package(dir.path(), "clsx", "2.1.1");
    package(dir.path(), "tailwind-merge", "3.7.1");
    write(
        &dir.path().join("lib/cn.ts"),
        r#"import { clsx, type ClassValue } from "clsx";
import { extendTailwindMerge } from "tailwind-merge";
const twMerge = extendTailwindMerge({
  extend: { theme: { text: ["body"], spacing: ["row-h"] } },
});
export function cn(...inputs: ClassValue[]): string {
  return twMerge(clsx(inputs));
}
"#,
    );
    write(
        &dir.path().join("App.tsx"),
        r#"import { cn } from "./lib/cn";
export default function App({ className }: any) {
  return <div className={cn("text-body text-primary-foreground", className)} />;
}
"#,
    );
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    let classes = registry_classes(&model);
    let merge = classes
        .iter()
        .find(|class| class.helper == m::RegistryClassHelper::TailwindMerge)
        .expect("project cn must compose tailwind-merge");
    assert_eq!(merge.rule, "tailwind-merge-extend-3");
    assert_eq!(merge.package, "tailwind-merge@3.7.1");
    let Some(m::RegistryClassConfig::TailwindMerge { theme }) = &merge.config else {
        panic!("extended tailwind-merge theme must be structured")
    };
    assert_eq!(theme["text"], vec!["body"]);
    assert_eq!(theme["spacing"], vec!["row-h"]);
    assert!(
        merge.arguments.iter().any(|argument| matches!(
            argument,
            m::Expr::RegistryClass { registry_class }
                if registry_class.helper == m::RegistryClassHelper::Clsx
                    && registry_class.package == "clsx@2.1.1"
        )),
        "the merge input must be the installed clsx composition: {classes:#?}"
    );
}

#[test]
fn single_return_project_class_functions_substitute_simple_parameters() {
    let dir = tempfile::tempdir().expect("project");
    package(dir.path(), "clsx", "2.1.1");
    package(dir.path(), "tailwind-merge", "3.7.1");
    write(
        &dir.path().join("lib/cn.ts"),
        r#"import { clsx, type ClassValue } from "clsx";
import { twMerge } from "tailwind-merge";
export function cn(...inputs: ClassValue[]): string {
  return twMerge(clsx(inputs));
}
"#,
    );
    write(
        &dir.path().join("App.tsx"),
        r#"import { cn } from "./lib/cn";
const sizes = { sm: "h-8", md: "h-9" };
function buttonClass(
  variant: string,
  size: keyof typeof sizes,
  quiet: boolean,
  className: string | undefined,
): string {
  return cn(
    "inline-flex items-center",
    quiet ? "bg-transparent" : "bg-primary",
    sizes[size],
    className,
  );
}
export default function App({ variant, size, quiet, className }: any) {
  return <button className={buttonClass(variant, size, quiet, className)} />;
}
"#,
    );
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    let classes = registry_classes(&model);
    assert!(
        classes.iter().any(
            |class| class.helper == m::RegistryClassHelper::TailwindMerge
                && class.rule == "tailwind-merge-3"
        ),
        "buttonClass must reach the project cn composition: {classes:#?}"
    );
    let m::Node::Element(root) = &model.components[0].root else {
        panic!("fixture root must be an element")
    };
    let root = serde_json::to_string(&root.props).expect("serialize");
    assert!(
        !root.contains("buttonClass("),
        "the single-return class function must not remain opaque: {root}"
    );
    assert!(
        root.contains(r#""kind":"index""#),
        "the keyed size lookup must remain a bounded index expression: {root}"
    );
}

#[test]
fn project_local_cn_stays_opaque_without_in_range_installed_helpers() {
    let source_cn = r#"import { clsx, type ClassValue } from "clsx";
import { extendTailwindMerge } from "tailwind-merge";
const twMerge = extendTailwindMerge({ extend: { theme: { text: ["body"] } } });
export function cn(...inputs: ClassValue[]): string { return twMerge(clsx(inputs)); }
"#;
    let source_app = r#"import { cn } from "./lib/cn";
export default function App() { return <div className={cn("text-body")} />; }
"#;
    for packages in [
        vec![("clsx", "2.1.1")],
        vec![("clsx", "2.1.1"), ("tailwind-merge", "4.0.0")],
        vec![("clsx", "1.9.9"), ("tailwind-merge", "3.7.1")],
    ] {
        let dir = tempfile::tempdir().expect("project");
        for (name, version) in packages {
            package(dir.path(), name, version);
        }
        write(&dir.path().join("lib/cn.ts"), source_cn);
        write(&dir.path().join("App.tsx"), source_app);
        let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
        assert!(
            registry_classes(&model).is_empty(),
            "out-of-range project helper inputs must not activate the rule"
        );
    }
}

#[test]
fn dynamic_cn_arguments_do_not_become_partial_static_styles() {
    let dir = tempfile::tempdir().expect("project");
    package(dir.path(), "cn", "0.5.2");
    write(
        &dir.path().join("style.css"),
        ".base-start { grid-column-start: 2; }\n.caller-start { grid-column-start: 1; }\n",
    );
    write(
        &dir.path().join("App.tsx"),
        r#"import "./style.css";
import { cn } from "cn";
function Action({ className }: any) {
  return <div className={cn("base-start", className)} />;
}
export default function App() {
  return <Action className="caller-start" />;
}
"#,
    );
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    let action = model
        .components
        .iter()
        .find(|component| component.name == "Action")
        .expect("Action component");
    let m::Node::Element(root) = &action.root else {
        panic!("Action root must be an intrinsic element")
    };
    let grid: Vec<_> = root
        .style
        .iter()
        .filter(|declaration| declaration.property == m::StyleProperty::GridColumnStart)
        .collect();
    assert!(
        !grid.is_empty(),
        "the built stylesheet must still leave cascade evidence: {:#?}",
        root.style
    );
    assert!(
        grid.iter().all(|declaration| {
            declaration.when.is_some()
                || matches!(declaration.value, m::StyleValue::Unresolved { .. })
        }),
        "the static half of a dynamic cn result must not become a proven winner: {grid:#?}"
    );
}
