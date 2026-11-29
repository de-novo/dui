import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { Ajv2020 } from "ajv/dist/2020.js";

const repoRoot = process.cwd();
const duiBin = path.join(repoRoot, "target", "debug", "dui");
assert.ok(fs.existsSync(duiBin), `missing built dui binary at ${duiBin}`);

interface RenderNode {
  id: string;
  tag: string;
  text: string;
}

interface ReportCell {
  path: string;
  width: number;
  status: string;
  image?: string;
  observation?: {
    text?: string;
    renderTree?: RenderNode[];
  };
}

interface RunReport {
  coverage: { verified: number; renderable: number };
  cells: ReportCell[];
}

interface DiffReport {
  summary: { changed: number };
  screens: Array<{
    path: string;
    cells: Array<{
      renderDiff?: {
        textChanged: number;
        changes: Array<{
          kind: string;
          tag: string;
          beforeText?: string;
          afterText?: string;
        }>;
      };
    }>;
  }>;
}

function runDui(args: string[], envOverrides: Record<string, string>): unknown {
  const stdout = execFileSync(duiBin, args, {
    encoding: "utf8",
    env: { ...process.env, ...envOverrides },
  });
  return JSON.parse(stdout) as unknown;
}

// A missing environment captures nothing, so dui exits 5 with the unrenderable reply.
function runDuiMissingEnv(args: string[], envOverrides: Record<string, string>): unknown {
  const result = spawnSync(duiBin, args, {
    encoding: "utf8",
    env: { ...process.env, ...envOverrides },
  });
  assert.equal(result.status, 5, result.stderr);
  return JSON.parse(result.stdout) as unknown;
}

const tmp = fs.mkdtempSync(path.join(os.tmpdir(), "dui-electron-"));
const duiHome = path.join(tmp, ".dui-home");

