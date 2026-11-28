// Extract source-model v1 with the dui binary and bundle the product card.
import { spawnSync } from "node:child_process";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { rows } from "./fixtures.mjs";

const root = dirname(fileURLToPath(import.meta.url));
const repo = resolve(root, "../..");
const dui = resolve(process.argv[2] || process.env.DUI || join(repo, "target/debug/dui"));
const out = join(root, "evidence/models");
mkdirSync(out, { recursive: true });

const bundle = spawnSync(
  join(root, "node_modules/.bin/esbuild"),
  [
    join(repo, "apps/canvas/src/features/model/modelDocument.ts"),
    "--bundle",
    "--format=iife",
    "--global-name=dui",
    `--outfile=${join(root, "bundle.js")}`,
  ],
  { stdio: "inherit" },
);
if (bundle.status !== 0) process.exit(bundle.status ?? 1);

const version = spawnSync(dui, ["--version"], { encoding: "utf8" });
const meta = {
  dui,
  version: (version.stdout || version.stderr || "").trim(),
  versionStatus: version.status,
  rows: {},
};
for (const row of rows) {
  const entry = `src/${row.file}.tsx`;
  const css = row.css ? `src/${row.file}.css` : null;
  const widths = css ? [390, 1440] : [null];
  meta.rows[row.id] = { component: `${entry}#${row.fn}`, extracts: [] };
  for (const width of widths) {
    const args = ["model", join(root, "source/pkg"), entry];
    if (css) args.push("--built-css", css, "--viewport-width", String(width));
    const run = spawnSync(dui, args, { encoding: "utf8", maxBuffer: 32 * 1024 * 1024 });
    const name = `${row.file}${width ? "-" + width : ""}.json`;
    const record = { width, status: run.status, stderr: (run.stderr || "").slice(0, 2000) };
    if (run.status === 0) {
      writeFileSync(join(out, name), run.stdout);
      record.file = name;
      record.bytes = run.stdout.length;
      try {
        const model = JSON.parse(run.stdout);
        record.extractor = model.extractor;
        record.components = (model.components || []).map((c) => c.id);
        record.diagnostics = (model.diagnostics || []).length;
      } catch (error) {
        record.parseError = String(error);
      }
    }
    meta.rows[row.id].extracts.push(record);
    console.log(row.id, width ?? "-", run.status === 0 ? "ok" : "FAIL");
  }
}
writeFileSync(join(root, "evidence/extract.json"), JSON.stringify(meta, null, 2));
const failed = Object.values(meta.rows).some((row) => row.extracts.some((item) => item.status !== 0));
if (failed || version.status !== 0) process.exit(1);
