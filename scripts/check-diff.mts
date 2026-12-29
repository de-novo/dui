// Verify capture diff (#11):
// 1. Two captures of the same commit produce an empty diff (CLI and MCP agree identically).
// 2. Changing one component shows only dependent cells with changed source files and a pixel-diff overlay.
// 3. Unrenderable / unverified cells show a status change and no pixel diff.
// 4. `dui open --no-open` serves the exact same changed cells and overlay as CLI/MCP.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import {
  cpSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  realpathSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { basename, join, resolve } from "node:path";
import { startDuiOpen } from "./dui-open.mts";

type DiffCell = {
  kind: "added" | "removed" | "changed";
  path: string;
  state: string;
  width: number;
  changedFiles: string[];
  statusChange?: { from: string; to: string; fromReason?: string; toReason?: string };
  pixelDiff?: {
    diffPixels: number;
    totalPixels: number;
    diffRatio: number;
    width: number;
    height: number;
    changedBounds?: { x: number; y: number; width: number; height: number };
    overlayImage?: string;
  };
};

type DiffReport = {
  summary: {
    totalChanged: number;
    added: number;
    removed: number;
    changed: number;
    unchanged: number;
    screensAffected: number;
  };
  screens: { path: string; cells: DiffCell[] }[];
};

const root = resolve(import.meta.dirname, "..");
const template = join(root, "fixtures/toggle");
const binary = resolve(process.argv[2] ?? join(root, "target/debug/dui"));
const stage = mkdtempSync(join(tmpdir(), "dui-diff-check-"));

function runKey(dir: string): string {
  return createHash("sha256").update(realpathSync(dir)).digest("hex");
}

function runDui(args: string[], envExtra: Record<string, string>) {
  const res = spawnSync(binary, args, {
    env: { ...process.env, ...envExtra },
    encoding: "utf8",
  });
  assert(res.stdout.trim().length > 0, `empty stdout for ${args.join(" ")}: ${res.stderr}`);
  return { status: res.status ?? 1, body: JSON.parse(res.stdout) };
}

function callMcpDiff(
  before: string,
  after: string,
  envExtra: Record<string, string>,
  overlayDir?: string,
): DiffReport {
  const payload =
    JSON.stringify({
      jsonrpc: "2.0",
      id: 1,
      method: "tools/call",
      params: {
        name: "diff",
        arguments: overlayDir ? { before, after, overlayDir } : { before, after },
      },
    }) + "\n";
  const res = spawnSync(binary, ["mcp"], {
    input: payload,
    env: { ...process.env, ...envExtra },
    encoding: "utf8",
  });
  assert.equal(res.status, 0, `mcp exited ${res.status}: ${res.stderr}`);
  const rpc = JSON.parse(res.stdout.trim()) as {
    result: { isError: boolean; content: { text: string }[] };
  };
  assert.equal(rpc.result.isError, false);
  return JSON.parse(rpc.result.content[0]!.text) as DiffReport;
}

