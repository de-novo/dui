//! Compiler-first TypeScript parsing, type-only syntax recovery, module resolution,
//! and explicit no-compiler fallback reporting (#849).

mod json_files;
mod session_facts;

use dui_core::source_model as m;
use dui_lang_typescript::semantic_oracle::TypeScriptSemanticOracle;
use dui_lang_typescript::{extract, extract_with_oracle};
use dui_ports::{CompilerModuleResolution, TypeOracle, TypeOracleSession};
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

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

fn temp_project_in_workspace(workspace: &Path) -> tempfile::TempDir {
    let target = workspace.join("target/compiler-parse-resolve-test");
    fs::create_dir_all(&target).expect("target fixture root");
    tempfile::tempdir_in(target).expect("temp project")
}

fn write_file(root: &Path, rel: &str, contents: &str) {
    let full = root.join(rel);
    if let Some(parent) = full.parent() {
        fs::create_dir_all(parent).expect("create parent dirs");
    }
    fs::write(full, contents).expect("write fixture file");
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
fn compiler_recovers_export_type_star_and_import_type_query_while_keeping_runtime_code() {
    let Some(workspace) = node_and_ts7_available() else {
        return;
    };
    let project = temp_project_in_workspace(&workspace);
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
  "include": ["src/**/*.ts", "src/**/*.tsx"]
}"#,
    );
    write_file(
        project.path(),
        "src/records.ts",
        r#"export interface OrderRecord {
  status: "open" | "closed";
}
"#,
    );
    write_file(
        project.path(),
        "src/types.tsx",
        r#"export type * from "./records";

export type OrderStatus = import("./records").OrderRecord["status"];

export function StatusBadge() {
  const label: import("./records").OrderRecord["status"] = "open";
  return <span>{label}</span>;
}
"#,
    );
    write_file(
        project.path(),
        "src/App.tsx",
        r#"import { StatusBadge, type OrderStatus } from "./types";

export default function App() {
  const status: OrderStatus = "open";
  return <main data-status={status}><StatusBadge /></main>;
}
"#,
    );

    let mut oracle = start_oracle(project.path());
    let model = extract_with_oracle(
        project.path(),
        Path::new("src/App.tsx"),
        Some(oracle.as_mut()),
    )
    .expect("extract with compiler");
    m::validate(&model).expect("valid source model");

    assert!(
        !model.diagnostics.iter().any(|d| d.code == "parse-error"),
        "compiler-accepted type-only syntax must not emit parse-error: {:?}",
        model.diagnostics
    );
    assert!(
        !model
            .diagnostics
            .iter()
            .any(|d| d.code == "unresolved-import"),
        "expected zero unresolved-import diagnostics: {:?}",
        model.diagnostics
    );
    assert!(
        model.components.iter().any(|c| c.name == "StatusBadge"),
        "runtime component in file with unparsed type-only syntax must survive"
    );
    assert!(
        model.files.iter().any(|f| f.path == "src/records.ts"),
        "compiler-resolved type-only dependency src/records.ts must be tracked"
    );
    let unparsed_type: Vec<_> = model
        .diagnostics
        .iter()
        .filter(|d| d.code == "unparsed-type-syntax")
        .collect();
    assert!(
        unparsed_type.len() >= 2,
        "expected explicit unparsed-type-syntax diagnostics for skipped type-only regions: {:?}",
        model.diagnostics
    );
    assert!(
        unparsed_type.iter().all(|d| {
            d.location
                .as_ref()
                .is_some_and(|loc| loc.file == "src/types.tsx" && loc.line > 0)
        }),
        "unparsed-type-syntax diagnostics must carry exact file and line: {unparsed_type:?}"
    );
}

