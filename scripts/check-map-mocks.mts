// Verify generated API mock parity between `dui run` and `dui map --capture` on
// `fixtures/typed-api`, carrying supported mock inputs and explicitly diagnosing absent ones (#428).
import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import {
  cpSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { basename, join, resolve } from "node:path";

interface MockDiagnostic {
  code: string;
  message: string;
  paths?: string[];
  fields?: string[];
}

interface RenderNode {
  tag?: string;
  text?: string;
}

interface Cell {
  scenario: string;
  path: string;
  width: number;
  status: string;
  reason: string | null;
  observation?: {
    responses?: Record<string, number>;
    fulfilledMocks?: string[];
    screenEvidence?: { screenStatus?: string };
    renderTree?: RenderNode[];
  };
}

interface RunReport {
  output: string;
  coverage: {
    planned: number;
    captured: number;
    verified: number;
    unrenderable: number;
  };
  cells: Cell[];
  mockDiagnostics?: MockDiagnostic[];
  screenDiscovery?: {
    mode?: string;
    limitations?: string[];
  };
}

interface FactsFile {
  sourceFiles: string[];
  diagnostics: unknown[];
  facts: { kind: string; path?: string }[];
  autoMocks: {
    generated?: Record<string, unknown>;
    csv?: Record<string, string>;
    unresolved?: string[];
  };
}

const root = resolve(import.meta.dirname, "..");
const fixture = join(root, "fixtures/typed-api");
const binary = resolve(process.argv[2] ?? join(root, "target/debug/dui"));
const stage = mkdtempSync(join(tmpdir(), "dui-map-mocks-"));

function runDui(
  cwd: string,
  home: string,
  args: string[],
): { status: number; stdout: string; stderr: string; body: Record<string, unknown> } {
  mkdirSync(home, { recursive: true });
  const res = spawnSync(binary, args, {
    cwd,
    env: { ...process.env, HOME: home },
    encoding: "utf8",
    timeout: 120_000,
    maxBuffer: 32 * 1024 * 1024,
  });
  assert.ok(res.stdout.trim().length > 0, `empty stdout for dui ${args.join(" ")}: ${res.stderr}`);
  return {
    status: res.status ?? 1,
    stdout: res.stdout,
    stderr: res.stderr,
    body: JSON.parse(res.stdout) as Record<string, unknown>,
  };
}

function readFacts(report: RunReport): FactsFile {
  return JSON.parse(readFileSync(join(report.output, "facts.json"), "utf8")) as FactsFile;
}

function shelfTitles(cell: Cell): string[] {
  return (cell.observation?.renderTree ?? [])
    .filter((node) => node.tag === "h2" && typeof node.text === "string")
    .map((node) => node.text!);
}

try {
  // Prepare one isolated copy of fixtures/typed-api with installed dependencies.
  const depsBase = join(stage, "deps-base");
  cpSync(fixture, depsBase, {
    recursive: true,
    filter: (p) => !["node_modules", "dist"].includes(basename(p)),
  });
  if (existsSync(join(fixture, "node_modules"))) {
    symlinkSync(join(fixture, "node_modules"), join(depsBase, "node_modules"), "dir");
  } else {
    execFileSync("npm", ["ci", "--silent"], { cwd: depsBase, stdio: "inherit" });
  }

  function makeApp(name: string): string {
    const dir = join(stage, name);
    cpSync(depsBase, dir, {
      recursive: true,
      filter: (p) => !["node_modules", "dist"].includes(basename(p)),
    });
    symlinkSync(join(depsBase, "node_modules"), join(dir, "node_modules"), "dir");
    return dir;
  }

  // 1. Reproduce both `dui run . dui.json` and `dui map . --capture` on isolated fixtures/typed-api.
  const parityApp = makeApp("parity");
  const runEntry = runDui(parityApp, join(stage, "home-run"), ["run", ".", "dui.json"]);
  const mapEntry = runDui(parityApp, join(stage, "home-map"), ["map", ".", "--capture"]);

  assert.equal(runEntry.status, 0, `dui run failed: ${runEntry.stderr}\n${runEntry.stdout}`);
  assert.equal(
    mapEntry.status,
    0,
    `dui map --capture failed: ${mapEntry.stderr}\n${mapEntry.stdout}`,
  );

  const runReport = runEntry.body as unknown as RunReport;
  const mapReport = mapEntry.body as unknown as RunReport;
  const runFacts = readFacts(runReport);
  const mapFacts = readFacts(mapReport);

  assert.deepEqual(mapFacts.sourceFiles, ["main.tsx"]);
  assert.deepEqual(mapFacts.sourceFiles, runFacts.sourceFiles);
  assert.deepEqual(mapFacts.diagnostics, []);
  assert.deepEqual(mapFacts.facts, runFacts.facts);
  assert.deepEqual(mapFacts.autoMocks, runFacts.autoMocks);
  assert.ok(mapFacts.autoMocks.generated?.["/api/shelf"], "expected generated /api/shelf mock");
  assert.equal(mapReport.mockDiagnostics, undefined);
  assert.equal(mapReport.screenDiscovery?.limitations, undefined);

  assert.equal(runReport.coverage.planned, 1);
  assert.equal(runReport.coverage.captured, 1);
  assert.equal(runReport.coverage.verified, 1);
  assert.equal(mapReport.coverage.planned, runReport.coverage.planned);
  assert.equal(mapReport.coverage.captured, runReport.coverage.captured);
  assert.equal(mapReport.coverage.verified, runReport.coverage.verified);

  const runCell = runReport.cells[0]!;
  const mapCell = mapReport.cells[0]!;
  assert.equal(runCell.status, "verified");
  assert.equal(mapCell.status, "verified");
  assert.equal(mapCell.observation?.responses?.["/api/shelf"], 200);
  assert.deepEqual(mapCell.observation?.fulfilledMocks, ["/api/shelf"]);
  assert.deepEqual(mapCell.observation?.fulfilledMocks, runCell.observation?.fulfilledMocks);
  assert.equal(mapCell.observation?.screenEvidence?.screenStatus, "verified");
  assert.deepEqual(shelfTitles(mapCell), ["title 1", "title 2", "title 3"]);
  assert.deepEqual(shelfTitles(mapCell), shelfTitles(runCell));

  // Also verify `dui run .` when `path` is omitted from dui.json (delegates to screen_map).
  const noPathApp = makeApp("no-path-run");
  writeFileSync(
    join(noPathApp, "dui.json"),
    JSON.stringify({
      widths: [768],
      readySelector: "main[aria-label=Shelf] article:nth-child(3)",
      requiredRequests: ["/api/shelf"],
    }),
  );
  const implicitRun = runDui(noPathApp, join(stage, "home-no-path"), ["run", "."]);
  assert.equal(implicitRun.status, 0, implicitRun.stderr);
  const implicitReport = implicitRun.body as unknown as RunReport;
  assert.equal(implicitReport.coverage.verified, 1);
  assert.deepEqual(implicitReport.cells[0]?.observation?.fulfilledMocks, ["/api/shelf"]);

  // 2. Carry explicit scenario mockResponses and csvMocks through `dui map --capture`.
  const inputsApp = makeApp("supported-inputs");
  mkdirSync(join(inputsApp, "public"), { recursive: true });
  writeFileSync(
    join(inputsApp, "public", "catalog.csv"),
    "section,count\nFiction,10\nHistory,20\n",
  );
  writeFileSync(
    join(inputsApp, "main.tsx"),
    `import { createRoot } from "react-dom/client";

type Book = { id: string; title: string; cover: string; price: number };
type Shelf = { books: Book[] };

async function fetchShelf(): Promise<Shelf> {
  const response = await fetch("/api/shelf");
  return response.json();
}

async function loadShelf() {
  const [shelf, csvRes] = await Promise.all([fetchShelf(), fetch("/catalog.csv")]);
  const csv = await csvRes.text();
  const rows = csv.trim().split("\\n").length - 1;
  createRoot(document.getElementById("app")!).render(
    <main aria-label="Shelf" data-csv-rows={rows}>
      {shelf.books.map((book) => (
        <article key={book.id}>
          <img width={120} height={90} src={book.cover} alt={book.title} />
          <h2>{book.title}</h2>
          <span>{book.price}</span>
        </article>
      ))}
    </main>,
  );
}
void loadShelf();
`,
  );
  const customCover =
    "data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 120 90'%3E%3Crect width='120' height='90' fill='%23222'/%3E%3C/svg%3E";
  writeFileSync(
    join(inputsApp, "dui.json"),
    JSON.stringify({
      path: "/",
      widths: [768],
      readySelector: "main[aria-label=Shelf][data-csv-rows='2'] article:nth-child(3)",
      requiredRequests: ["/api/shelf", "/catalog.csv"],
      csvMocks: {
        "/catalog.csv": {
          sample: "public/catalog.csv",
          headers: true,
          labelColumns: [0],
          valueColumns: [1],
        },
      },
      scenarios: [
        {
          name: "single-override",
          mockResponses: {
            "/api/shelf": {
              books: [{ id: "custom-1", title: "Override Book", cover: customCover, price: 42 }],
            },
          },
          readySelector: "main[aria-label=Shelf][data-csv-rows='2'] article:nth-child(1)",
        },
      ],
    }),
  );
  const inputsMap = runDui(inputsApp, join(stage, "home-inputs"), ["map", ".", "--capture"]);
  assert.equal(inputsMap.status, 0, `${inputsMap.stderr}\n${inputsMap.stdout}`);
  const inputsReport = inputsMap.body as unknown as RunReport;
  const inputsFacts = readFacts(inputsReport);
  assert.equal(inputsReport.coverage.verified, 2);
  assert.equal(inputsReport.mockDiagnostics, undefined);
  assert.ok(inputsFacts.autoMocks.generated?.["/api/shelf"]);
  assert.ok(inputsFacts.autoMocks.csv?.["/catalog.csv"]);
  const defaultScenarioCell = inputsReport.cells.find((c) => c.scenario === "default")!;
  const overrideScenarioCell = inputsReport.cells.find((c) => c.scenario === "case-1")!;
  assert.deepEqual(defaultScenarioCell.observation?.fulfilledMocks?.sort(), [
    "/api/shelf",
    "/catalog.csv",
  ]);
  assert.deepEqual(shelfTitles(defaultScenarioCell), ["title 1", "title 2", "title 3"]);
  assert.deepEqual(overrideScenarioCell.observation?.fulfilledMocks?.sort(), [
    "/api/shelf",
    "/catalog.csv",
  ]);
  assert.deepEqual(shelfTitles(overrideScenarioCell), ["Override Book"]);

  // 3. Negative control A: explicit `sources: []` prevents compiler mock synthesis -> diagnosed.
  const emptySourcesApp = makeApp("empty-sources");
  writeFileSync(
    join(emptySourcesApp, "dui.json"),
    JSON.stringify({
      path: "/",
      widths: [768],
      sources: [],
      readySelector: "main[aria-label=Shelf] article:nth-child(3)",
      requiredRequests: ["/api/shelf"],
    }),
  );
  const emptySourcesRes = runDui(emptySourcesApp, join(stage, "home-empty-sources"), [
    "map",
    ".",
    "--capture",
  ]);
  assert.equal(emptySourcesRes.status, 5);
  const emptySourcesReport = emptySourcesRes.body as unknown as RunReport;
  assert.equal(emptySourcesReport.coverage.verified, 0);
  assert.equal(emptySourcesReport.cells[0]?.observation?.responses?.["/api/shelf"], 404);
  assert.deepEqual(emptySourcesReport.cells[0]?.observation?.fulfilledMocks, []);
  assert.equal(readFacts(emptySourcesReport).sourceFiles.length, 0);
  const emptyDiag = emptySourcesReport.mockDiagnostics?.find(
    (d) => d.code === "empty-source-files",
  );
  assert.ok(
    emptyDiag,
    `expected empty-source-files diagnostic: ${JSON.stringify(emptySourcesReport.mockDiagnostics)}`,
  );
  assert.deepEqual(emptyDiag.fields, ["sources"]);
  assert.deepEqual(emptyDiag.paths, ["/api/shelf"]);
  assert.ok(
    emptySourcesReport.screenDiscovery?.limitations?.some((msg) => msg.includes("/api/shelf")),
  );
  assert.match(emptySourcesRes.stderr, /mock diagnostics: empty-source-files/);

  // 4. Negative control B: `--build-dir dist --capture` cannot run compiler mocks -> diagnosed;
  // adding explicit mockResponses verifies cleanly.
  const buildDirApp = makeApp("build-dir");
  execFileSync(join(buildDirApp, "node_modules/.bin/vite"), ["build"], {
    cwd: buildDirApp,
    stdio: "inherit",
  });
  const unmockedBuild = runDui(buildDirApp, join(stage, "home-build-unmocked"), [
    "map",
    ".",
    "--build-dir",
    "dist",
    "--capture",
  ]);
  assert.equal(unmockedBuild.status, 5);
  const unmockedBuildReport = unmockedBuild.body as unknown as RunReport;
  assert.equal(unmockedBuildReport.coverage.verified, 0);
  assert.equal(unmockedBuildReport.cells[0]?.observation?.responses?.["/api/shelf"], 404);
  const unavailableDiag = unmockedBuildReport.mockDiagnostics?.find(
    (d) => d.code === "compiler-mocks-unavailable",
  );
  assert.ok(
    unavailableDiag,
    `expected compiler-mocks-unavailable diagnostic: ${JSON.stringify(unmockedBuildReport.mockDiagnostics)}`,
  );
  assert.deepEqual(unavailableDiag.paths, ["/api/shelf"]);
  assert.ok(
    unmockedBuildReport.screenDiscovery?.limitations?.some(
      (msg) => msg.includes("compiler: none") && msg.includes("/api/shelf"),
    ),
  );

  writeFileSync(
    join(buildDirApp, "dui.json"),
    JSON.stringify({
      path: "/",
      widths: [768],
      readySelector: "main[aria-label=Shelf] article:nth-child(3)",
      requiredRequests: ["/api/shelf"],
      mockResponses: {
        "/api/shelf": mapFacts.autoMocks.generated?.["/api/shelf"],
      },
    }),
  );
  const mockedBuild = runDui(buildDirApp, join(stage, "home-build-mocked"), [
    "map",
    ".",
    "--build-dir",
    "dist",
    "--capture",
  ]);
  assert.equal(mockedBuild.status, 0, `${mockedBuild.stderr}\n${mockedBuild.stdout}`);
  const mockedBuildReport = mockedBuild.body as unknown as RunReport;
  assert.equal(mockedBuildReport.coverage.verified, 1);
  assert.equal(mockedBuildReport.mockDiagnostics, undefined);
  assert.deepEqual(mockedBuildReport.cells[0]?.observation?.fulfilledMocks, ["/api/shelf"]);

  // 5. Negative control C: unresolvable typed fetch shape (`autoMocks.unresolved`) -> diagnosed.
  const unresolvedApp = makeApp("unresolved-contract");
  writeFileSync(
    join(unresolvedApp, "main.tsx"),
    `import { createRoot } from "react-dom/client";

async function fetchShelf(): Promise<Record<string, unknown>> {
  const response = await fetch("/api/shelf");
  return response.json();
}

async function loadShelf() {
  const data = await fetchShelf();
  createRoot(document.getElementById("app")!).render(
    <main aria-label="Shelf">{String(data.ok ?? "")}</main>,
  );
}
void loadShelf();
`,
  );
  const unresolvedRes = runDui(unresolvedApp, join(stage, "home-unresolved"), [
    "map",
    ".",
    "--capture",
  ]);
  assert.equal(unresolvedRes.status, 5);
  const unresolvedReport = unresolvedRes.body as unknown as RunReport;
  assert.equal(unresolvedReport.coverage.verified, 0);
  assert.deepEqual(readFacts(unresolvedReport).autoMocks.unresolved, ["/api/shelf"]);
  const unresolvedDiag = unresolvedReport.mockDiagnostics?.find(
    (d) => d.code === "unresolved-auto-mock",
  );
  assert.ok(
    unresolvedDiag,
    `expected unresolved-auto-mock diagnostic: ${JSON.stringify(unresolvedReport.mockDiagnostics)}`,
  );
  assert.deepEqual(unresolvedDiag.paths, ["/api/shelf"]);

  // 6. Negative control D: dynamic fetch URL outside static synthesis with requiredRequests ->
  // diagnosed as missing-mock-input.
  const dynamicFetchApp = makeApp("dynamic-fetch");
  writeFileSync(
    join(dynamicFetchApp, "main.tsx"),
    `import { createRoot } from "react-dom/client";

async function loadShelf() {
  const endpoint = ["/api", "shelf"].join("/");
  const response = await fetch(endpoint);
  const shelf = (await response.json()) as { books?: { id: string; title: string }[] };
  createRoot(document.getElementById("app")!).render(
    <main aria-label="Shelf">{String(shelf?.books?.length ?? 0)}</main>,
  );
}
void loadShelf();
`,
  );
  const dynamicFetchRes = runDui(dynamicFetchApp, join(stage, "home-dynamic-fetch"), [
    "map",
    ".",
    "--capture",
  ]);
  assert.equal(dynamicFetchRes.status, 5);
  const dynamicFetchReport = dynamicFetchRes.body as unknown as RunReport;
  assert.equal(dynamicFetchReport.coverage.verified, 0);
  assert.deepEqual(readFacts(dynamicFetchReport).sourceFiles, ["main.tsx"]);
  assert.deepEqual(readFacts(dynamicFetchReport).autoMocks.unresolved, []);
  const missingDiag = dynamicFetchReport.mockDiagnostics?.find(
    (d) => d.code === "missing-mock-input",
  );
  assert.ok(
    missingDiag,
    `expected missing-mock-input diagnostic: ${JSON.stringify(dynamicFetchReport.mockDiagnostics)}`,
  );
  assert.deepEqual(missingDiag.paths, ["/api/shelf"]);

  // 7. Negative control E: mockPreload on non-nitro host -> diagnosed as unreusable-mock-preload.
  const preloadApp = makeApp("mock-preload-vite");
  writeFileSync(join(preloadApp, "preload.mjs"), "export {};\n");
  writeFileSync(
    join(preloadApp, "dui.json"),
    JSON.stringify({
      path: "/",
      widths: [768],
      readySelector: "main[aria-label=Shelf] article:nth-child(3)",
      requiredRequests: ["/api/shelf"],
      mockPreload: "./preload.mjs",
    }),
  );
  const preloadRes = runDui(preloadApp, join(stage, "home-preload"), ["map", ".", "--capture"]);
  assert.equal(preloadRes.status, 0, `${preloadRes.stderr}\n${preloadRes.stdout}`);
  const preloadReport = preloadRes.body as unknown as RunReport;
  assert.equal(preloadReport.coverage.verified, 1);
  const preloadDiag = preloadReport.mockDiagnostics?.find(
    (d) => d.code === "unreusable-mock-preload",
  );
  assert.ok(
    preloadDiag,
    `expected unreusable-mock-preload diagnostic: ${JSON.stringify(preloadReport.mockDiagnostics)}`,
  );
  assert.deepEqual(preloadDiag.fields, ["mockPreload"]);

  // 8. Negative control F: malformed dui.json fails fast with exit 2 instead of dropping mocks.
  const malformedApp = makeApp("malformed-profile");
  writeFileSync(join(malformedApp, "dui.json"), "{invalid");
  const malformedRes = runDui(malformedApp, join(stage, "home-malformed"), [
    "map",
    ".",
    "--capture",
  ]);
  assert.equal(malformedRes.status, 2);
  assert.match(String(malformedRes.body.reason ?? ""), /invalid dui\.json/);

  console.log(
    JSON.stringify({
      ok: true,
      parity: {
        runVerified: runReport.coverage.verified,
        mapVerified: mapReport.coverage.verified,
        sourceFiles: mapFacts.sourceFiles,
        fulfilledMocks: mapCell.observation?.fulfilledMocks,
        titles: shelfTitles(mapCell),
      },
      supportedInputsVerified: inputsReport.coverage.verified,
      negativeControls: [
        emptyDiag.code,
        unavailableDiag.code,
        unresolvedDiag.code,
        missingDiag.code,
        preloadDiag.code,
        "invalid-dui-json-rc2",
      ],
    }),
  );
} finally {
  rmSync(stage, { recursive: true, force: true });
}