try {
  const home = join(stage, "home");
  const baseEnv = { HOME: home };
  const appDir = join(stage, "multi");
  cpSync(template, appDir, {
    recursive: true,
    filter: (p) => !["node_modules", "dist"].includes(basename(p)),
  });
  symlinkSync(join(template, "node_modules"), join(appDir, "node_modules"), "dir");

  writeFileSync(
    join(appDir, "SharedBadge.tsx"),
    'export function SharedBadge() { return <span data-testid="badge">v1</span>; }\n',
  );
  writeFileSync(
    join(appDir, "Catalog.tsx"),
    [
      'import { SharedBadge } from "./SharedBadge";',
      'export function Catalog() { return <main data-testid="catalog" style={{ padding: "24px", fontFamily: "sans-serif" }}><h1>Catalog</h1><SharedBadge /></main>; }',
      "",
    ].join("\n"),
  );
  writeFileSync(
    join(appDir, "Settings.tsx"),
    [
      'import { SharedBadge } from "./SharedBadge";',
      'export function Settings() { return <main data-testid="settings" style={{ padding: "24px", fontFamily: "sans-serif" }}><h1>Settings</h1><SharedBadge /></main>; }',
      "",
    ].join("\n"),
  );
  writeFileSync(
    join(appDir, "main.tsx"),
    [
      'import { createRoot } from "react-dom/client";',
      'import { Catalog } from "./Catalog";',
      'import { Settings } from "./Settings";',
      "function App() {",
      '  return window.location.pathname === "/settings" ? <Settings /> : <Catalog />;',
      "}",
      'createRoot(document.getElementById("app")!).render(<App />);',
      "",
    ].join("\n"),
  );
  writeFileSync(
    join(appDir, "dui.json"),
    JSON.stringify(
      {
        tsconfig: "tsconfig.json",
        path: "/catalog",
        sourceFile: "Catalog.tsx",
        widths: [375],
        readySelector: "[data-testid=catalog]",
        scenarios: [
          {
            path: "/settings",
            sourceFile: "Settings.tsx",
            readySelector: "[data-testid=settings]",
          },
        ],
      },
      null,
      2,
    ),
  );

  // Capture 1 & 2 on the exact same commit.
  const run1 = runDui(["run", appDir, join(appDir, "dui.json")], baseEnv);
  assert.equal(run1.status, 0);
  const run1Dir = (run1.body as { output: string }).output;

  const run2 = runDui(["run", appDir, join(appDir, "dui.json")], baseEnv);
  assert.equal(run2.status, 0);
  const run2Dir = (run2.body as { output: string }).output;

  // AC 1: Two captures of the same commit show an empty diff, and CLI/MCP match identically.
  const sameCli = runDui(["diff", run1Dir, run2Dir], baseEnv);
  assert.equal(sameCli.status, 0);
  const sameCliDiff = sameCli.body as DiffReport;
  const sameMcpDiff = callMcpDiff(run1Dir, run2Dir, baseEnv);
  assert.deepEqual(sameCliDiff, sameMcpDiff);
  assert.equal(sameCliDiff.summary.totalChanged, 0);
  assert.equal(sameCliDiff.summary.unchanged, 2);
  assert.deepEqual(sameCliDiff.screens, []);

  // Edit only Catalog.tsx and capture run 3.
  writeFileSync(
    join(appDir, "Catalog.tsx"),
    [
      'import { SharedBadge } from "./SharedBadge";',
      'export function Catalog() { return <main data-testid="catalog" style={{ padding: "24px", fontFamily: "sans-serif", background: "#111", color: "#fff" }}><h1>Catalog Updated</h1><SharedBadge /></main>; }',
      "",
    ].join("\n"),
  );
  const run3 = runDui(["run", appDir, join(appDir, "dui.json")], baseEnv);
  assert.equal(run3.status, 0);
  const run3Dir = (run3.body as { output: string }).output;

  // AC 2: Changing one component shows only the dependent cell, changed files, and pixel-diff overlay.
  const overlayDir = join(stage, "overlays");
  const changedCli = runDui(["diff", run1Dir, run3Dir, "--overlay-dir", overlayDir], baseEnv);
  assert.equal(changedCli.status, 0);
  const changedCliDiff = changedCli.body as DiffReport;
  const changedMcpDiff = callMcpDiff(run1Dir, run3Dir, baseEnv, overlayDir);
  assert.deepEqual(changedCliDiff, changedMcpDiff);
  assert.equal(changedCliDiff.summary.totalChanged, 1);
  assert.equal(changedCliDiff.summary.changed, 1);
  assert.equal(changedCliDiff.summary.unchanged, 1);
  assert.equal(changedCliDiff.screens.length, 1);
  assert.equal(changedCliDiff.screens[0]?.path, "/catalog");
  const changedCell = changedCliDiff.screens[0]!.cells[0]!;
  assert.equal(changedCell.kind, "changed");
  assert.deepEqual(changedCell.changedFiles, ["Catalog.tsx"]);
  assert(changedCell.pixelDiff && changedCell.pixelDiff.diffPixels > 0);
  assert(changedCell.pixelDiff.changedBounds);
  assert(changedCell.pixelDiff.overlayImage);
  const overlayPng = readFileSync(join(overlayDir, changedCell.pixelDiff.overlayImage));
  assert.deepEqual(overlayPng.subarray(0, 8), Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]));

  // Status-change check: unrenderable cell shows statusChange and no pixelDiff.
  const brokenDir = join(stage, "broken-run");
  mkdirSync(brokenDir, { recursive: true });
  const baseReport = JSON.parse(readFileSync(join(run1Dir, "report.json"), "utf8")) as {
    cells: Record<string, unknown>[];
  };
  const brokenReport = structuredClone(baseReport);
  brokenReport.cells[0] = {
    ...brokenReport.cells[0],
    status: "unrenderable",
    reason: "no-render-env",
    image: null,
  };
  writeFileSync(join(brokenDir, "report.json"), JSON.stringify(brokenReport));
  const statusDiff = runDui(["diff", run1Dir, brokenDir], baseEnv).body as DiffReport;
  assert.equal(statusDiff.summary.totalChanged, 1);
  const brokenCell = statusDiff.screens[0]!.cells[0]!;
  assert.equal(brokenCell.pixelDiff, undefined);
  assert.equal(brokenCell.statusChange?.from, "verified");
  assert.equal(brokenCell.statusChange?.to, "unrenderable");
  assert.equal(brokenCell.statusChange?.toReason, "no-render-env");

  // AC 3: The viewer server and CLI/MCP JSON list the exact same changed cells.
  await verifyServedDiff({
    home,
    run1Dir,
    run2Dir,
    run3Dir,
    sameCliDiff,
    changedCliDiff,
    changedCell,
    brokenCell,
  });
} finally {
  rmSync(stage, { recursive: true, force: true });
}