try {
  const appDir = path.join(tmp, "desktop-app");
  const rendererDir = path.join(appDir, "out", "renderer");
  fs.mkdirSync(rendererDir, { recursive: true });

  const renderIndexHtml = (title: string): string => `<!doctype html>
<html lang="en">
  <head><meta charset="utf-8" /><title>Electron Desktop</title></head>
  <body style="font-family:sans-serif;padding:24px">
    <h1>${title}</h1>
    <p id="version">loading...</p>
    <nav><a href="/preferences.html">Preferences</a></nav>
    <script>
      window.electronAPI.getAppVersion().then((v) => {
        document.getElementById("version").textContent = "Electron " + v;
      });
    </script>
  </body>
</html>`;

  fs.writeFileSync(path.join(rendererDir, "index.html"), renderIndexHtml("Workspace Studio"));
  fs.writeFileSync(
    path.join(rendererDir, "preferences.html"),
    `<!doctype html>
<html lang="en">
  <head><meta charset="utf-8" /><title>Preferences</title></head>
  <body style="font-family:sans-serif;padding:24px">
    <h1>Desktop Preferences</h1>
    <a href="/">Back to Workspace</a>
  </body>
</html>`,
  );

  const manifest = path.join(appDir, "dui.json");
  fs.writeFileSync(
    manifest,
    JSON.stringify({
      host: "electron",
      rendererRoot: "out/renderer",
      widths: [1024, 1440],
      routeSelector: "a[href]",
      ipcMocks: {
        getAppVersion: "45.0.0",
      },
    }),
  );

  // 0. Default `dui map` uses browserless HTML discovery for static renderer roots without
  //    requiring Chromium or Electron, while preserving opt-in `--capture` (#433).
  const browserlessHome = path.join(tmp, ".dui-home-browserless");
  const spyLog = path.join(tmp, "spy-launched.log");
  const spyBin = path.join(tmp, "spy-bin");
  fs.writeFileSync(
    spyBin,
    `#!/bin/sh
echo "called: $*" >> ${JSON.stringify(spyLog)}
exit 1
`,
    { mode: 0o755 },
  );

  const mapAbsent = spawnSync(duiBin, ["map", appDir], {
    encoding: "utf8",
    env: {
      ...process.env,
      HOME: browserlessHome,
      DUI_CHROMIUM: "/nonexistent/chromium",
      DUI_ELECTRON: "/nonexistent/electron",
    },
  });
  assert.equal(
    mapAbsent.status,
    0,
    `expected browserless dui map to exit 0 without Chromium, got ${mapAbsent.status}: ${mapAbsent.stderr}\n${mapAbsent.stdout}`,
  );
  assert.match(mapAbsent.stderr, /2 screens, 4 planned without a browser/);
  const mapReport = JSON.parse(mapAbsent.stdout) as {
    output: string;
    surface: string;
    browser: unknown;
    sourceModel: string;
    sourceEntry: string;
    discoveredRoutes: string[];
    coverage: {
      planned: number;
      captured: number;
      verified: number;
      capturedRenderable: number;
      renderable: number;
      attempted: number;
      unrenderable: number;
    };
    cells: Array<{ path: string; width: number; status: string; reason?: string; image?: string }>;
    screenDiscovery: {
      kind: string;
      declared: number;
      resolvedRelations: number;
      unresolvedRelations: unknown[];
      limitations: string[];
    };
  };
  assert.equal(mapReport.surface, "electron-desktop");
  assert.equal(mapReport.browser, null);
  assert.equal(mapReport.sourceModel, "source-model.json");
  assert.equal(mapReport.sourceEntry, "out/renderer/index.html");
  assert.deepEqual(mapReport.discoveredRoutes, ["/preferences.html"]);
  assert.equal(mapReport.coverage.planned, 4);
  assert.equal(mapReport.coverage.captured, 0);
  assert.equal(mapReport.coverage.verified, 0);
  assert.equal(mapReport.coverage.capturedRenderable, 0);
  assert.equal(mapReport.coverage.renderable, 4);
  assert.equal(mapReport.coverage.attempted, 0);
  assert.equal(mapReport.coverage.unrenderable, 0);
  assert.equal(mapReport.cells.length, 4);
  assert.ok(
    mapReport.cells.every(
      (cell) => cell.status === "unverified" && cell.reason === "not-rendered" && !cell.image,
    ),
    "browserless Electron cells must stay planned/not-rendered without capture evidence",
  );
  assert.deepEqual([...new Set(mapReport.cells.map((cell) => cell.path))].sort(), [
    "/",
    "/preferences.html",
  ]);
  assert.equal(mapReport.screenDiscovery.kind, "html-source");
  assert.equal(mapReport.screenDiscovery.declared, 2);
  assert.equal(mapReport.screenDiscovery.resolvedRelations, 2);
  assert.equal(mapReport.screenDiscovery.unresolvedRelations.length, 0);
  assert.ok(
    mapReport.screenDiscovery.limitations.some((line) => /Electron main process/i.test(line)),
    `expected Electron runtime limitation: ${JSON.stringify(mapReport.screenDiscovery.limitations)}`,
  );
  assert.ok(
    mapReport.screenDiscovery.limitations.some((line) => /window\.electronAPI/.test(line)),
    `expected IPC mock runtime limitation: ${JSON.stringify(mapReport.screenDiscovery.limitations)}`,
  );
  assert.ok(
    mapReport.screenDiscovery.limitations.some((line) => /script-only/i.test(line)),
    `expected script-only limitation: ${JSON.stringify(mapReport.screenDiscovery.limitations)}`,
  );

  const mapGraph = JSON.parse(
    fs.readFileSync(path.join(mapReport.output, "graph.json"), "utf8"),
  ) as {
    sourceModel?: string;
    screenDiscovery?: { kind: string; limitations: string[] };
    nodes: Array<{
      id: string;
      kind: string;
      component?: string;
      location?: { file: string };
    }>;
    edges: Array<{ source: string; target: string; kind: string }>;
  };
  assert.equal(mapGraph.sourceModel, "source-model.json");
  assert.equal(mapGraph.screenDiscovery?.kind, "html-source");
  assert.ok(Array.isArray(mapGraph.screenDiscovery?.limitations));
  const mapScreens = mapGraph.nodes.filter((node) => node.kind === "screen");
  assert.deepEqual(
    mapScreens.map((node) => [node.id, node.component, node.location?.file]).sort(),
    [
      ["route:/", "out/renderer/index.html#document", "out/renderer/index.html"],
      [
        "route:/preferences.html",
        "out/renderer/preferences.html#document",
        "out/renderer/preferences.html",
      ],
    ],
  );
  const reciprocalLinks = mapGraph.edges
    .filter((edge) => edge.kind === "linksTo")
    .map((edge) => [edge.source, edge.target])
    .sort();
  assert.deepEqual(reciprocalLinks, [
    ["route:/", "route:/preferences.html"],
    ["route:/preferences.html", "route:/"],
  ]);

  // Validate schema-v1 source-model.json and ensure runtime IPC values were not invented.
  const ajv = new Ajv2020({ allErrors: true, strict: true, strictRequired: false });
  const validateSchema = ajv.compile(
    JSON.parse(
      fs.readFileSync(path.join(repoRoot, "schemas", "source-model.v1.schema.json"), "utf8"),
    ) as object,
  );
  const modelText = fs.readFileSync(path.join(mapReport.output, "source-model.json"), "utf8");
  const modelJson = JSON.parse(modelText) as unknown;
  assert.ok(
    validateSchema(modelJson),
    `invalid Electron source-model.json: ${ajv.errorsText(validateSchema.errors)}`,
  );
  assert.equal(
    modelText.includes("Electron 45.0.0"),
    false,
    "browserless map must not invent IPC-populated runtime text",
  );

  // `dui audit` reports the planned Electron cells honestly as not-captured with zero gaps.
  const mapAudit = runDui(["audit", mapReport.output], {
    HOME: browserlessHome,
    DUI_CHROMIUM: "/nonexistent/chromium",
  }) as {
    meetsGoal: boolean;
    summary: {
      plannedCells: number;
      capturedCells: number;
      capturedRenderableCells: number;
      notCapturedCells: number;
      unverifiedCells: number;
    };
    gaps: unknown[];
  };
  assert.equal(mapAudit.meetsGoal, false);
  assert.equal(mapAudit.summary.plannedCells, 4);
  assert.equal(mapAudit.summary.capturedCells, 0);
  assert.equal(mapAudit.summary.capturedRenderableCells, 0);
  assert.equal(mapAudit.summary.notCapturedCells, 4);
  assert.equal(mapAudit.summary.unverifiedCells, 0);
  assert.equal(mapAudit.gaps.length, 0);

  // Spy executables configured as DUI_CHROMIUM/DUI_ELECTRON must never be invoked by `dui map`.
  const mapSpy = spawnSync(duiBin, ["map", appDir], {
    encoding: "utf8",
    env: {
      ...process.env,
      HOME: browserlessHome,
      DUI_CHROMIUM: spyBin,
      DUI_ELECTRON: spyBin,
    },
  });
  assert.equal(mapSpy.status, 0, mapSpy.stderr);
  assert.equal(
    fs.existsSync(spyLog),
    false,
    "default Electron map must not invoke Chromium/Electron",
  );

  // Explicit opt-in `--capture` with absent Chromium still exits 5 with `no-browser`.
  const captureMissingBrowser = runDuiMissingEnv(["map", appDir, "--capture"], {
    HOME: browserlessHome,
    DUI_CHROMIUM: "/nonexistent/chromium",
  }) as { status: string; surface: string; reason: string };
  assert.equal(captureMissingBrowser.status, "unrenderable");
  assert.equal(captureMissingBrowser.surface, "electron-desktop");
  assert.equal(captureMissingBrowser.reason, "no-browser");

  // Negative controls: script-only links stay undiscovered, broken links stay unresolved,
  // and rendererCommand is never executed on default `dui map`.
  const negApp = path.join(tmp, "electron-negative");
  const negRenderer = path.join(negApp, "out", "renderer");
  fs.mkdirSync(negRenderer, { recursive: true });
  fs.writeFileSync(
    path.join(negRenderer, "index.html"),
    `<!doctype html><html lang="en"><head><title>Neg</title></head><body>
      <a href="/preferences.html">Prefs</a>
      <a href="/missing.html">Broken</a>
      <script>
        const a = document.createElement("a");
        a.href = "/script-only.html";
        document.body.append(a);
      </script>
    </body></html>`,
  );
  fs.writeFileSync(
    path.join(negRenderer, "preferences.html"),
    `<!doctype html><html lang="en"><head><title>Prefs</title></head><body><a href="/">Home</a></body></html>`,
  );
  fs.writeFileSync(
    path.join(negRenderer, "script-only.html"),
    `<!doctype html><html lang="en"><head><title>Script Only</title></head><body><h1>Hidden</h1></body></html>`,
  );
  fs.writeFileSync(
    path.join(negApp, "dui.json"),
    JSON.stringify({ host: "electron", rendererRoot: "out/renderer", widths: [1024] }),
  );
  const negReport = runDui(["map", negApp], {
    HOME: browserlessHome,
    DUI_CHROMIUM: "/nonexistent/chromium",
  }) as {
    discoveredRoutes: string[];
    screenDiscovery: {
      declared: number;
      resolvedRelations: number;
      unresolvedRelations: unknown[];
    };
  };
  assert.deepEqual(negReport.discoveredRoutes, ["/preferences.html"]);
  assert.equal(negReport.screenDiscovery.declared, 2);
  assert.equal(negReport.screenDiscovery.resolvedRelations, 2);
  assert.equal(negReport.screenDiscovery.unresolvedRelations.length, 1);

  const cmdApp = path.join(tmp, "electron-command");
  fs.mkdirSync(cmdApp, { recursive: true });
  const cmdMarker = path.join(tmp, "electron-command-ran.log");
  fs.writeFileSync(
    path.join(cmdApp, "dui.json"),
    JSON.stringify({
      host: "electron",
      rendererCommand: [
        process.execPath,
        "-e",
        `require("node:fs").writeFileSync(${JSON.stringify(cmdMarker)}, "ran")`,
      ],
      widths: [1024],
    }),
  );
  const cmdReport = runDui(["map", cmdApp], {
    HOME: browserlessHome,
    DUI_CHROMIUM: "/nonexistent/chromium",
  }) as {
    surface: string;
    screenDiscovery: { limitations: string[] };
  };
  assert.equal(cmdReport.surface, "electron-desktop");
  assert.equal(
    fs.existsSync(cmdMarker),
    false,
    "default Electron map must not start rendererCommand",
  );
  assert.ok(
    cmdReport.screenDiscovery.limitations.some((line) => /renderer command/i.test(line)),
    `expected rendererCommand limitation: ${JSON.stringify(cmdReport.screenDiscovery.limitations)}`,
  );

  // 1. Capture Electron renderer with injected window.electronAPI preload mocks
  const out1 = path.join(tmp, "out-1");
  runDui(["run", appDir, manifest, out1], { HOME: duiHome });
  const report1 = JSON.parse(fs.readFileSync(path.join(out1, "report.json"), "utf8")) as RunReport;
  assert.equal(
    report1.coverage.verified,
    4,
    `expected 4 verified Electron cells, got ${report1.coverage.verified}`,
  );
  const homeCell = report1.cells.find((c) => c.path === "/" && c.width === 1024);
  assert.ok(
    homeCell?.observation?.text?.includes("Electron 45.0.0"),
    `expected injected electronAPI.getAppVersion() result: ${homeCell?.observation?.text}`,
  );
  assert.ok((homeCell?.observation?.renderTree?.length ?? 0) >= 2, "expected renderTree");

  // 2. Edit renderer HTML -> cache invalidates -> renderDiff detects h1 change
  fs.writeFileSync(path.join(rendererDir, "index.html"), renderIndexHtml("Workspace Studio v2"));
  const out2 = path.join(tmp, "out-2");
  runDui(["run", appDir, manifest, out2], { HOME: duiHome });
  const diff = runDui(["diff", out1, out2], { HOME: duiHome }) as DiffReport;
  assert.ok(diff.summary.changed >= 2, `expected >=2 changed Electron cells`);
  const homeDiff = diff.screens.find((s) => s.path === "/")?.cells.find((c) => c.renderDiff);
  assert.ok(homeDiff?.renderDiff, "expected element-level renderDiff on Electron / screen");
  assert.ok(
    homeDiff.renderDiff.changes.some(
      (ch) =>
        ch.tag === "h1" &&
        ch.beforeText === "Workspace Studio" &&
        ch.afterText === "Workspace Studio v2",
    ),
    `expected h1 text change: ${JSON.stringify(homeDiff.renderDiff)}`,
  );

  // 3. Binary mode without Electron binary honestly reports unrenderable (no-electron-binary)
  const binManifest = path.join(appDir, "dui-bin.json");
  fs.writeFileSync(
    binManifest,
    JSON.stringify({
      host: "electron",
      mode: "binary",
      widths: [1024],
    }),
  );
  const missingReply = runDuiMissingEnv(
    ["run", appDir, binManifest, path.join(tmp, "out-missing")],
    {
      HOME: duiHome,
      DUI_ELECTRON: "/nonexistent/electron",
    },
  ) as { status: string; surface: string; reason: string };
  assert.equal(missingReply.status, "unrenderable");
  assert.equal(missingReply.surface, "electron-desktop");
  assert.equal(missingReply.reason, "no-electron-binary");

  console.log(
    JSON.stringify({
      status: "ok",
      browserlessScreens: mapScreens.length,
      browserlessReciprocalLinks: reciprocalLinks.length,
      browserlessPlannedCells: mapReport.coverage.planned,
      captureMissingBrowserReason: captureMissingBrowser.reason,
      verifiedCells: report1.coverage.verified,
      preloadResolved: true,
      diffChangedCells: diff.summary.changed,
      missingBinaryReason: missingReply.reason,
    }),
  );
} finally {
  fs.rmSync(tmp, { recursive: true, force: true });
}