#[test]
fn compiler_resolves_tsconfig_extends_alias_to_dts_and_package_internal_relative_imports() {
    let Some(workspace) = node_and_ts7_available() else {
        return;
    };
    let project = temp_project_in_workspace(&workspace);
    write_file(
        project.path(),
        "tsconfig.base.json",
        r#"{
  "compilerOptions": {
    "target": "ES2022",
    "module": "ESNext",
    "moduleResolution": "Bundler",
    "jsx": "react-jsx",
    "paths": {
      "@/*": ["./src/*"]
    }
  }
}"#,
    );
    write_file(
        project.path(),
        "tsconfig.json",
        r#"{
  "extends": "./tsconfig.base.json",
  "include": ["src/**/*.ts", "src/**/*.tsx", "src/**/*.d.ts"]
}"#,
    );
    write_file(
        project.path(),
        "src/types/session.d.ts",
        r#"export interface SessionState {
  signedIn: boolean;
  role: "member" | "admin";
}
"#,
    );
    write_file(
        project.path(),
        "node_modules/pkg-internal/package.json",
        r#"{
  "name": "pkg-internal",
  "type": "module",
  "exports": {
    ".": {
      "types": "./dist/index.d.ts",
      "import": "./dist/index.js"
    }
  }
}"#,
    );
    write_file(
        project.path(),
        "node_modules/pkg-internal/dist/index.d.ts",
        "export { formatLabel } from \"./lib/util.js\";\n",
    );
    write_file(
        project.path(),
        "node_modules/pkg-internal/dist/lib/util.d.ts",
        "export declare function formatLabel(value: string): string;\n",
    );
    write_file(
        project.path(),
        "node_modules/pkg-internal/dist/index.js",
        "import { formatLabel } from \"./lib/util.js\";\nexport { formatLabel };\n",
    );
    write_file(
        project.path(),
        "node_modules/pkg-internal/dist/lib/util.js",
        "export function formatLabel(value) { return value; }\n",
    );
    write_file(
        project.path(),
        "src/App.tsx",
        r#"import type { SessionState } from "@/types/session";
import { formatLabel } from "pkg-internal";

export default function App() {
  const session: SessionState = { signedIn: true, role: "admin" };
  return <main>{formatLabel(session.role)}</main>;
}
"#,
    );

    let mut oracle = start_oracle(project.path());
    let model = extract_with_oracle(
        project.path(),
        Path::new("src/App.tsx"),
        Some(oracle.as_mut()),
    )
    .expect("extract with compiler");
    m::validate(&model).expect("valid source model");

    assert!(
        !model
            .diagnostics
            .iter()
            .any(|d| d.code == "unresolved-import" || d.code == "parse-error"),
        "expected zero unresolved-import and parse-error diagnostics: {:?}",
        model.diagnostics
    );
    assert!(
        model.files.iter().any(|f| {
            f.path == "src/App.tsx" && f.imports.iter().any(|imp| imp == "src/types/session.d.ts")
        }),
        "expected inherited @/types/session alias to resolve to src/types/session.d.ts: {:?}",
        model.files
    );
    assert!(
        model
            .files
            .iter()
            .any(|f| f.path == "node_modules/pkg-internal/dist/lib/util.js"),
        "expected internal relative .js import inside package to resolve: {:?}",
        model.files
    );
}

#[test]
fn compiler_reports_real_syntax_errors_as_parse_error() {
    let Some(workspace) = node_and_ts7_available() else {
        return;
    };
    let project = temp_project_in_workspace(&workspace);
    write_file(
        project.path(),
        "tsconfig.json",
        r#"{"compilerOptions":{"jsx":"react-jsx","module":"ESNext","moduleResolution":"Bundler"},"include":["src/**/*.tsx"]}"#,
    );
    write_file(
        project.path(),
        "src/App.tsx",
        "export default function App( {\n  return <main>broken</main>;\n}\n",
    );

    let mut oracle = start_oracle(project.path());
    let model = extract_with_oracle(
        project.path(),
        Path::new("src/App.tsx"),
        Some(oracle.as_mut()),
    )
    .expect("extract with compiler");

    assert!(
        model.diagnostics.iter().any(|d| {
            d.code == "parse-error"
                && d.message.contains("expected")
                && d.location
                    .as_ref()
                    .is_some_and(|loc| loc.file == "src/App.tsx" && loc.line > 0)
        }),
        "real compiler syntax error must still report parse-error: {:?}",
        model.diagnostics
    );
}

