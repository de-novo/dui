import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";

const root = resolve(import.meta.dirname, "..");
const binary = resolve(process.env.DUI_BIN ?? join(root, "target/debug/dui"));
const fixture = join(root, "fixtures/large-router");
const stage = mkdtempSync(join(tmpdir(), "dui-large-router-"));

try {
  const result = spawnSync(binary, ["map", fixture], {
    encoding: "utf8",
    env: {
      ...process.env,
      HOME: join(stage, "home"),
      DUI_CHROMIUM: join(stage, "no-browser"),
    },
  });
  assert.equal(
    result.status,
    0,
    `dui map failed on fixtures/large-router (exit ${result.status}):\n${result.stderr}\n${result.stdout}`,
  );
  const report = JSON.parse(result.stdout) as {
    browser: unknown;
    output: string;
    screenDiscovery?: {
      routeExecution?: {
        executed: boolean;
        reason: string | null;
        screens: number;
        unresolved: number;
        redirects: number;
      };
    };
  };
  assert.equal(report.browser, null, "default dui map must not launch a browser");
  const model = JSON.parse(readFileSync(join(report.output, "source-model.json"), "utf8")) as {
    screens: Array<{
      id: string;
      route?: string;
      name: string;
      component: string;
      layoutChain?: string[];
    }>;
    components: Array<{ id: string; name: string }>;
    diagnostics: Array<{ code: string; location?: { file: string; line: number } }>;
  };
  assert.equal(model.screens.length, 36, "executed large-router table should produce 36 screens");
  assert.deepEqual(report.screenDiscovery?.routeExecution, {
    executed: true,
    reason: null,
    screens: 36,
    unresolved: 0,
    redirects: 4,
  });
  const routes = new Set(model.screens.map((screen) => screen.route));
  for (const route of [
    "/login",
    "/workspace/reports/analytics",
    "/workspace/settings/api-keys",
    "/workspace/admin/audit-log",
    "/workspace/orders/:orderId",
  ]) {
    assert.ok(routes.has(route), `expected executed screen route ${route}`);
  }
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
  assert.ok(
    model.diagnostics.some(
      (d) =>
        d.code === "unrepresentable-mutation" &&
        d.location?.file === "src/components/MetricsChart.tsx" &&
        d.location.line > 0,
    ),
    "expected unrepresentable-mutation diagnostic naming src/components/MetricsChart.tsx",
  );
  console.log(
    JSON.stringify({
      status: "ok",
      screens: model.screens.length,
      components: model.components.length,
      diagnostics: model.diagnostics.length,
    }),
  );
} finally {
  rmSync(stage, { recursive: true, force: true });
}