async function verifyServedDiff(input: {
  home: string;
  run1Dir: string;
  run2Dir: string;
  run3Dir: string;
  sameCliDiff: DiffReport;
  changedCliDiff: DiffReport;
  changedCell: DiffCell;
  brokenCell: DiffCell;
}) {
  const server = await startDuiOpen(binary, [input.run1Dir, input.run2Dir, input.run3Dir], {
    ...process.env,
    HOME: input.home,
  });
  try {
    const url = server.url;
    const runs = (await (await fetch(`${url}/archive/runs.json`)).json()) as { key: string }[];
    assert.equal(runs.length, 3);
    const key1 = runKey(input.run1Dir);
    const key2 = runKey(input.run2Dir);
    const key3 = runKey(input.run3Dir);
    const listed = new Set(runs.map((run) => run.key));
    assert.deepEqual(
      [key1, key2, key3].filter((key) => !listed.has(key)),
      [],
      `run keys missing from /archive/runs.json: ${[...listed].join(",")}`,
    );

    const apiSame = (await (
      await fetch(`${url}/api/diff?before=${key1}&after=${key2}`)
    ).json()) as DiffReport;
    assert.deepEqual(apiSame.summary, input.sameCliDiff.summary);
    assert.deepEqual(apiSame.screens, input.sameCliDiff.screens);

    const apiChanged = (await (
      await fetch(`${url}/api/diff?before=${key1}&after=${key3}`)
    ).json()) as DiffReport;
    assert.deepEqual(apiChanged.summary, input.changedCliDiff.summary);
    assert.deepEqual(
      apiChanged.screens.map((screen) => ({
        path: screen.path,
        cells: screen.cells.map((cell) => ({
          kind: cell.kind,
          state: cell.state,
          width: cell.width,
          changedFiles: cell.changedFiles,
        })),
      })),
      input.changedCliDiff.screens.map((screen) => ({
        path: screen.path,
        cells: screen.cells.map((cell) => ({
          kind: cell.kind,
          state: cell.state,
          width: cell.width,
          changedFiles: cell.changedFiles,
        })),
      })),
    );

    const overlayName = input.changedCell.pixelDiff?.overlayImage;
    assert.ok(overlayName, "changed cell is missing its pixel-diff overlay");
    const overlayRes = await fetch(
      `${url}/api/diff/overlay?before=${key1}&after=${key3}&file=${overlayName}`,
    );
    assert.equal(overlayRes.status, 200);
    assert.equal(overlayRes.headers.get("content-type"), "image/png");

    console.log(
      JSON.stringify({
        sameCommitEmptyDiff: input.sameCliDiff.summary,
        singleComponentDiff: {
          summary: input.changedCliDiff.summary,
          screen: input.changedCell.path,
          changedFiles: input.changedCell.changedFiles,
          pixelDiff: input.changedCell.pixelDiff,
        },
        statusChangeNoPixelDiff: input.brokenCell.statusChange,
        servedMatchesCliMcp: true,
      }),
    );
  } finally {
    server.stop();
  }
}