#[test]
fn no_compiler_fallback_reports_unparsed_files_and_unhandled_imports_explicitly() {
    let project = tempfile::tempdir().expect("temp project");
    write_file(
        project.path(),
        "tsconfig.base.json",
        r#"{"compilerOptions":{"paths":{"~/*":["./src/*"]}}}"#,
    );
    write_file(
        project.path(),
        "tsconfig.json",
        r#"{"extends":"./tsconfig.base.json","compilerOptions":{"paths":{"@/*":["./src/*"]}}}"#,
    );
    write_file(
        project.path(),
        "src/records.ts",
        "export interface OrderRecord { status: \"open\" | \"closed\"; }\n",
    );
    write_file(
        project.path(),
        "src/types.tsx",
        r#"export type * from "./records";
export type OrderStatus = import("./records").OrderRecord["status"];
export function Badge() {
  return <span>ok</span>;
}
"#,
    );
    write_file(
        project.path(),
        "src/types/session.d.ts",
        "export interface SessionState { signedIn: boolean; }\n",
    );
    write_file(
        project.path(),
        "src/App.tsx",
        r#"import type { SessionState } from "@/types/session";
import { inheritedThing } from "~/inherited";
import { Badge } from "./types";

export default function App() {
  const _s: SessionState = { signedIn: true };
  return <main data-x={inheritedThing}><Badge /></main>;
}
"#,
    );

    let model = extract(project.path(), Path::new("src/App.tsx")).expect("fallback extract");
    m::validate(&model).expect("valid fallback model");

    assert!(
        model.components.iter().any(|c| c.name == "Badge"),
        "fallback must keep runtime component even when file has unparsed type syntax"
    );
    assert!(
        model.diagnostics.iter().any(|d| {
            d.code == "parse-error"
                && d.location
                    .as_ref()
                    .is_some_and(|loc| loc.file == "src/types.tsx" && loc.line > 0)
        }),
        "fallback must report unparsed file with file and line: {:?}",
        model.diagnostics
    );
    assert!(
        model.diagnostics.iter().any(|d| {
            d.code == "unresolved-import"
                && d.message == "@/types/session"
                && d.location
                    .as_ref()
                    .is_some_and(|loc| loc.file == "src/App.tsx" && loc.line == 1)
        }),
        "fallback must report unresolved alias to .d.ts per import: {:?}",
        model.diagnostics
    );
    assert!(
        model.diagnostics.iter().any(|d| {
            d.code == "compiler-fallback-import"
                && d.message.contains("~/inherited")
                && d.location
                    .as_ref()
                    .is_some_and(|loc| loc.file == "src/App.tsx" && loc.line == 2)
        }),
        "fallback must explicitly report unhandled bare/inherited imports instead of silently dropping them: {:?}",
        model.diagnostics
    );
}

#[cfg(unix)]
#[test]
fn compiler_preserves_symlinked_monorepo_workspace_package_sources() {
    let Some(workspace) = node_and_ts7_available() else {
        return;
    };
    let root = temp_project_in_workspace(&workspace);
    write_file(
        root.path(),
        "package.json",
        r#"{"name":"mono-root","private":true,"workspaces":["packages/*","apps/*"]}"#,
    );
    write_file(
        root.path(),
        "packages/ui/package.json",
        r#"{"name":"@ws/ui","type":"module","exports":{"./button":"./src/button.tsx"}}"#,
    );
    write_file(
        root.path(),
        "packages/ui/src/button.tsx",
        "export function Button() { return <button>Go</button>; }\n",
    );
    write_file(
        root.path(),
        "apps/web/package.json",
        r#"{"name":"@ws/web","type":"module","dependencies":{"@ws/ui":"workspace:*"}}"#,
    );
    write_file(
        root.path(),
        "apps/web/tsconfig.json",
        r#"{"compilerOptions":{"target":"ES2022","module":"ESNext","moduleResolution":"Bundler","jsx":"react-jsx"},"include":["src/**/*.tsx"]}"#,
    );
    write_file(
        root.path(),
        "apps/web/src/App.tsx",
        r#"import { Button } from "@ws/ui/button";
export default function App() {
  return <main><Button /></main>;
}
"#,
    );
    let scope_dir = root.path().join("node_modules/@ws");
    fs::create_dir_all(&scope_dir).expect("node_modules/@ws");
    std::os::unix::fs::symlink(root.path().join("packages/ui"), scope_dir.join("ui"))
        .expect("symlink workspace package");

    let app_dir = root.path().join("apps/web");
    let mut oracle = start_oracle(&app_dir);
    let mut cache = dui_lang_typescript::ParseCache::for_source_root(root.path(), &app_dir);
    let (model, _) = dui_lang_typescript::extract_incremental_watched_with_oracle(
        root.path(),
        Path::new("apps/web/src/App.tsx"),
        &mut cache,
        true,
        Some(oracle.as_mut()),
        &[],
        false,
    )
    .expect("extract workspace member with compiler");
    m::validate(&model).expect("valid workspace source model");

    assert!(
        model
            .files
            .iter()
            .any(|f| f.path == "packages/ui/src/button.tsx"),
        "symlinked first-party workspace package must resolve to its source file: {:?}",
        model.files
    );
    assert!(
        model.components.iter().any(|c| c.name == "Button"),
        "workspace package component must be extracted: {:?}",
        model.components.iter().map(|c| &c.name).collect::<Vec<_>>()
    );
}

