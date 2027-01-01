//! The extractor against the installed compiler.
use super::*;

const PAGE: &str = r#"// 한글 😀
import { useState } from "react";
import { create } from "store";
const useCart = create(() => ({ open: false, mode: "grid" as "grid" | "list", clear() {} }));
export function Page({ ready }: { ready: boolean }) {
  const [tab, setTab] = useState<"a" | "b" | null>("a");
  const params = new URLSearchParams("");
  const step = params.get("step") ?? "one";
  const last = params.get("step") === "last";
  if (tab === "b") return null;
  return <main aria-busy={ready}>{ready && <p>Ready 😀</p>}{last ? <b>Yes</b> : <i>No</i>}<Row/></main>;
}
const Row = () => <hr />;
export async function load(): Promise<{ items: { id: number; note?: string }[]; at: Date }> {
  const answer = await fetch("/api/items");
  return answer.json();
}
export const other = async () => (await (await fetch("//cdn/x")).json()) as { id: 1 };
"#;

fn project() -> Option<tempfile::TempDir> {
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    if !workspace
        .join("node_modules/typescript/package.json")
        .is_file()
    {
        return None;
    }
    let temp = tempfile::tempdir_in(workspace).expect("project");
    let write = |file: &str, text: &str| {
        let path = temp.path().join(file);
        fs::create_dir_all(path.parent().expect("folder")).expect("folder");
        fs::write(path, text).expect("file");
    };
    for (name, version, types) in [
        (
            "react",
            "19.0.0",
            "export declare function useState<S>(first: S): [S, (next: S) => void];
             declare global { namespace JSX { interface IntrinsicElements { [tag: string]: any } } }",
        ),
        (
            "store",
            "1.0.0",
            "export declare function create<T>(make: () => T): T;",
        ),
    ] {
        let package = json!({"name":name,"version":version,"types":"index.d.ts"});
        write(&format!("node_modules/{name}/package.json"), &package.to_string());
        write(&format!("node_modules/{name}/index.d.ts"), types);
    }
    write(
        "tsconfig.json",
        r#"{"compilerOptions":{"jsx":"preserve","strict":true,"module":"esnext","moduleResolution":"bundler","types":[]},"files":["page.tsx"]}"#,
    );
    write("page.tsx", PAGE);
    write(
        "rules.json",
        r#"{"schemaVersion":1,"rules":[{"package":"store","symbol":"create","kind":"store"}]}"#,
    );
    write("spec.json", r#"{"rulePacks":["rules.json"]}"#);
    Some(temp)
}

#[test]
fn the_facts_of_a_page_follow_the_types_of_its_program() {
    let Some(project) = project() else { return };
    let root = project.path();
    let result = TypeScript
        .facts(root, &root.join("spec.json"))
        .expect("facts");
    let facts = result["facts"].as_array().expect("facts");
    let units: Vec<u16> = PAGE.encode_utf16().collect();
    let rows: Vec<String> = facts
        .iter()
        .map(|fact| {
            let start = fact["start"].as_u64().expect("start") as usize;
            let code: String = String::from_utf16_lossy(&units[start..])
                .chars()
                .take(12)
                .collect();
            let text = |key: &str| fact[key].as_str().unwrap_or("-").to_owned();
            format!(
                "{} {} {} {} `{code}`",
                fact["line"],
                text("owner"),
                text("kind"),
                text("label")
            )
        })
        .collect();
    assert_eq!(rows, EXPECTED);
    let find = |kind: &str| facts.iter().find(|fact| fact["kind"] == kind).expect(kind);
    let store = &find("store")["fields"];
    assert_eq!(
        store.as_array().map(Vec::len),
        Some(2),
        "a function is no state"
    );
    assert_eq!(store[1]["type"], r#""grid" | "list""#);
    let slot = find("slot");
    assert_eq!(slot["setter"], "setTab");
    assert_eq!(
        slot["shape"]["members"][0],
        json!({"kind":"literal","value":null})
    );
    let response = &find("httpResponse")["shape"]["fields"];
    let item = json!({"kind":"object","fields":[{"name":"id","shape":{"kind":"number"}}]});
    assert_eq!(
        response[1]["shape"]["item"], item,
        "an optional field is left out"
    );
    let guard = facts.iter().find(|fact| fact["arms"]["kind"] == "logical");
    assert_eq!(guard.expect("guard")["textWhenTrue"], "Ready 😀");
}

#[test]
fn a_file_outside_the_program_is_named() {
    let Some(project) = project() else { return };
    let root = project.path();
    let spec = root.join("other.json");
    fs::write(&spec, r#"{"sources":["none.tsx"]}"#).expect("spec");
    let (code, reply) = TypeScript.facts(root, &spec).expect_err("no such file");
    assert_eq!(code, 3);
    assert_eq!(reply["reason"], "not in compiler project: none.tsx");
}

const EXPECTED: &[&str] = &[
    "4 (module) store useCart `create(() =>`",
    r#"6 Page slot tab `useState<"a"`"#,
    r#"8 Page searchParam step `params.get("`"#,
    r#"9 Page searchParam step `params.get("`"#,
    r#"10 Page branch tab === "b" `if (tab === `"#,
    "11 Page control main `<main aria-b`",
    "11 Page branch ready `ready && <p>`",
    "11 Page branch last `last ? <b>Ye`",
    "11 Page renders Row `<Row/></main`",
    "16 load httpResponse /api/items `answer.json(`",
];
