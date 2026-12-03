#!/usr/bin/env node
// Captures schema-catchup evidence with the explicit opt-in web and GPUI renderers.
import { spawnSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const adapterRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const repoRoot = path.resolve(adapterRoot, "../..");
function option(name, fallback) {
  const index = process.argv.indexOf(name);
  return index >= 0 ? process.argv[index + 1] : fallback;
}
const outRoot = option("--out", path.join(repoRoot, "docs/evidence/render-gpui/685/synthetic"));
const binary = option("--binary", path.join(adapterRoot, "target/debug/dui-render-gpui"));
const fixtures = [
  { name: "layered-fills", file: "layered-fills.json", sizes: [[390, 844], [1440, 920]] },
  { name: "svg-elements", file: "svg-elements.json", sizes: [[390, 844], [1440, 920]] },
  { name: "placeholder-light", file: "placeholder-light.json", sizes: [[390, 844]] },
  { name: "placeholder-dark", file: "placeholder-dark.json", scheme: "dark", sizes: [[390, 844]] },
  { name: "unresolved-cascade-marker", file: "unresolved-cascade-marker.json", sizes: [[390, 844]] },
  { name: "long-text-wrap", file: "long-text-wrap.json", sizes: [[390, 844]] },
  { name: "filled-button", file: "filled-button.json", sizes: [[390, 844]] },
  { name: "bold-cjk-fallback", file: "bold-cjk-fallback.json", sizes: [[390, 844]] },
  { name: "closed-select", file: "closed-select.json", sizes: [[390, 844]] },
];
function run(command, args) {
  const result = spawnSync(command, args, { encoding: "utf8" });
  if (result.status !== 0) {
    throw new Error(`${command} ${args.join(" ")} failed\n${result.stdout}${result.stderr}`);
  }
  return result;
}
const summary = [];
for (const fixture of fixtures) {
  for (const [width, height] of fixture.sizes) {
    const label = `${fixture.name}-${width}`;
    const dir = path.join(outRoot, label);
    fs.mkdirSync(dir, { recursive: true });
    const model = path.join(adapterRoot, "fixtures/schema-catchup", fixture.file);
    const scheme = fixture.scheme ?? "light";
    const webBounds = path.join(dir, "web-bounds.json");
    const gpuiBounds = path.join(dir, "gpui-bounds.json");
    const compare = path.join(dir, "compare.json");
    run(process.execPath, [
      path.join(adapterRoot, "scripts/export-web-evidence.mjs"),
      model,
      String(width),
      String(height),
      scheme,
      webBounds,
      path.join(dir, "web.png"),
    ]);
    fs.rmSync(`${webBounds}.html`, { force: true });
    run(process.execPath, [
      path.join(adapterRoot, "scripts/capture.mjs"),
      "--input",
      model,
      "--width",
      String(width),
      "--height",
      String(height),
      "--binary",
      binary,
      "--out",
      path.join(dir, "gpui.png"),
      "--bounds-out",
      gpuiBounds,
      "--report-out",
      path.join(dir, "gpui-report.json"),
      "--color-scheme",
      scheme,
    ]);
    run("sips", ["-z", String(height), String(width), path.join(dir, "gpui.png")]);
    run(process.execPath, [
      path.join(adapterRoot, "scripts/compare-bounds.mjs"),
      webBounds,
      gpuiBounds,
      "--out",
      compare,
    ]);
    run(process.execPath, [
      path.join(adapterRoot, "scripts/make-side-by-side.mjs"),
      path.join(dir, "web.png"),
      path.join(dir, "gpui.png"),
      path.join(dir, "side-by-side.png"),
    ]);
    const comparison = JSON.parse(fs.readFileSync(compare, "utf8"));
    const within = comparison.compared - comparison.differing.length;
    summary.push({
      fixture: label,
      compared: comparison.compared,
      within2px: within,
      gpuiOnly: comparison.gpuiOnly.length,
      pass: comparison.differing.length === 0 && comparison.gpuiOnly.length === 0,
    });
    console.log(JSON.stringify(summary[summary.length - 1]));
  }
}
fs.mkdirSync(outRoot, { recursive: true });
fs.writeFileSync(path.join(outRoot, "summary.json"), `${JSON.stringify(summary, null, 2)}\n`);
if (summary.some((row) => !row.pass)) process.exit(1);