#[test]
fn typescript71_file_notifications_refresh_the_snapshot_program() {
    let Some(workspace) = node_and_ts7_available() else {
        return;
    };
    let compiler_package: Value = serde_json::from_slice(
        &fs::read(workspace.join("node_modules/typescript/package.json"))
            .expect("workspace TypeScript package"),
    )
    .expect("workspace TypeScript package json");
    assert_eq!(
        compiler_package["version"].as_str(),
        Some("7.1.2"),
        "this regression test covers the real TypeScript 7.1.2 stable API install"
    );
    let project = temp_project_in_workspace(&workspace);
    write_file(
        project.path(),
        "tsconfig.json",
        r#"{"compilerOptions":{"target":"ES2022","strict":true},"include":["src/**/*.ts"]}"#,
    );
    write_file(
        project.path(),
        "src/input.ts",
        "export const value: string = \"value\";\n",
    );
    let mut oracle = start_oracle(project.path());
    let queries = vec![json!({
        "id": "value",
        "file": "src/input.ts",
        "start": 13,
        "end": 18,
    })];
    let first = oracle
        .query_types(&queries, &[], false)
        .expect("initial type query");
    assert_eq!(
        first["inputTypes"][0]["type"].as_str(),
        Some("string"),
        "initial type: {first:?}"
    );

    write_file(
        project.path(),
        "src/input.ts",
        "export const value: number = 1;\n",
    );
    let second = oracle
        .query_types(&queries, &[PathBuf::from("src/input.ts")], false)
        .expect("updated type query");
    assert_eq!(
        second["inputTypes"][0]["type"].as_str(),
        Some("number"),
        "the file notification must refresh the 7.1 snapshot program: {second:?}"
    );
}

