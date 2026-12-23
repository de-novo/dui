//! Storage and fetch facts with the shapes of their values.

use super::{node_and_ts7_available, start_oracle, temp_project_in_workspace, write_file};
use dui_core::source_model as m;
use dui_lang_typescript::extract_with_oracle;
use serde_json::Value;
use std::path::Path;

#[test]
fn compiler_reports_storage_and_fetch_facts_with_literal_keys_and_response_shapes() {
    let Some(workspace) = node_and_ts7_available() else {
        return;
    };
    let project = temp_project_in_workspace(&workspace);
    write_file(
        project.path(),
        "tsconfig.json",
        r#"{"compilerOptions":{"target":"ES2022","lib":["ES2022","DOM"],"module":"ESNext","moduleResolution":"Bundler","strict":true},"include":["src/**/*.tsx"]}"#,
    );
    write_file(
        project.path(),
        "src/App.tsx",
        r#"interface Session { user: { id: string }; roles: string[] }
interface Row { id: string }
const key = "session";
export async function load(dynamic: string) {
  const session = JSON.parse(localStorage.getItem(key) ?? "{}") as Session;
  const rows: Row[] = await (await fetch("/api/rows")).json();
  void fetch("/api/untyped").then((response) => response.json());
  void fetch(dynamic).then((response) => response.json() as Promise<Row[]>);
  void localStorage.getItem(dynamic);
  return { session, rows };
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

    let session = model
        .session_reads
        .iter()
        .find(|read| read.key.as_deref() == Some("session"))
        .expect("constant storage key fact");
    assert_eq!(session.origin, m::Origin::Compiler);
    assert_eq!(
        session
            .consumer_shape
            .as_ref()
            .and_then(|shape| shape.get("kind"))
            .and_then(Value::as_str),
        Some("object"),
        "typed JSON consumer shape: {session:?}"
    );
    assert!(
        model
            .session_reads
            .iter()
            .any(|read| read.key.is_none() && read.unresolved.is_some()),
        "dynamic storage key stays unresolved: {:?}",
        model.session_reads
    );

    let rows = model
        .fetch_reads
        .iter()
        .find(|read| read.url.as_deref() == Some("/api/rows"))
        .expect("typed fetch fact");
    assert_eq!(
        rows.response_shape
            .as_ref()
            .and_then(|shape| shape.get("kind"))
            .and_then(Value::as_str),
        Some("array"),
        "typed fetch response shape: {rows:?}"
    );
    let untyped = model
        .fetch_reads
        .iter()
        .find(|read| read.url.as_deref() == Some("/api/untyped"))
        .expect("untyped fetch fact");
    assert!(
        untyped.response_shape.is_none(),
        "untyped fetch stays unresolved: {untyped:?}"
    );
    assert!(
        model
            .fetch_reads
            .iter()
            .any(|read| read.url.is_none() && read.unresolved.is_some()),
        "dynamic fetch URL stays unresolved: {:?}",
        model.fetch_reads
    );
}

#[test]
fn compiler_identifies_storage_reads_by_default_library_symbol_not_identifier_text() {
    let Some(workspace) = node_and_ts7_available() else {
        return;
    };
    let project = temp_project_in_workspace(&workspace);
    write_file(
        project.path(),
        "tsconfig.json",
        r#"{"compilerOptions":{"target":"ES2022","lib":["ES2022","DOM"],"module":"ESNext","moduleResolution":"Bundler","strict":true},"include":["src/**/*.tsx"]}"#,
    );
    write_file(
        project.path(),
        "src/App.tsx",
        r#"const aliased = localStorage;
let reassigned = localStorage;
export function read(localStorage: { getItem(key: string): string | null }, store: Storage) {
  return [
    window.localStorage.getItem("through-window"),
    globalThis.sessionStorage.getItem("through-global"),
    aliased.getItem("through-const"),
    reassigned.getItem("through-let"),
    localStorage.getItem("shadowed-parameter"),
    store.getItem("unknown-storage"),
  ];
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

    let keyed = |key: &str| {
        model
            .session_reads
            .iter()
            .find(|read| read.key.as_deref() == Some(key))
    };
    for (key, mechanism) in [
        ("through-window", m::SessionReadMechanism::LocalStorage),
        ("through-global", m::SessionReadMechanism::SessionStorage),
        ("through-const", m::SessionReadMechanism::LocalStorage),
    ] {
        let read = keyed(key).unwrap_or_else(|| {
            panic!(
                "{key} is a checker-resolved storage read: {:?}",
                model.session_reads
            )
        });
        assert_eq!(read.mechanism, mechanism, "{read:?}");
        assert_eq!(read.origin, m::Origin::Compiler, "{read:?}");
        assert_eq!(
            read.location.file, "src/App.tsx",
            "project-relative: {read:?}"
        );
        assert!(read.id.starts_with("src/App.tsx#session-read."), "{read:?}");
    }
    for key in ["through-let", "shadowed-parameter", "unknown-storage"] {
        assert!(
            keyed(key).is_none(),
            "{key} does not resolve to a default-library storage global: {:?}",
            model.session_reads
        );
    }
}

#[test]
fn compiler_records_writer_and_reader_shapes_for_structured_session_values() {
    let Some(workspace) = node_and_ts7_available() else {
        return;
    };
    let project = temp_project_in_workspace(&workspace);
    write_file(
        project.path(),
        "tsconfig.json",
        r#"{"compilerOptions":{"target":"ES2022","lib":["ES2022","DOM"],"module":"ESNext","moduleResolution":"Bundler","jsx":"preserve","strict":true},"include":["src/**/*.ts","src/**/*.tsx"]}"#,
    );
    write_file(
        project.path(),
        "src/writer.ts",
        r#"export interface User { id: string; name: string; nick?: string }
const key = "session";
export function writeUser(user: User) {
  localStorage.setItem(key, JSON.stringify(user));
}
export function writeUnproven(value: unknown) {
  localStorage.setItem("unproven-write", JSON.stringify(value));
}
export function writeReplacer(user: User) {
  localStorage.setItem("replacer-write", JSON.stringify(user, (_key, value) => value));
}
export function writeInert(user: User) {
  localStorage.setItem("inert-write", JSON.stringify(user, null, 2));
}
export function writeShadowedStorage(localStorage: { setItem(key: string, value: string): void }, user: User) {
  localStorage.setItem("shadow-write", JSON.stringify(user));
}
export function writeShadowedJson(user: User) {
  const serializer = { stringify: (value: unknown) => String(value) };
  const JSON = serializer;
  localStorage.setItem("shadow-json-write", JSON.stringify(user));
}
"#,
    );
    write_file(
        project.path(),
        "src/App.tsx",
        r#"import { writeUser, type User } from "./writer";
void writeUser;
function isUser(value: unknown): value is User {
  return typeof value === "object" && value !== null
    && typeof (value as User).id === "string"
    && typeof (value as User).name === "string";
}
export function readSession() {
  const parsed = JSON.parse(localStorage.getItem("session"));
  if (!isUser(parsed)) {
    localStorage.removeItem("session");
    return null;
  }
  const annotated: User = JSON.parse(localStorage.getItem("annotated-session"));
  const opaque = localStorage.getItem("opaque-session");
  const revived = JSON.parse(localStorage.getItem("revived-session"), (_key, value) => value);
  void annotated;
  void opaque;
  if (!isUser(revived)) {
    return null;
  }
  return parsed;
}
export default function App() {
  readSession();
  return <main />;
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
    let json = serde_json::to_value(&model).expect("model json");

    let writes = json["sessionWrites"]
        .as_array()
        .unwrap_or_else(|| panic!("compiler writer facts: {json}"));
    let write = writes
        .iter()
        .find(|write| write["key"] == "session")
        .unwrap_or_else(|| panic!("writer shape for the literal key: {writes:?}"));
    assert_eq!(write["mechanism"], "localStorage");
    assert_eq!(write["origin"], "compiler");
    assert_eq!(write["location"]["file"], "src/writer.ts");
    assert_eq!(write["valueShape"]["kind"], "object", "{write}");
    let fields = write["valueShape"]["fields"].as_array().expect("fields");
    for name in ["id", "name", "nick"] {
        assert!(
            fields.iter().any(|field| field["name"] == name),
            "{name} in writer shape: {write}"
        );
    }
    assert!(
        writes.iter().all(|write| write["key"] != "unproven-write"),
        "unknown writer types are not representable proofs: {writes:?}"
    );
    assert!(
        writes.iter().all(|write| write["key"] != "replacer-write"),
        "an active replacer voids the serialized shape proof: {writes:?}"
    );
    let inert = writes
        .iter()
        .find(|write| write["key"] == "inert-write")
        .unwrap_or_else(|| panic!("an inert null replacer keeps the shape proof: {writes:?}"));
    assert_eq!(inert["valueShape"]["kind"], "object", "{inert}");
    for key in ["shadow-write", "shadow-json-write"] {
        assert!(
            writes.iter().all(|write| write["key"] != key),
            "userland shadows produce no writer proof for {key}: {writes:?}"
        );
    }

    let reads = json["sessionReads"].as_array().expect("session reads");
    let read = reads
        .iter()
        .find(|read| read["key"] == "session")
        .expect("reader fact");
    assert_eq!(read["consumerShape"]["kind"], "object", "{read}");
    assert_eq!(
        read["consumerShapeProof"]["kind"], "typeGuard",
        "type-guard proof site is explicit: {read}"
    );
    assert_eq!(
        read["consumerShapeProof"]["location"]["file"],
        "src/App.tsx"
    );

    let annotated = reads
        .iter()
        .find(|read| read["key"] == "annotated-session")
        .expect("annotated reader fact");
    assert_eq!(annotated["consumerShape"]["kind"], "object", "{annotated}");
    assert_eq!(
        annotated["consumerShapeProof"]["kind"], "annotatedBinding",
        "annotated binding proof site is explicit: {annotated}"
    );

    let opaque = reads
        .iter()
        .find(|read| read["key"] == "opaque-session")
        .expect("unproven reader fact");
    assert_eq!(opaque["consumerShape"]["kind"], "string", "{opaque}");
    assert!(
        opaque.get("consumerShapeProof").is_none(),
        "an unproven key carries no structured proof: {opaque}"
    );

    let revived = reads
        .iter()
        .find(|read| read["key"] == "revived-session")
        .expect("reviver reader fact");
    assert!(
        revived.get("consumerShapeProof").is_none()
            || revived["consumerShapeProof"]["kind"] != "typeGuard",
        "an active reviver voids the type-guard proof: {revived}"
    );
}

#[test]
fn compiler_tracks_strict_const_flow_and_rejects_non_json_or_reviver_false_positives() {
    let Some(workspace) = node_and_ts7_available() else {
        return;
    };
    let project = temp_project_in_workspace(&workspace);
    write_file(
        project.path(),
        "tsconfig.json",
        r#"{"compilerOptions":{"target":"ES2022","lib":["ES2022","DOM"],"module":"ESNext","moduleResolution":"Bundler","strict":true},"include":["src/**/*.ts"]}"#,
    );
    write_file(
        project.path(),
        "src/guards.ts",
        r#"export interface User { id: string; name: string; nick?: string }
export interface Admin { role: "admin"; level: number }
export function isUser(value: unknown): value is User {
  return typeof value === "object" && value !== null && typeof (value as User).id === "string";
}
export function isAdmin(value: unknown): value is Admin {
  return typeof value === "object" && value !== null && (value as Admin).role === "admin";
}
export function assertUser(value: unknown): asserts value is User {
  if (!isUser(value)) throw new Error("invalid user");
}
export function decodeCustom(raw: string): User {
  return { id: raw, name: raw };
}
"#,
    );
    write_file(
        project.path(),
        "src/session.ts",
        r#"import { isUser, isAdmin, assertUser, decodeCustom, type User } from "./guards";

export function strictConstGuard(): User | null {
  const raw = localStorage.getItem("strict-const-guard");
  if (!raw) return null;
  const parsed: unknown = JSON.parse(raw);
  if (!isUser(parsed)) return null;
  return parsed;
}

export function strictConstAnnotated() {
  const raw = localStorage.getItem("strict-const-annotated");
  if (!raw) return null;
  const user: User = JSON.parse(raw);
  return user;
}

export function conditionalParseGuard() {
  const raw = localStorage.getItem("cond-parse-guard");
  const parsed = raw ? JSON.parse(raw) : null;
  if (isUser(parsed)) return parsed;
  return null;
}

export function conditionalAnnotated() {
  const raw = localStorage.getItem("cond-annotated");
  const user: User | null = raw ? JSON.parse(raw) : null;
  return user;
}

export function asUnknownThenGuard() {
  const raw = localStorage.getItem("as-unknown-guard");
  if (!raw) return null;
  const parsed = JSON.parse(raw) as unknown;
  if (isUser(parsed)) return parsed;
  return null;
}

export function assertsGuard() {
  const raw = localStorage.getItem("asserts-guard");
  if (!raw) return null;
  const parsed: unknown = JSON.parse(raw);
  assertUser(parsed);
  return parsed;
}

export function returnTypeParse(): User | null {
  const raw = localStorage.getItem("return-type-parse");
  if (!raw) return null;
  return JSON.parse(raw);
}

export function typedRawGuard() {
  const raw: string | null = localStorage.getItem("typed-raw-guard");
  if (!raw) return null;
  const parsed: unknown = JSON.parse(raw);
  if (isUser(parsed)) return parsed;
  return null;
}

export function writerVariants(user: User, maybeUser: User | null, unknownData: unknown) {
  const payload = JSON.stringify(user);
  localStorage.setItem("alias-write", payload);
  let mutablePayload = JSON.stringify(user);
  localStorage.setItem("mutable-write", mutablePayload);
  localStorage.setItem("nonnull-write", JSON.stringify(maybeUser!));
  localStorage.setItem("as-write", JSON.stringify(unknownData as User));
}

export function falsePositives() {
  const revivedAnnotated: User = JSON.parse(localStorage.getItem("revived-annotated")!, (_k, v) => v);
  const revivedAs = JSON.parse(localStorage.getItem("revived-as")!, (_k, v) => v) as User;
  const decoded: User = decodeCustom(localStorage.getItem("custom-decode")!);
  const built: User = { id: localStorage.getItem("embedded-field") ?? "", name: "Anon" };
  const bareRaw: string | null = localStorage.getItem("bare-typed-raw");
  let mutableRaw = localStorage.getItem("mutable-raw");
  if (mutableRaw) {
    const parsed: unknown = JSON.parse(mutableRaw);
    if (isUser(parsed)) return parsed;
  }
  const conflictRaw = localStorage.getItem("conflict-guards");
  if (conflictRaw) {
    const parsed: unknown = JSON.parse(conflictRaw);
    if (isUser(parsed) || isAdmin(parsed)) return parsed;
  }
  return [revivedAnnotated, revivedAs, decoded, built, bareRaw];
}

export function hasSession(): boolean {
  return localStorage.getItem("presence-check") !== null;
}

export function shadowedJsonRead() {
  const JSON = { parse: (_raw: string): User => ({ id: "1", name: "shadow" }) };
  const user: User = JSON.parse(localStorage.getItem("shadow-json-read")!);
  return user;
}
"#,
    );

    let mut oracle = start_oracle(project.path());
    let rows = oracle
        .inspect_program_files(&[], false)
        .expect("program inspection");
    let row = rows
        .iter()
        .find(|row| {
            row.file
                .as_deref()
                .is_some_and(|file| file == Path::new("src/session.ts"))
        })
        .unwrap_or_else(|| panic!("session row: {rows:?}"));

    let read_for = |key: &str| {
        row.session_reads
            .iter()
            .find(|read| read.key.as_deref() == Some(key))
            .unwrap_or_else(|| panic!("read fact for {key}: {:?}", row.session_reads))
    };

    for (key, expected_shape, expected_proof) in [
        (
            "strict-const-guard",
            "object",
            m::SessionShapeProofKind::TypeGuard,
        ),
        (
            "strict-const-annotated",
            "object",
            m::SessionShapeProofKind::AnnotatedBinding,
        ),
        (
            "cond-parse-guard",
            "object",
            m::SessionShapeProofKind::TypeGuard,
        ),
        (
            "cond-annotated",
            "union",
            m::SessionShapeProofKind::AnnotatedBinding,
        ),
        (
            "as-unknown-guard",
            "object",
            m::SessionShapeProofKind::TypeGuard,
        ),
        (
            "asserts-guard",
            "object",
            m::SessionShapeProofKind::TypeGuard,
        ),
        (
            "return-type-parse",
            "union",
            m::SessionShapeProofKind::ReturnType,
        ),
        (
            "typed-raw-guard",
            "object",
            m::SessionShapeProofKind::TypeGuard,
        ),
    ] {
        let read = read_for(key);
        assert_eq!(
            read.consumer_shape
                .as_ref()
                .and_then(|shape| shape.get("kind"))
                .and_then(Value::as_str),
            Some(expected_shape),
            "{key} shape: {read:?}"
        );
        assert_eq!(
            read.consumer_shape_proof.as_ref().map(|proof| proof.kind),
            Some(expected_proof),
            "{key} proof: {read:?}"
        );
    }

    for unproven_key in [
        "revived-annotated",
        "revived-as",
        "custom-decode",
        "embedded-field",
        "bare-typed-raw",
        "mutable-raw",
        "conflict-guards",
        "presence-check",
        "shadow-json-read",
    ] {
        let read = read_for(unproven_key);
        assert_eq!(
            read.consumer_shape
                .as_ref()
                .and_then(|shape| shape.get("kind"))
                .and_then(Value::as_str),
            Some("string"),
            "{unproven_key} stays opaque string: {read:?}"
        );
        assert!(
            read.consumer_shape_proof.is_none(),
            "{unproven_key} must carry no proof: {read:?}"
        );
    }

    for proven_write in ["alias-write", "nonnull-write", "as-write"] {
        let write = row
            .session_writes
            .iter()
            .find(|write| write.key == proven_write)
            .unwrap_or_else(|| panic!("{proven_write} write fact: {:?}", row.session_writes));
        assert_eq!(
            write.value_shape["kind"], "object",
            "{proven_write} must preserve narrowed User object shape: {write:?}"
        );
    }
    assert!(
        row.session_writes
            .iter()
            .all(|write| write.key != "mutable-write"),
        "mutable let payload must not produce a writer proof: {:?}",
        row.session_writes
    );
}

#[test]
fn compiler_literal_key_types_are_single_literals_not_unions_or_wide_strings() {
    let Some(workspace) = node_and_ts7_available() else {
        return;
    };
    let project = temp_project_in_workspace(&workspace);
    write_file(
        project.path(),
        "tsconfig.json",
        r#"{"compilerOptions":{"target":"ES2022","lib":["ES2022","DOM"],"module":"ESNext","moduleResolution":"Bundler","strict":true},"include":["src/**/*.ts"]}"#,
    );
    write_file(
        project.path(),
        "src/config.ts",
        r#"export const config = { auth: { sessionKey: "checked:session" } } as const;
export const unionConfig = Math.random() > 0.5
  ? { key: "checked:union-a" } as const
  : { key: "checked:union-b" } as const;
export const wideConfig: { auth: { sessionKey: string } } = {
  auth: { sessionKey: "checked:wide" },
};
"#,
    );
    write_file(
        project.path(),
        "src/writer.ts",
        r#"import { config, unionConfig, wideConfig } from "./config";
const CHECKED = config.auth.sessionKey;
const UNION = unionConfig.key;
const WIDE = wideConfig.auth.sessionKey;
export function writes(value: { id: string }) {
  localStorage.setItem(CHECKED, JSON.stringify(value));
  localStorage.setItem(config.auth.sessionKey, JSON.stringify(value));
  localStorage.setItem(UNION, JSON.stringify(value));
  localStorage.setItem(WIDE, JSON.stringify(value));
  localStorage.getItem(CHECKED);
  localStorage.getItem(UNION);
  localStorage.getItem(WIDE);
}
"#,
    );

    let mut oracle = start_oracle(project.path());
    let rows = oracle
        .inspect_program_files(&[], false)
        .expect("program inspection");
    let writer = rows
        .iter()
        .find(|row| {
            row.file
                .as_deref()
                .is_some_and(|file| file == Path::new("src/writer.ts"))
        })
        .unwrap_or_else(|| panic!("writer row: {rows:?}"));
    assert_eq!(
        writer.session_writes.len(),
        2,
        "{:?}",
        writer.session_writes
    );
    assert!(
        writer
            .session_writes
            .iter()
            .all(|write| write.key == "checked:session"),
        "constant and direct property access both prove the same single literal: {:?}",
        writer.session_writes
    );
    let read_keys = writer
        .session_reads
        .iter()
        .filter_map(|read| read.key.as_deref())
        .collect::<Vec<_>>();
    assert_eq!(read_keys, ["checked:session"], "{:?}", writer.session_reads);
    assert!(
        writer
            .session_reads
            .iter()
            .filter(|read| read.key.is_none())
            .count()
            == 2,
        "union and widened key expressions stay unresolved: {:?}",
        writer.session_reads
    );
}
