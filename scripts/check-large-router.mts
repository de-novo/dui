import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { cpSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";

const root = resolve(import.meta.dirname, "..");
const binary = resolve(process.env.DUI_BIN ?? join(root, "target/debug/dui"));
const fixture = join(root, "fixtures/large-router");
const stage = mkdtempSync(join(tmpdir(), "dui-large-router-"));

interface StyleValue {
  kind: string;
  value?: string;
  reason?: string;
}

interface StyleDeclaration {
  property: string;
  value: StyleValue;
  from: { location: { file: string } };
}

interface ElementNode {
  kind: string;
  style?: StyleDeclaration[];
  unresolvedStyle?: Array<{ syntax: string; text: string; reason: string }>;
  children?: ElementNode[];
}

interface SourceModel {
  files: Array<{ path: string; language: string; imports?: string[] }>;
  screens: Array<{
    id: string;
    route?: string;
    routeTemplate?: string;
    name: string;
    component: string;
    layoutChain?: string[];
  }>;
  components: Array<{ id: string; name: string; root: ElementNode }>;
  builtCssCascade?: { rules: Array<{ id: string }> } | null;
  documentStyle?: {
    body?: { style: StyleDeclaration[] };
  };
  diagnostics: Array<{
    code: string;
    message: string;
    location?: { file: string; line: number };
  }>;
}

interface MapReport {
  browser: unknown;
  output: string;
  screenDiscovery?: {
    routeExecution?: {
      executed: boolean;
      reason: string | null;
      screens: number;
      unresolved: number;
      redirects: number;
      resourceLimit: string | null;
    };
  };
}

function mapFixtureReport(
  projectDir: string,
  homeDir: string,
): { report: MapReport; model: SourceModel } {
  const result = spawnSync(binary, ["map", projectDir], {
    encoding: "utf8",
    env: {
      ...process.env,
      HOME: homeDir,
      DUI_CHROMIUM: join(stage, "no-browser"),
    },
  });
  assert.equal(
    result.status,
    0,
    `dui map failed on ${projectDir} (exit ${result.status}):\n${result.stderr}\n${result.stdout}`,
  );
  const report = JSON.parse(result.stdout) as MapReport;
  assert.equal(report.browser, null, "default dui map must not launch a browser");
  const model = JSON.parse(
    readFileSync(join(report.output, "source-model.json"), "utf8"),
  ) as SourceModel;
  return { report, model };
}

function mapFixture(projectDir: string, homeDir: string): SourceModel {
  return mapFixtureReport(projectDir, homeDir).model;
}

// Executed route discovery (#848) needs the fixture's own dependencies, so it is checked on
// the installed copy.
function assertExecutedRoutes(report: MapReport, model: SourceModel) {
  assert.equal(model.screens.length, 36, "executed large-router table should produce 36 screens");
  assert.deepEqual(report.screenDiscovery?.routeExecution, {
    executed: true,
    reason: null,
    screens: 36,
    unresolved: 0,
    redirects: 4,
    resourceLimit: null,
  });
  const routes = new Set(model.screens.map((screen) => screen.route));
  for (const route of [
    "/login",
    "/workspace/reports/analytics",
    "/workspace/settings/api-keys",
    "/workspace/admin/audit-log",
  ]) {
    assert.ok(routes.has(route), `expected executed screen route ${route}`);
  }
  const templates = new Set(model.screens.map((screen) => screen.routeTemplate));
  assert.ok(
    templates.has("/workspace/orders/:orderId"),
    "expected executed parameterized screen route template /workspace/orders/:orderId",
  );
  assert.ok(
    !routes.has("/home") && !routes.has("/legacy/orders"),
    "redirect routes must not be represented as screens",
  );
  const byRoute = new Map(model.screens.map((screen) => [screen.route, screen]));
  assert.equal(
    byRoute.get("/workspace/reports/analytics")?.component,
    "src/pages/LazyAnalyticsPage.tsx#LazyAnalyticsPage",
    "routed screens must use the real leaf source component",
  );
  assert.equal(
    byRoute.get("/workspace/settings/api-keys")?.component,
    "src/pages/LazyApiKeysPage.tsx#LazyApiKeysPage",
  );
  assert.equal(
    byRoute.get("/workspace/admin/audit-log")?.component,
    "src/pages/LazyAuditLogPage.tsx#LazyAuditLogPage",
  );
  assert.deepEqual(byRoute.get("/workspace/reports/analytics")?.layoutChain, [
    "src/layouts/RootLayout.tsx#RootLayout",
    "src/components/RouteChrome.tsx#SessionGate",
    "src/layouts/WorkspaceLayout.tsx#WorkspaceLayout",
    "src/layouts/ReportsLayout.tsx#ReportsLayout",
    "src/components/RouteChrome.tsx#SessionGate",
  ]);
  assert.ok(
    model.components.every((component) => !component.id.startsWith("executed-route:")),
    "executed discovery must not synthesize route composition components",
  );
  assert.ok(
    model.diagnostics.filter((d) => d.code === "redirect-route").length === 4,
    "expected four redirect-route diagnostics",
  );
}

function assertCleanCompilerDiagnostics(model: SourceModel, label: string) {
  const parseErrors = model.diagnostics.filter((d) => d.code === "parse-error");
  assert.deepEqual(
    parseErrors,
    [],
    `expected zero parse-error diagnostics (${label}), found: ${JSON.stringify(parseErrors)}`,
  );
  const unresolvedImports = model.diagnostics.filter((d) => d.code === "unresolved-import");
  assert.deepEqual(
    unresolvedImports,
    [],
    `expected zero unresolved-import diagnostics (${label}), found: ${JSON.stringify(unresolvedImports)}`,
  );
  assert.ok(
    model.files.some((f) => f.path === "src/types/index.ts"),
    `expected src/types/index.ts to remain in model files (${label})`,
  );
  assert.ok(
    model.files.some((f) => f.path === "src/types/records.ts"),
    `expected src/types/records.ts to be resolved via compiler (${label})`,
  );
  assert.ok(
    model.files.some(
      (f) =>
        f.path === "src/components/RouteChrome.tsx" &&
        (f.imports ?? []).includes("src/types/session.d.ts"),
    ),
    `expected @/types/session to resolve to src/types/session.d.ts (${label})`,
  );
}

try {
  // 1. Without a build: bare workspace package @import resolves, and build-time CSS stays
  // unresolved with reason "stylesheet needs a build" and zero CSS parse errors.
  const unbuilt = mapFixture(fixture, join(stage, "home-unbuilt"));
  assert.ok(unbuilt.screens.length > 0, "expected at least one discovered screen");
  assertCleanCompilerDiagnostics(unbuilt, "unbuilt");
  assert.ok(
    unbuilt.diagnostics.some(
      (d) =>
        d.code === "unrepresentable-mutation" &&
        d.location?.file === "src/components/MetricsChart.tsx" &&
        d.location.line > 0,
    ),
    "expected unrepresentable-mutation diagnostic naming src/components/MetricsChart.tsx",
  );
  assert.ok(
    unbuilt.files.some((f) => f.path === "packages/tokens/styles.css"),
    "expected bare workspace @import to resolve packages/tokens/styles.css",
  );
  assert.ok(
    unbuilt.diagnostics.every(
      (d) =>
        !(d.code === "parse-error" && d.location?.file.endsWith(".css")) &&
        d.code !== "unsupported-stylesheet" &&
        d.code !== "unsupported-font-resource",
    ),
    `unexpected CSS diagnostics without a build: ${JSON.stringify(unbuilt.diagnostics)}`,
  );
  assert.ok(
    unbuilt.diagnostics.some(
      (d) => d.code === "stylesheet-needs-build" && d.location?.file === "src/styles/app.css",
    ),
    `expected stylesheet-needs-build diagnostic for src/styles/app.css: ${JSON.stringify(unbuilt.diagnostics)}`,
  );
  const rootLayout = unbuilt.components.find((c) => c.name === "RootLayout");
  assert.ok(rootLayout, "expected RootLayout component");
  assert.equal(
    rootLayout.root.style?.length ?? 0,
    0,
    "unbuilt source CSS must not produce emulated class declarations",
  );
  assert.ok(
    (rootLayout.root.unresolvedStyle?.length ?? 0) >= 3 &&
      rootLayout.root.unresolvedStyle?.every((s) => s.reason === "stylesheet needs a build"),
    `expected unresolved classes with build reason: ${JSON.stringify(rootLayout.root.unresolvedStyle)}`,
  );
  const unbuiltBody = unbuilt.documentStyle?.body?.style ?? [];
  assert.ok(
    unbuiltBody.length > 0 &&
      unbuiltBody.every(
        (d) => d.value.kind === "unresolved" && d.value.reason === "stylesheet needs a build",
      ),
    `expected unbuilt document body styles to stay unresolved: ${JSON.stringify(unbuiltBody)}`,
  );

  // 2. With a build: cascade evidence comes from dist/assets/*.css only, with zero CSS parse
  // diagnostics.
  const builtProject = join(stage, "built-app");
  cpSync(fixture, builtProject, { recursive: true });
  for (const args of [
    ["ci", "--ignore-scripts"],
    ["run", "build"],
  ]) {
    const step = spawnSync("npm", args, {
      cwd: builtProject,
      encoding: "utf8",
    });
    assert.equal(
      step.status,
      0,
      `npm ${args.join(" ")} failed (exit ${step.status}):\n${step.stderr}\n${step.stdout}`,
    );
  }
  const builtMap = mapFixtureReport(builtProject, join(stage, "home-built"));
  const built = builtMap.model;
  assertExecutedRoutes(builtMap.report, built);
  assertCleanCompilerDiagnostics(built, "built");
  assert.ok(
    (built.builtCssCascade?.rules.length ?? 0) > 0,
    "expected builtCssCascade rules from dist/assets/*.css",
  );
  const builtCssDiag = built.diagnostics.find((d) => d.code === "built-css-files");
  assert.ok(
    builtCssDiag && /^dist\/assets\/index-[^/]+\.css$/.test(builtCssDiag.message),
    `expected built-css-files diagnostic naming dist/assets/index-*.css: ${JSON.stringify(built.diagnostics)}`,
  );
  const builtCssFiles = built.files.filter((f) => f.path.endsWith(".css")).map((f) => f.path);
  assert.deepEqual(
    builtCssFiles,
    [builtCssDiag.message],
    "only built CSS files should be parsed when built CSS exists",
  );
  assert.ok(
    built.diagnostics.every(
      (d) =>
        !(d.code === "parse-error" && d.location?.file.endsWith(".css")) &&
        d.code !== "unsupported-stylesheet" &&
        d.code !== "unsupported-font-resource" &&
        d.code !== "stylesheet-needs-build",
    ),
    `unexpected CSS diagnostics with a build: ${JSON.stringify(built.diagnostics)}`,
  );
  const builtBody = built.documentStyle?.body?.style ?? [];
  assert.ok(
    builtBody.some(
      (d) =>
        d.property === "background" &&
        d.value.kind === "color" &&
        d.value.value === "#f8fafc" &&
        d.from.location.file === builtCssDiag.message,
    ),
    `expected body background from built CSS: ${JSON.stringify(builtBody)}`,
  );

  console.log(
    JSON.stringify({
      status: "ok",
      screens: built.screens.length,
      components: unbuilt.components.length,
      unbuiltDiagnostics: unbuilt.diagnostics.length,
      builtCascadeRules: built.builtCssCascade?.rules.length ?? 0,
    }),
  );
} finally {
  rmSync(stage, { recursive: true, force: true });
}