#[test]
fn compiler_program_scan_uses_extended_tsconfig_sources_and_ambient_types() {
    let Some(workspace) = node_and_ts7_available() else {
        return;
    };
    let project = temp_project_in_workspace(&workspace);
    write_file(
        project.path(),
        "tsconfig.json",
        r#"{"extends":"./generated/tsconfig.base.json"}"#,
    );
    write_file(
        project.path(),
        "generated/tsconfig.base.json",
        r#"{
  "compilerOptions": {
    "target":"ES2022",
    "lib":["ES2022","DOM"],
    "module":"ESNext",
    "moduleResolution":"Bundler",
    "strict":true,
    "paths":{"$lib/*":["../src/lib/*"]}
  },
  "include":["./ambient.d.ts","../src/**/*.ts","../src/**/*.svelte.ts"],
  "exclude":["../src/excluded.ts"]
}"#,
    );
    write_file(
        project.path(),
        "generated/ambient.d.ts",
        "declare function $state<T>(initial: T): T;\n",
    );
    write_file(
        project.path(),
        "src/lib/session-config.ts",
        r#"export const sessionConfig = { access: { key: "checked:session" } } as const;
"#,
    );
    write_file(
        project.path(),
        "src/lib/auth.svelte.ts",
        r#"import { sessionConfig } from "$lib/session-config";
export interface SessionUser { id: string; name: string; nick?: string }
const SESSION_KEY = sessionConfig.access.key;
const currentUser = $state<SessionUser>({ id: "", name: "" });
export function writeSession() {
  localStorage.setItem(SESSION_KEY, JSON.stringify(currentUser));
}
function isSessionUser(value: unknown): value is SessionUser {
  return typeof value === "object" && value !== null
    && typeof (value as SessionUser).id === "string"
    && typeof (value as SessionUser).name === "string";
}
export function readSession() {
  const parsed = JSON.parse(localStorage.getItem(SESSION_KEY));
  if (!isSessionUser(parsed)) return null;
  return parsed;
}
"#,
    );
    write_file(
        project.path(),
        "src/excluded.ts",
        r#"export function excludedWrite(value: { id: string }) {
  localStorage.setItem("excluded:session", JSON.stringify(value));
}
"#,
    );

    let mut oracle = start_oracle(project.path());
    let rows = oracle
        .inspect_program_files(&[], false)
        .expect("program inspection");
    let files = rows
        .iter()
        .filter_map(|row| row.file.as_deref())
        .map(|file| file.to_string_lossy().replace('\\', "/"))
        .collect::<std::collections::BTreeSet<_>>();
    assert!(
        files.contains("src/lib/auth.svelte.ts"),
        "tsconfig program source is inspected: {files:?}"
    );
    assert!(
        files.contains("src/lib/session-config.ts"),
        "path-alias dependency is in the same official program: {files:?}"
    );
    assert!(
        !files.contains("src/excluded.ts"),
        "files excluded by the extended tsconfig are not scanned: {files:?}"
    );
    assert!(
        !files.contains("generated/ambient.d.ts"),
        "ambient declarations resolve types but are not source facts: {files:?}"
    );

    let auth = rows
        .iter()
        .find(|row| {
            row.file
                .as_deref()
                .is_some_and(|file| file == Path::new("src/lib/auth.svelte.ts"))
        })
        .unwrap_or_else(|| panic!("auth program row: {rows:?}"));
    let resolution = auth
        .resolutions
        .get("$lib/session-config")
        .unwrap_or_else(|| panic!("path-alias resolution: {:?}", auth.resolutions));
    assert!(
        matches!(
            resolution,
            CompilerModuleResolution::File {
                path,
                is_external_library: false,
                ..
            } if path.ends_with("src/lib/session-config.ts")
        ),
        "official compiler resolves the path alias into the project: {resolution:?}"
    );
    let write = auth
        .session_writes
        .iter()
        .find(|write| write.key == "checked:session")
        .unwrap_or_else(|| panic!("literal-typed writer key: {:?}", auth.session_writes));
    assert_eq!(write.value_shape["kind"], "object", "{write:?}");
    for field in ["id", "name", "nick"] {
        assert!(
            write.value_shape["fields"]
                .as_array()
                .expect("writer fields")
                .iter()
                .any(|entry| entry["name"] == field),
            "ambient $state type supplies writer field {field}: {write:?}"
        );
    }
    let read = auth
        .session_reads
        .iter()
        .find(|read| read.key.as_deref() == Some("checked:session"))
        .unwrap_or_else(|| panic!("literal-typed reader key: {:?}", auth.session_reads));
    assert_eq!(
        read.consumer_shape.as_ref().expect("reader shape")["kind"],
        "object"
    );
    assert_eq!(
        read.consumer_shape_proof
            .as_ref()
            .expect("reader proof")
            .kind,
        m::SessionShapeProofKind::TypeGuard
    );
}

#[test]
fn compiler_service_start_reports_why_project_typescript_is_unusable() {
    let Some(workspace) = node_and_ts7_available() else {
        return;
    };
    let project = temp_project_in_workspace(&workspace);
    write_file(
        project.path(),
        "tsconfig.json",
        r#"{"compilerOptions":{"strict":true},"include":["src/**/*.ts"]}"#,
    );
    write_file(
        project.path(),
        "node_modules/typescript/package.json",
        r#"{"name":"typescript","version":"6.0.0"}"#,
    );
    let start = TypeScriptSemanticOracle
        .type_service_detailed(
            project.path(),
            Path::new("tsconfig.json"),
            512 * 1024 * 1024,
            Duration::from_secs(15),
        )
        .expect("detailed compiler service start");
    assert!(start.service.is_none());
    let reason = start.unavailable_reason.expect("unavailable reason");
    assert!(
        reason.contains("official stable TypeScript 7.x") && reason.contains("6.0.0"),
        "{reason}"
    );
}
