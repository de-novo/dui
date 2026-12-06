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
  };
  assert.equal(report.browser, null, "default dui map must not launch a browser");
  const model = JSON.parse(readFileSync(join(report.output, "source-model.json"), "utf8")) as {
    files: Array<{ path: string; imports: string[] }>;
    screens: Array<{ id: string; route?: string; name: string }>;
    components: Array<{ name: string }>;
    diagnostics: Array<{
      code: string;
      message: string;
      location?: { file: string; line: number };
    }>;
  };
  assert.ok(model.screens.length > 0, "expected at least one discovered screen");
  const tsParseErrors = model.diagnostics.filter(
    (d) => d.code === "parse-error" && !d.location?.file?.endsWith(".css"),
  );
  assert.deepEqual(
    tsParseErrors,
    [],
    `expected zero TypeScript/JavaScript parse-error diagnostics, found: ${JSON.stringify(tsParseErrors)}`,
  );
  const unresolvedImports = model.diagnostics.filter((d) => d.code === "unresolved-import");
  assert.deepEqual(
    unresolvedImports,
    [],
    `expected zero unresolved-import diagnostics, found: ${JSON.stringify(unresolvedImports)}`,
  );
  assert.ok(
    model.files.some((f) => f.path === "src/types/index.ts"),
    "expected src/types/index.ts to remain in model files",
  );
  assert.ok(
    model.files.some((f) => f.path === "src/types/records.ts"),
    "expected src/types/records.ts to be resolved via compiler",
  );
  assert.ok(
    model.files.some(
      (f) =>
        f.path === "src/components/RouteChrome.tsx" && f.imports.includes("src/types/session.d.ts"),
    ),
    "expected @/types/session to resolve to src/types/session.d.ts",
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
