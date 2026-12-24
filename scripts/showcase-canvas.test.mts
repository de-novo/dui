import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { test } from "node:test";
import { comparisonProjects, projects, validateProjects } from "./prepare-showcase.mts";
import { checkCanvas, installCanvas } from "./showcase-canvas.mts";

const captures = projects.filter((spec) => spec.canvasSha256);
const spec = captures[0]!;

test("saved canvases have a single source of evidence and no reconstruction links", () => {
  assert(captures.length >= 2);
  const html = fs.readFileSync("site/public/showcase.html", "utf8");
  for (const project of captures) {
    assert(!comparisonProjects.includes(project));
    assert(html.includes('href="./demo/?run=' + project.key + '" data-phone-width="390"'));
    assert(!html.includes("run=" + project.key + "&amp;view=compare"));
    checkCanvas(project, path.join("fixtures/showcase", project.key));
  }
  for (const invalid of [
    { canvasSha256: "bad" },
    { archive: { kind: "static-build" as const, maxRoutes: 1 } },
    { kind: "next-start" as const },
    { route: "/another" },
    { localStorage: { user: "sample" } },
  ])
    assert.throws(() => validateProjects([{ ...spec, ...invalid }]), /Invalid/);
});

test("install only reviewed files and reject stale or incomplete captures", (t) => {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), "dui-saved-"));
  t.after(() => fs.rmSync(root, { recursive: true, force: true }));
  const dir = path.join(root, "fixture");
  const dest = path.join(root, "site");
  fs.cpSync(path.join("fixtures/showcase", spec.key), dir, { recursive: true });
  fs.writeFileSync(path.join(dir, "report.json"), "internal");
  const { files, graph } = checkCanvas(spec, dir);
  installCanvas(spec, dir, dest);
  assert.deepEqual(fs.readdirSync(dest).sort(), [...files, "overview.json"].sort());
  assert.throws(() => checkCanvas({ ...spec, commit: "0".repeat(40) }, dir));
  const file = path.join(dir, "graph.json");
  for (const change of [
    { path: "/wrong" },
    { image: "../other.png" },
    { status: "unverified" },
    { renderTree: [] },
    { width: 1440 },
  ]) {
    const copy = structuredClone(graph);
    Object.assign(copy.cells[0], change);
    const bytes = JSON.stringify(copy);
    fs.writeFileSync(file, bytes);
    const canvasSha256 = createHash("sha256").update(bytes).digest("hex");
    assert.throws(() => checkCanvas(spec, dir), /changed graph/);
    assert.throws(() => checkCanvas({ ...spec, canvasSha256 }, dir));
  }
  fs.copyFileSync(path.join(dest, "graph.json"), file);
  fs.appendFileSync(path.join(dir, graph.cells[0].image), "extra");
  assert.throws(() => installCanvas(spec, dir, dest), /Changed canvas PNG/);
});
