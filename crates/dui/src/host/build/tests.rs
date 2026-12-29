use crate::host::ViteHost;
use dui_ports::Host as _;
use serde_json::{Value, json};
use std::{
    fs,
    io::{Read, Write},
    net::TcpStream,
    path::Path,
};

/// A `vite` package that calls the plugins and writes what it was given.
const VITE: &str = r#"
import { mkdirSync, readFileSync, writeFileSync, lstatSync, readdirSync } from "node:fs";
import { join } from "node:path";
const load = (config, file) => {
  const id = join(config.root, file);
  for (const plugin of config.plugins) {
    const text = plugin.load?.(id);
    if (text !== undefined) return text;
  }
  return readFileSync(id, "utf8");
};
export async function build(config) {
  for (const plugin of config.plugins) plugin.configResolved?.({ base: "/base/" });
  mkdirSync(config.build.outDir);
  writeFileSync(join(config.build.outDir, "index.html"), load(config, "main.tsx") + load(config, "a.css"));
}
export async function createBuilder(config) {
  return { async buildApp() {
    const { TOKEN, NITRO_PORT } = process.env;
    const names = readdirSync(".").sort().map((n) => n + (lstatSync(n).isSymbolicLink() ? "@" : ""));
    const seen = { main: load(config, "main.tsx"), names, up: readdirSync("..").sort(), cwd: process.cwd() === config.root, TOKEN, early: NITRO_PORT ?? null, inline: config.nitro.inlineDynamicImports };
    mkdirSync(".output/server", { recursive: true });
    writeFileSync(".output/server/index.mjs", `
      import { createServer } from "node:http";
      const seen = ${JSON.stringify(seen)};
      const server = createServer((_, res) => res.end(JSON.stringify({ ...seen, preload: globalThis.preloaded })));
      server.listen(process.env.NITRO_PORT, process.env.NITRO_HOST, () =>
        console.log("➜ Listening on: http://127.0.0.1:" + server.address().port + "/"));
    `);
  } };
}
"#;

fn write(root: &Path, file: &str, text: &str) {
    let path = root.join(file);
    fs::create_dir_all(path.parent().expect("parent")).expect("directory");
    fs::write(path, text).expect(file);
}

fn project(app: &str, spec: &Value) -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("project");
    let root = dir.path();
    write(root, "dui.json", &spec.to_string());
    write(root, "package.json", "{}");
    write(root, "node_modules/vite/index.mjs", VITE);
    write(
        root,
        "node_modules/vite/package.json",
        r#"{"name":"vite","version":"8.0.0","type":"module","exports":{".":"./index.mjs"}}"#,
    );
    for (file, text) in [
        ("package.json", "{}"),
        ("main.tsx", "if (open) show();"),
        ("a.css", "@import url(\"https://fonts\");\nb{}"),
        ("dist/old.js", ""),
        (".env.local", ""),
        ("src/dist/old.js", ""),
    ] {
        write(&root.join(app), file, text);
    }
    dir
}

fn facts(file: &str, stale: bool) -> Value {
    json!({"facts": [{
        "file": file, "kind": "branch", "start": 0, "end": 17, "condition": [4, 8],
        "arms": {"kind": "if", "yes": [10, 17], "no": null},
        "label": if stale { "shut" } else { "open" },
    }]})
}

fn page(port: u16, path: &str) -> String {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).expect("connect");
    write!(
        stream,
        "GET {path} HTTP/1.1\r\nHost: localhost\r\nAccept: text/html\r\nConnection: close\r\n\r\n"
    )
    .expect("request");
    let mut answer = String::new();
    stream.read_to_string(&mut answer).expect("answer");
    answer
}

#[test]
fn a_vite_app_is_built_with_probes_and_served_at_its_base() {
    let dir = project("app", &json!({"appRoot": "app", "offlineFonts": true}));
    let spec = dir.path().join("dui.json");
    let start = |facts: &Value| ViteHost.start(dir.path(), &spec, facts);
    let host = start(&facts("app/main.tsx", false)).expect("host");
    let answer = page(host.port, "/base/any");
    assert!(answer.contains("__duiProbe"), "{answer}");
    assert!(answer.ends_with("\nb{}") && !answer.contains("https://fonts"));
    assert!(page(host.port, "/").starts_with("HTTP/1.1 404"));

    let refused = start(&facts("app/main.tsx", true))
        .err()
        .expect("stale source");
    assert_eq!(refused.0, 3);
    assert!(
        refused.1.to_string().contains("stale compiler positions"),
        "{}",
        refused.1
    );
}

#[test]
fn a_nitro_app_is_built_in_a_staged_copy() {
    let spec = json!({
        "host": "nitro", "appRoot": "apps/web", "hostEnv": {"TOKEN": "t"},
        "workspaceLinks": ["shared"], "mockPreload": "mock.mjs",
    });
    let dir = project("apps/web", &spec);
    let root = dir.path();
    write(root, "shared/x.ts", "");
    write(root, "mock.mjs", "globalThis.preloaded = true;");
    #[cfg(unix)]
    std::os::unix::fs::symlink("main.tsx", root.join("apps/web/alias.tsx")).expect("link");
    let host = ViteHost
        .start(
            root,
            &root.join("dui.json"),
            &facts("apps/web/main.tsx", false),
        )
        .expect("host");
    let answer = page(host.port, "/");
    let body = answer.split("\r\n\r\n").nth(1).expect("body");
    let start = body.find('{').expect("json");
    let end = body.rfind('}').expect("json");
    let seen: Value = serde_json::from_str(&body[start..=end]).expect("json");
    assert!(seen["main"].as_str().expect("main").contains("__duiProbe"));
    let mut names = vec!["a.css", "alias.tsx@", "main.tsx", "package.json", "src"];
    names.retain(|name| cfg!(unix) || *name != "alias.tsx@");
    assert_eq!(seen["names"], json!(names));
    assert_eq!(seen["up"], json!(["web"]));
    assert_eq!(seen["TOKEN"], "t");
    assert_eq!(seen["early"], Value::Null);
    for field in ["cwd", "inline", "preload"] {
        assert_eq!(seen[field], true, "{field}");
    }
    assert!(!root.join("apps/web/.output").exists());
}

#[test]
fn an_app_outside_the_project_or_an_unknown_host_is_refused() {
    for (spec, reason) in [
        (
            json!({"appRoot": "../out"}),
            "appRoot must be inside project",
        ),
        (json!({"host": "other"}), "unsupported host: other"),
    ] {
        let dir = project("app", &spec);
        let refused = ViteHost.start(
            dir.path(),
            &dir.path().join("dui.json"),
            &json!({"facts": []}),
        );
        let (_, detail) = refused.err().expect("refused");
        assert!(detail.to_string().contains(reason), "{detail}");
    }
}
