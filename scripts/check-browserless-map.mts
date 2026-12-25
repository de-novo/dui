// `dui map` starts no browser by default (AGENTS.md#never, #368): with no Chromium available it
// still maps a static build and a running URL from the HTML their servers send, with screens,
// edges and the limitation that links only scripts add are missing.
import assert from "node:assert/strict";
import { execFileSync, spawn, spawnSync } from "node:child_process";
import {
  chmodSync,
  cpSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { extname, join, resolve } from "node:path";

const root = resolve(import.meta.dirname, "..");
const binary = resolve(process.env.DUI_BIN ?? join(root, "target/debug/dui"));
const stage = mkdtempSync(join(tmpdir(), "dui-browserless-"));

type Report = {
  browser: unknown;
  output: string;
  coverage: {
    planned: number;
    captured: number;
    verified: number;
    capturedRenderable: number;
    renderable: number;
    attempted: number;
  };
  cells: { path: string; status: string; reason?: string; image?: string }[];
  discoveredRoutes: string[];
  screenDiscovery: { limitations?: string[] };
};

const site = join(stage, "site");
mkdirSync(join(site, "docs"), { recursive: true });
const page = (file: string, title: string, body: string) =>
  writeFileSync(
    join(site, file),
    `<!doctype html><html lang="en"><head><meta charset="utf-8"><title>${title}</title></head><body>${body}</body></html>`,
  );
page(
  "index.html",
  "Home",
  `<nav><a href="/">Home</a> <a href="docs/">Docs</a> <a href="/pricing.html?plan=team">Pricing</a>
<a href="https://example.com/out">Out</a> <a href="/manual.pdf">PDF</a></nav>
<script>const a = document.createElement("a"); a.href = "/from-script.html"; document.body.append(a);</script>`,
);
page("docs/index.html", "Docs", `<a href="../">Home</a> <a href="guide.html">Guide</a>`);
page("docs/guide.html", "Guide", `<a href="/docs/">Back</a>`);
page("pricing.html", "Pricing", `<a href="/">Home</a>`);
page("from-script.html", "Only scripts reach this", "");

// DUI_CHROMIUM replaces the browser search: no browser can start.
const map = async (args: string[], home: string) => {
  const started = Date.now();
  // Asynchronous: the --url server below runs in this process.
  const child = spawn(binary, ["map", ...args], {
    env: { ...process.env, HOME: join(stage, home), DUI_CHROMIUM: join(stage, "no-browser") },
  });
  let stdout = "";
  let stderr = "";
  child.stdout.on("data", (d) => (stdout += d));
  child.stderr.on("data", (d) => (stderr += d));
  const status = await new Promise<number | null>((done) => child.on("close", done));
  assert.equal(status, 0, stderr.slice(-2000) + stdout.slice(0, 1500));
  assert.match(stderr, /planned without a browser/);
  return { report: JSON.parse(stdout) as Report, ms: Date.now() - started };
};

const check = (label: string, report: Report) => {
  assert.equal(report.browser, null, `${label}: no browser`);
  assert.deepEqual(
    [...report.discoveredRoutes].sort(),
    ["/docs/", "/docs/guide.html", "/pricing.html?plan=team"],
    `${label}: routes from the served HTML`,
  );
  assert.ok(
    report.cells.every((c) => c.status === "unverified" && c.reason === "not-rendered" && !c.image),
    `${label}: cells are planned, not captured`,
  );
  assert.equal(report.coverage.planned, report.cells.length, `${label}: planned cells`);
  assert.equal(report.coverage.captured, 0, `${label}: no captured cells`);
  assert.equal(report.coverage.attempted, 0, `${label}: legacy attempted count stays zero`);
  assert.equal(
    report.coverage.capturedRenderable,
    0,
    `${label}: no captured renderable denominator`,
  );
  assert.equal(
    report.coverage.renderable,
    report.cells.length,
    `${label}: planned renderable compatibility count`,
  );
  assert.deepEqual([...new Set(report.cells.map((c) => c.path))].sort(), [
    "/",
    "/docs/",
    "/docs/guide.html",
    "/pricing.html?plan=team",
  ]);
  assert.ok(
    report.screenDiscovery.limitations?.some((l) => /only scripts add/.test(l)),
    `${label}: the limitation is stated`,
  );
  const graph = JSON.parse(readFileSync(join(report.output, "graph.json"), "utf8")) as {
    nodes: { kind: string }[];
    edges: unknown[];
  };
  assert.ok(graph.nodes.filter((n) => n.kind === "screen").length >= 4, `${label}: screens`);
  assert.ok(graph.edges.length >= 4, `${label}: edges ${graph.edges.length}`);
};

const server = createServer((req, res) => {
  const path = new URL(req.url ?? "/", "http://x").pathname;
  const file = join(site, path.endsWith("/") ? path + "index.html" : path);
  try {
    const body = readFileSync(file);
    res.writeHead(200, { "content-type": extname(file) === ".html" ? "text/html" : "text/plain" });
    res.end(body);
  } catch {
    res.writeHead(404).end();
  }
});
try {
  const project = join(root, "fixtures/source-model");
  const tsxRunDirs: string[] = [];
  let tsxModelText = "";
  for (const entry of [[], ["--entry", "src/App.tsx"]]) {
    const tsxEnv = {
      ...process.env,
      HOME: join(stage, "tsx-home"),
      PATH: "",
      DUI_CHROMIUM: "/absent",
    };
    const report = JSON.parse(
      execFileSync(binary, ["map", project, ...entry], {
        encoding: "utf8",
        env: tsxEnv,
      }),
    );
    const artifact = (file: string) => JSON.parse(readFileSync(join(report.output, file), "utf8"));
    tsxRunDirs.push(report.output);
    assert.equal(report.screenDiscovery.kind, "tsx-source");
    assert.equal(report.browser, null);
    assert.deepEqual(report.cells, []);
    const currentModelText = readFileSync(join(report.output, "source-model.json"), "utf8");
    if (!tsxModelText) tsxModelText = currentModelText;
    assert.equal(currentModelText, tsxModelText);
    const graph = artifact("graph.json");
    assert.equal(graph.sourceModel, "source-model.json");
    assert.equal(graph.nodes[0].name, "Orders");
    assert.equal(graph.nodes[0].component, "src/Orders.tsx#Orders");
    assert.equal(graph.nodes[0].location.file, "src/App.tsx");
    assert.deepEqual(
      graph.nodes.map((n: { label: string }) => n.label),
      ["/", "/settings"],
    );
    assert.deepEqual(
      graph.edges.map((e: { source: string; target: string }) => [e.source, e.target]),
      [
        ["route:/", "route:/settings"],
        ["route:/settings", "route:/"],
      ],
    );
  }
  // The viewer's default execution path also obeys the Never rule: it may use the sandboxed
  // Node/jsdom probe, but never the configured Chromium executable. This fixture has no built
  // client artifact, so the probe must fail closed to the labelled static expansion.
  const viewerRun = tsxRunDirs[0];
  const viewerChromeLog = join(stage, "viewer-chrome-launched.log");
  const viewerChrome = join(stage, "viewer-chrome");
  writeFileSync(
    viewerChrome,
    `#!/bin/sh
echo called >> "$DUI_FAKE_CHROME_LOG"
exit 1
`,
  );
  chmodSync(viewerChrome, 0o755);
  const startViewer = async (extraArgs: string[], home: string, run = viewerRun) => {
    const child = spawn(binary, ["serve", run, ...extraArgs], {
      env: {
        ...process.env,
        HOME: join(stage, home),
        DUI_CHROMIUM: viewerChrome,
        DUI_FAKE_CHROME_LOG: viewerChromeLog,
      },
      stdio: ["ignore", "pipe", "pipe"],
    });
    let stdout = "";
    let stderr = "";
    child.stdout.on("data", (d) => (stdout += d));
    child.stderr.on("data", (d) => (stderr += d));
    const url = await new Promise<string>((resolve, reject) => {
      const timer = setTimeout(() => reject(new Error(`viewer did not start: ${stderr}`)), 5000);
      child.stdout.on("data", () => {
        const match = stdout.match(/http:\/\/127\.0\.0\.1:\d+/);
        if (match) {
          clearTimeout(timer);
          resolve(match[0]);
        }
      });
      child.on("exit", (code) => reject(new Error(`viewer exited ${code}: ${stderr}`)));
    });
    return { child, url, stderr: () => stderr };
  };
  const viewer = await startViewer([], "viewer-home");
  try {
    const component = encodeURIComponent("src/Orders.tsx#Orders");
    const query = `execute=1&component=${component}&route=${encodeURIComponent("/")}&width=390&height=844`;
    let execution: {
      status?: string;
      result?: string;
      reason?: string;
    } = {};
    let model: { diagnostics?: { code?: string; message?: string }[] } | undefined;
    for (let attempt = 0; attempt < 80; attempt += 1) {
      const body = (await (
        await fetch(`${viewer.url}/api/source-model?${query}`, { cache: "no-store" })
      ).json()) as { execution?: typeof execution; model?: typeof model };
      execution = body.execution ?? {};
      model = body.model;
      if (execution.status !== "pending" && execution.status !== "stale") break;
      await new Promise((done) => setTimeout(done, 100));
    }
    assert.equal(execution.status, "execution-failed");
    assert.equal(execution.result, "static");
    assert.match(execution.reason ?? "", /execution-input-missing/);
    assert.ok(
      model?.diagnostics?.some(
        (diagnostic) =>
          diagnostic.code === "execution-failed" &&
          diagnostic.message?.includes("static expansion used as the labelled fallback"),
      ),
      "viewer execution failure keeps the labelled static fallback",
    );
    assert.equal(existsSync(viewerChromeLog), false, "viewer execution must not invoke Chromium");
  } finally {
    viewer.child.kill("SIGTERM");
  }
  // A source edit and the subsequent JS-only rebuild are separate events.
  // Never allow the old output to replace the new static revision.
  const live = join(stage, "live-project");
  cpSync(project, live, { recursive: true });
  mkdirSync(join(live, "dist/assets"), { recursive: true });
  writeFileSync(
    join(live, "dist/index.html"),
    '<!doctype html><html><head></head><body><div id="root"></div><script type="module" src="/assets/index.js"></script></body></html>',
  );
  const bundle = (text: string) =>
    writeFileSync(
      join(live, "dist/assets/index.js"),
      `document.getElementById('root').innerHTML='<main><h1>${text}</h1></main>'`,
    );
  bundle("Old content");
  const liveArchive = JSON.parse(
    execFileSync(binary, ["map", live, "--entry", "src/App.tsx"], {
      env: { ...process.env, HOME: join(stage, "live-home"), DUI_OFFLINE: "1" },
      encoding: "utf8",
    }),
  );
  const liveViewer = await startViewer([], "live-home", liveArchive.output);
  try {
    let api = liveViewer.url + "/api/source-model?";
    const pause = () => new Promise((resolve) => setTimeout(resolve, 100));
    const revisionAfter = async (last: number) => {
      for (let attempt = 0; attempt < 100; attempt++) {
        const b = (await (await fetch(api)).json()) as {
          revision: number;
          watch: { status: string };
        };
        if (b.watch.status === "ready" && b.revision > last) return b.revision;
        await pause();
      }
      throw Error("No live revision after " + last);
    };
    const execute = async (revision: number, state = "") => {
      const query = new URLSearchParams({
        execute: "1",
        component: "src/Orders.tsx#Orders",
        route: "/",
        width: "390",
        height: "844",
        revision: String(revision),
        state,
      });
      for (let attempt = 0; attempt < 100; attempt++) {
        const b = (await (await fetch(api + query)).json()) as {
          execution: {
            status: string;
            result: string;
            reason: string;
            origin: string;
            modelRevision: number;
            mocked: boolean;
            evidence?: { needsSession?: string[]; sessionStates?: string[] };
          };
          model?: { mockValues?: { expression: string; provenance: string }[] };
        };
        if (b.execution.status !== "pending") return b;
        await pause();
      }
      throw Error("No execution result at revision " + revision);
    };
    const first = await revisionAfter(-1);
    const invalid = await execute(first, "missing");
    assert.equal(invalid.execution.result, "static");
    assert.match(invalid.execution.reason, /invalid or missing selected state/);
    assert.equal(invalid.model, undefined);
    const old = await execute(first);
    assert.equal(old.execution.status, "executed");
    assert.equal(old.execution.origin, "run");
    assert.equal(old.execution.mocked, false);
    assert.match(JSON.stringify(old.model), /Old content/);
    const src = join(live, "src/Orders.tsx");
    writeFileSync(src, readFileSync(src, "utf8").replace("No orders yet", "New source"));
    const edited = await revisionAfter(first);
    const superseded = await execute(first);
    assert.equal(superseded.execution.status, "stale");
    assert.equal(superseded.execution.modelRevision, edited);
    assert.equal(superseded.model, undefined);
    const stale = await execute(edited);
    assert.equal(stale.execution.result, "static");
    assert.match(stale.execution.reason, /predate/);
    bundle("New output");
    const rebuilt = await revisionAfter(edited);
    const now = await execute(rebuilt);
    assert.equal(now.execution.status, "executed");
    assert.match(JSON.stringify(now.model), /New output/);
    assert.doesNotMatch(JSON.stringify(now.model), /Old content/);
    // A key that only the built file reads, and not the source of the project, gets no sample.
    const guarded = (heading: string) =>
      writeFileSync(
        join(live, "dist/assets/index.js"),
        `document.getElementById("root").innerHTML = localStorage.getItem("session")
        ? '<main data-dui-component="src/Orders.tsx#Orders">${heading}</main>'
        : '<form><h1>Sign in</h1><input type="password"><button>Sign in</button></form>'`,
      );
    guarded("Orders behind a login");
    const locked = await revisionAfter(rebuilt);
    const needed = await execute(locked);
    assert.equal(needed.execution.status, "execution-failed");
    assert.equal(needed.execution.result, "static");
    assert.match(needed.execution.reason, /needs a session: the app read storage\.session/);
    assert.deepEqual(needed.execution.evidence?.needsSession, ["storage.session"]);
    assert.equal(needed.execution.evidence?.sessionStates, undefined);
    assert.equal(needed.execution.mocked, false);
    assert.doesNotMatch(JSON.stringify(needed.model), /Orders behind a login|sample-1/);
    // Once the source reads the key too, a request that names no state gets the sample session.
    const ordersSource = readFileSync(src, "utf8");
    const readsKey = 'export const signedIn = () => localStorage.getItem("session") !== null;';
    writeFileSync(src, `${ordersSource}\n${readsKey}\n`);
    const readLine = ordersSource.split("\n").length + 1;
    const guardedSource = await revisionAfter(locked);
    guarded("Orders with a sample");
    const mocked = await execute(await revisionAfter(guardedSource));
    // Both fresh and disk-cached execution must retain mocked session provenance.
    const isSample = (shown: typeof mocked) => {
      assert.equal(shown.execution.status, "executed");
      assert.equal(shown.execution.mocked, true);
      assert.deepEqual(shown.execution.evidence?.sessionStates, ["default@session"]);
      assert.match(JSON.stringify(shown.model), /Orders with a sample/);
      const values = shown.model?.mockValues ?? [];
      assert.deepEqual(
        values.map((value) => value.expression),
        ["execution.storage.session"],
      );
      assert.match(values[0].provenance, /^mock: sample session, made by dui/);
      assert.ok(values[0].provenance.endsWith(`read at src/Orders.tsx:${readLine}`));
    };
    isSample(mocked);
    assert.equal(mocked.execution.origin, "run");
    const reopened = await startViewer([], "live-home", liveArchive.output);
    try {
      api = reopened.url + "/api/source-model?";
      const cached = await execute(await revisionAfter(-1));
      isSample(cached);
      assert.equal(cached.execution.origin, "cache");
    } finally {
      reopened.child.kill("SIGTERM");
    }
    assert.equal(existsSync(viewerChromeLog), false);
  } finally {
    liveViewer.child.kill("SIGTERM");
  }
  const disabledViewer = await startViewer(["--no-execute"], "viewer-no-execute-home");
  try {
    const component = encodeURIComponent("src/Orders.tsx#Orders");
    const body = (await (
      await fetch(
        `${disabledViewer.url}/api/source-model?execute=1&revision=0&component=${component}&route=${encodeURIComponent("/")}&width=390&height=844`,
        { cache: "no-store" },
      )
    ).json()) as { execution?: { status?: string; result?: string; reason?: string } };
    assert.equal(body.execution?.status, "disabled");
    assert.equal(body.execution?.result, "static");
    assert.equal(body.execution?.reason, "execution-disabled-by-no-execute");
  } finally {
    disabledViewer.child.kill("SIGTERM");
  }

  const dynamic = join(stage, "dynamic");
  mkdirSync(dynamic);
  writeFileSync(
    join(dynamic, "App.tsx"),
    [
      'import { Link, Route } from "react-router";',
      "export function App(){return <><Route path={runtimePath} element={<App/>}/><Link to={runtimeTarget}>Open</Link></>}",
    ].join("\n"),
  );
  const dynamicReport = JSON.parse(
    execFileSync(binary, ["map", dynamic], {
      encoding: "utf8",
      env: { ...process.env, HOME: join(stage, "dynamic-home"), PATH: "", DUI_CHROMIUM: "/absent" },
    }),
  );
  assert.equal(dynamicReport.screenDiscovery.resolvedRelations, 0);
  assert.equal(dynamicReport.screenDiscovery.unresolvedRelations.length, 1);
  const unresolvedRoute = dynamicReport.screenDiscovery.diagnostics.find(
    (d: { code: string }) => d.code === "unresolved-route",
  );
  assert.equal(unresolvedRoute.location.file, "App.tsx");
  assert.equal(unresolvedRoute.location.line, 2);
  // Regression for the Never rule: a default Next map neither resolves/starts `next dev` nor
  // launches Chromium, even when both executables are explicitly configured.
  const nextApp = join(stage, "next-app");
  mkdirSync(join(nextApp, "app", "pricing"), { recursive: true });
  mkdirSync(join(nextApp, "app", "orders", "[id]"), { recursive: true });
  writeFileSync(
    join(nextApp, "package.json"),
    JSON.stringify({ name: "next-app", private: true, dependencies: { next: "16.4.6" } }),
  );
  writeFileSync(join(nextApp, "app", "page.tsx"), "export default function Home(){return <main/>}");
  writeFileSync(
    join(nextApp, "app", "pricing", "page.tsx"),
    "export default function Pricing(){return <main/>}",
  );
  writeFileSync(
    join(nextApp, "app", "orders", "[id]", "page.tsx"),
    "export default function Order(){return <main/>}",
  );
  const fakebin = join(stage, "fakebin");
  mkdirSync(fakebin);
  const nextLog = join(stage, "next-launched.log");
  const chromeLog = join(stage, "chrome-launched.log");
  writeFileSync(
    join(fakebin, "next"),
    `#!/usr/bin/env node
require("node:fs").appendFileSync(process.env.DUI_FAKE_NEXT_LOG, process.argv.slice(2).join(" ") + "\n");
if (process.argv.includes("dev")) {
  require("node:http").createServer((_req, res) => res.end("<html><body>fake</body></html>"))
    .listen(Number(process.env.PORT), "127.0.0.1");
}
`,
  );
  writeFileSync(
    join(fakebin, "chrome"),
    `#!/bin/sh
echo called >> "$DUI_FAKE_CHROME_LOG"
exit 1
`,
  );
  chmodSync(join(fakebin, "next"), 0o755);
  chmodSync(join(fakebin, "chrome"), 0o755);
  const nextReport = JSON.parse(
    execFileSync(binary, ["map", nextApp], {
      encoding: "utf8",
      env: {
        ...process.env,
        HOME: join(stage, "next-home"),
        DUI_CHROMIUM: join(fakebin, "chrome"),
        DUI_NEXT_BIN: join(fakebin, "next"),
        DUI_FAKE_NEXT_LOG: nextLog,
        DUI_FAKE_CHROME_LOG: chromeLog,
      },
    }),
  ) as Report & { nextAppRoutes: unknown[] };
  assert.equal(nextReport.browser, null);
  assert.equal(nextReport.nextAppRoutes.length, 3);
  assert.ok(nextReport.cells.length >= 4, "static Next routes are planned");
  assert.ok(
    nextReport.cells.every(
      (c) => c.status === "unverified" && c.reason === "not-rendered" && !c.image,
    ),
    "Next cells are planned without evidence",
  );
  assert.equal(existsSync(nextLog), false, "default Next map must not invoke next");
  assert.equal(existsSync(chromeLog), false, "default Next map must not invoke Chromium");

  // A host command is the app's dev server. It is explicit capture infrastructure, not input to
  // the default lightweight map.
  const commandApp = join(stage, "command-app");
  mkdirSync(commandApp);
  const commandLog = join(stage, "command-started.log");
  writeFileSync(
    join(commandApp, "server.mjs"),
    `import fs from "node:fs";
fs.writeFileSync(process.env.DUI_COMMAND_LOG, "started");
`,
  );
  writeFileSync(
    join(commandApp, "dui.json"),
    JSON.stringify({
      host: "command",
      command: [process.execPath, "server.mjs"],
      env: { DUI_COMMAND_LOG: commandLog },
      path: "/",
      widths: [375],
    }),
  );
  const commandReport = JSON.parse(
    execFileSync(binary, ["map", commandApp], {
      encoding: "utf8",
      env: {
        ...process.env,
        HOME: join(stage, "command-home"),
        DUI_CHROMIUM: join(stage, "no-browser"),
      },
    }),
  ) as Report;
  assert.equal(commandReport.browser, null);
  assert.deepEqual(
    commandReport.cells.map((c) => [c.path, c.status, c.reason]),
    [["/", "unverified", "not-rendered"]],
  );
  assert.equal(
    existsSync(commandLog),
    false,
    "default command-host map must not start the command",
  );

  const filters = join(stage, "filters");
  mkdirSync(filters);
  writeFileSync(
    join(filters, "Links.tsx"),
    `import {Component} from "react";
class Menu extends Component { render(){return <nav><a href="#/one">{this.props.title}</a><a href="#/two">Two</a></nav>} }
export {Menu as Links};`,
  );
  const classEntry = `import * as UI from "react"; import {Links} from "./Links";
declare var Router;
export class Filter extends UI.Component {
  componentDidMount(){const routes=Router({'/one': selectOne, '/two': selectTwo}); routes.init('/one');}
  render(){let menu; if(this.props.enabled){menu=<Links title="One"/>;} return <main>{menu}</main>;}
}`;
  function extractFilters(source: string) {
    writeFileSync(join(filters, "App.tsx"), source);
    return JSON.parse(
      execFileSync(binary, ["map", filters, "--entry", "App.tsx"], {
        encoding: "utf8",
        env: {
          ...process.env,
          HOME: join(stage, "filter-home"),
          PATH: "",
          DUI_CHROMIUM: "/absent",
        },
      }),
    ).screenDiscovery;
  }
  assert.equal(extractFilters(classEntry).declared, 2);
  assert.equal(extractFilters(classEntry).resolvedRelations, 4);
  for (const source of [
    classEntry.replace("declare var Router;", "function Router(x){return x}"),
    classEntry.replace("routes.init('/one');", ""),
    classEntry.replace("'/two': selectTwo", "'/unknown': selectTwo"),
    classEntry.replace("return <main>{menu}", "menu = null; return <main>{menu}"),
  ]) {
    assert.equal(extractFilters(source).resolvedRelations, 0);
  }
  const built = await map([site, "--build-dir", site], "home-build");
  check("--build-dir", built.report);
  const audit = JSON.parse(
    execFileSync(binary, ["audit", built.report.output], {
      encoding: "utf8",
      env: { ...process.env, HOME: join(stage, "home-build") },
    }),
  ) as {
    meetsGoal: boolean;
    summary: {
      plannedCells: number;
      capturedCells: number;
      capturedRenderableCells: number;
      notCapturedCells: number;
      unverifiedCells: number;
    };
    gaps: unknown[];
    notCaptured: { status: string; reason: string }[];
  };
  assert.equal(audit.meetsGoal, false);
  assert.equal(audit.summary.plannedCells, built.report.cells.length);
  assert.equal(audit.summary.capturedCells, 0);
  assert.equal(audit.summary.capturedRenderableCells, 0);
  assert.equal(audit.summary.notCapturedCells, built.report.cells.length);
  assert.equal(audit.summary.unverifiedCells, 0);
  assert.equal(audit.gaps.length, 0);
  assert.equal(audit.notCaptured.length, built.report.cells.length);
  assert.ok(
    audit.notCaptured.every((c) => c.status === "not-captured" && c.reason === "not-rendered"),
  );
  const again = await map([site, "--build-dir", site], "home-build");
  check("--build-dir again", again.report);

  await new Promise<void>((done) => server.listen(0, "127.0.0.1", done));
  const port = (server.address() as { port: number }).port;
  const url = await map([stage, "--url", `http://127.0.0.1:${port}/`], "home-url");
  check("--url", url.report);

  // Unsupported Rust surfaces must exit 4 with an accurate diagnostic before JS host discovery,
  // without requiring Node or package.json (#431).
  for (const [rel, expectedSurface] of [
    ["fixtures/gpui-kit", "gpui-desktop"],
    ["apps/desktop", "rust"],
  ] as const) {
    const res = spawnSync(binary, ["map", join(root, rel)], {
      encoding: "utf8",
      env: { ...process.env, HOME: join(stage, "rust-home"), PATH: "", DUI_CHROMIUM: "/absent" },
    });
    assert.equal(
      res.status,
      4,
      `expected unsupported Rust surface ${rel} to exit 4, got ${res.status}: ${res.stderr}\n${res.stdout}`,
    );
    const payload = JSON.parse(res.stdout) as {
      status: string;
      surface: string;
      manifest?: string;
      reason: string;
    };
    assert.equal(payload.status, "unsupported");
    assert.equal(payload.surface, expectedSurface);
    assert.equal(payload.manifest, "Cargo.toml");
    assert.doesNotMatch(payload.reason, /package\.json/);
    assert.match(payload.reason, /Cargo\.toml|Rust/);
  }

  // Supported web projects with a sibling Cargo.toml must still map via the web pipeline (#431).
  const hybridStatic = join(stage, "hybrid-rust-static");
  mkdirSync(hybridStatic);
  writeFileSync(
    join(hybridStatic, "Cargo.toml"),
    '[package]\nname = "hybrid-static"\nversion = "0.1.0"\n',
  );
  writeFileSync(
    join(hybridStatic, "index.html"),
    "<!doctype html><html><body><h1>Web</h1></body></html>",
  );
  const hybridReport = JSON.parse(
    execFileSync(binary, ["map", hybridStatic], {
      encoding: "utf8",
      env: { ...process.env, HOME: join(stage, "hybrid-home"), PATH: "", DUI_CHROMIUM: "/absent" },
    }),
  ) as { screenDiscovery?: { kind?: string } };
  assert.equal(hybridReport.screenDiscovery?.kind, "html-source");

  // Declared non-conventional TSX entry resolution (#435): bare `dui map` matches explicit
  // `--entry js/app.tsx` byte-for-byte without Vite, Node, or Chromium.
  const declaredFixture = join(root, "fixtures/declared-entry");
  const declaredBare = JSON.parse(
    execFileSync(binary, ["map", declaredFixture], {
      encoding: "utf8",
      env: {
        ...process.env,
        HOME: join(stage, "declared-bare"),
        PATH: "",
        DUI_CHROMIUM: "/absent",
      },
    }),
  ) as Report & {
    sourceEntry: string;
    screenDiscovery: { kind: string; declared: number; resolvedRelations: number };
  };
  const declaredExplicit = JSON.parse(
    execFileSync(binary, ["map", declaredFixture, "--entry", "js/app.tsx"], {
      encoding: "utf8",
      env: {
        ...process.env,
        HOME: join(stage, "declared-explicit"),
        PATH: "",
        DUI_CHROMIUM: "/absent",
      },
    }),
  ) as Report & { sourceEntry: string };
  assert.equal(declaredBare.browser, null);
  assert.equal(declaredBare.sourceEntry, "js/app.tsx");
  assert.equal(declaredExplicit.sourceEntry, "js/app.tsx");
  assert.equal(declaredBare.screenDiscovery.kind, "tsx-source");
  assert.equal(declaredBare.screenDiscovery.declared, 3);
  assert.equal(declaredBare.screenDiscovery.resolvedRelations, 9);
  const declaredBareModel = readFileSync(join(declaredBare.output, "source-model.json"), "utf8");
  const declaredExplicitModel = readFileSync(
    join(declaredExplicit.output, "source-model.json"),
    "utf8",
  );
  assert.equal(declaredBareModel, declaredExplicitModel);
  const declaredBareGraph = readFileSync(join(declaredBare.output, "graph.json"), "utf8");
  const declaredExplicitGraph = readFileSync(join(declaredExplicit.output, "graph.json"), "utf8");
  assert.equal(declaredBareGraph, declaredExplicitGraph);
  const declaredEdges = (
    JSON.parse(declaredBareGraph) as { edges: { source: string; target: string }[] }
  ).edges;
  assert.equal(
    declaredEdges.filter((edge) => edge.source !== edge.target).length,
    6,
    "expected six directed cross-screen transitions",
  );

  // Bootstrap-only discovery when package.json has no bundler build script (#435).
  const bootstrapOnly = join(stage, "declared-bootstrap-only");
  cpSync(declaredFixture, bootstrapOnly, { recursive: true });
  rmSync(join(bootstrapOnly, "package.json"));
  rmSync(join(bootstrapOnly, "package-lock.json"));
  const bootstrapReport = JSON.parse(
    execFileSync(binary, ["map", bootstrapOnly], {
      encoding: "utf8",
      env: {
        ...process.env,
        HOME: join(stage, "bootstrap-only-home"),
        PATH: "",
        DUI_CHROMIUM: "/absent",
      },
    }),
  ) as Report & { sourceEntry: string };
  assert.equal(bootstrapReport.sourceEntry, "js/app.tsx");
  assert.equal(
    readFileSync(join(bootstrapReport.output, "source-model.json"), "utf8"),
    declaredExplicitModel,
  );

  // Ambiguous bootstrap entries must fail with an actionable `--entry` diagnostic before falling
  // back to `index.html` or requiring Vite (#435).
  const ambiguousApp = join(stage, "declared-ambiguous");
  cpSync(bootstrapOnly, ambiguousApp, { recursive: true });
  writeFileSync(
    join(ambiguousApp, "js/admin.tsx"),
    'import { createRoot } from "react-dom/client";\nexport function Admin(){return <main/>;}\ncreateRoot(document.body).render(<Admin/>);\n',
  );
  const ambiguousRes = spawnSync(binary, ["map", ambiguousApp], {
    encoding: "utf8",
    env: {
      ...process.env,
      HOME: join(stage, "ambiguous-home"),
      PATH: "",
      DUI_CHROMIUM: "/absent",
    },
  });
  assert.equal(ambiguousRes.status, 2, `${ambiguousRes.stderr}\n${ambiguousRes.stdout}`);
  const ambiguousBody = JSON.parse(ambiguousRes.stdout) as {
    status: string;
    reason: string;
    candidates?: string[];
  };
  assert.equal(ambiguousBody.status, "error");
  assert.deepEqual(ambiguousBody.candidates, ["js/admin.tsx", "js/app.tsx"]);
  assert.match(ambiguousBody.reason, /--entry/);
  assert.match(ambiguousBody.reason, /js\/admin\.tsx/);
  assert.match(ambiguousBody.reason, /js\/app\.tsx/);

  // Negative control: unrelated TSX files without metadata or mount bootstrap must not hijack a
  // static HTML project (#435).
  const htmlWithUnrelatedTsx = join(stage, "html-unrelated-tsx");
  mkdirSync(join(htmlWithUnrelatedTsx, "docs"), { recursive: true });
  mkdirSync(join(htmlWithUnrelatedTsx, "js"), { recursive: true });
  writeFileSync(
    join(htmlWithUnrelatedTsx, "index.html"),
    "<!doctype html><html><body><h1>Static Docs</h1></body></html>",
  );
  writeFileSync(
    join(htmlWithUnrelatedTsx, "docs/Snippet.tsx"),
    "export function Snippet(){return <p>Unrelated</p>;}",
  );
  writeFileSync(
    join(htmlWithUnrelatedTsx, "js/app.test.tsx"),
    'import { createRoot } from "react-dom/client";\ncreateRoot(document.body).render(<div/>);\n',
  );
  const unrelatedReport = JSON.parse(
    execFileSync(binary, ["map", htmlWithUnrelatedTsx], {
      encoding: "utf8",
      env: {
        ...process.env,
        HOME: join(stage, "unrelated-tsx-home"),
        PATH: "",
        DUI_CHROMIUM: "/absent",
      },
    }),
  ) as { sourceEntry?: string; screenDiscovery?: { kind?: string } };
  assert.equal(unrelatedReport.screenDiscovery?.kind, "html-source");
  assert.equal(unrelatedReport.sourceEntry, "index.html");

  // Electron apps with static renderer roots map both pages and reciprocal links via the
  // browserless HTML path without requiring Chromium, while keeping `--capture` opt-in (#433).
  const electronApp = join(stage, "electron-static");
  mkdirSync(join(electronApp, "out", "renderer"), { recursive: true });
  writeFileSync(
    join(electronApp, "out", "renderer", "index.html"),
    `<!doctype html><html lang="en"><head><meta charset="utf-8"><title>Electron Desktop</title></head><body>
<h1>Workspace Studio</h1>
<p id="version">loading...</p>
<nav><a href="/preferences.html">Preferences</a></nav>
<script>window.electronAPI.getAppVersion().then((v) => { document.getElementById("version").textContent = "Electron " + v; });</script>
</body></html>`,
  );
  writeFileSync(
    join(electronApp, "out", "renderer", "preferences.html"),
    `<!doctype html><html lang="en"><head><meta charset="utf-8"><title>Preferences</title></head><body>
<h1>Desktop Preferences</h1>
<a href="/">Back to Workspace</a>
</body></html>`,
  );
  writeFileSync(
    join(electronApp, "dui.json"),
    JSON.stringify({
      host: "electron",
      rendererRoot: "out/renderer",
      widths: [1024, 1440],
      routeSelector: "a[href]",
      ipcMocks: { getAppVersion: "45.0.0" },
    }),
  );
  const electronMapped = await map([electronApp], "home-electron");
  assert.equal(electronMapped.report.browser, null);
  assert.deepEqual(electronMapped.report.discoveredRoutes, ["/preferences.html"]);
  assert.equal(electronMapped.report.coverage.planned, 4);
  assert.equal(electronMapped.report.coverage.captured, 0);
  assert.ok(
    electronMapped.report.cells.every(
      (c) => c.status === "unverified" && c.reason === "not-rendered" && !c.image,
    ),
  );
  assert.ok(
    electronMapped.report.screenDiscovery.limitations?.some((l) =>
      /Electron main process/i.test(l),
    ),
  );
  const electronGraph = JSON.parse(
    readFileSync(join(electronMapped.report.output, "graph.json"), "utf8"),
  ) as {
    sourceModel?: string;
    nodes: { id: string; kind: string }[];
    edges: { source: string; target: string; kind: string }[];
  };
  assert.equal(electronGraph.sourceModel, "source-model.json");
  assert.deepEqual(
    electronGraph.nodes
      .filter((n) => n.kind === "screen")
      .map((n) => n.id)
      .sort(),
    ["route:/", "route:/preferences.html"],
  );
  assert.deepEqual(
    electronGraph.edges
      .filter((e) => e.kind === "linksTo")
      .map((e) => [e.source, e.target])
      .sort(),
    [
      ["route:/", "route:/preferences.html"],
      ["route:/preferences.html", "route:/"],
    ],
  );
  const electronCaptureMissing = spawnSync(binary, ["map", electronApp, "--capture"], {
    encoding: "utf8",
    env: {
      ...process.env,
      HOME: join(stage, "home-electron"),
      DUI_CHROMIUM: join(stage, "no-browser"),
    },
  });
  assert.equal(electronCaptureMissing.status, 5, electronCaptureMissing.stderr);
  const electronCaptureReply = JSON.parse(electronCaptureMissing.stdout) as {
    status: string;
    surface: string;
    reason: string;
  };
  assert.equal(electronCaptureReply.status, "unrenderable");
  assert.equal(electronCaptureReply.surface, "electron-desktop");
  assert.equal(electronCaptureReply.reason, "no-browser");

  console.log(
    JSON.stringify({ ok: true, buildDirMs: built.ms, buildDirAgainMs: again.ms, urlMs: url.ms }),
  );
} finally {
  server.close();
  rmSync(stage, { recursive: true, force: true });
}
