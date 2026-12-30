import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import test from "node:test";
import { writePublicRuns } from "./lib/pagesProjects.ts";
import { projectArchiveImages } from "./lib/pagesProductImages.ts";

test("public projection preserves original image geometry and reports omitted siblings once", () => {
  const src = { kind: "literal", value: "/tea.svg" };
  const width = { kind: "literal", value: 90 };
  const root = {
    kind: "element",
    tag: "img",
    location: { file: "example.tsx", line: 1, column: 1 },
    props: { src, assetSrc: { kind: "literal", value: "asset-a.svg" }, width },
  };
  const model = { components: [{ template: { children: [root] } }], diagnostics: [] };
  projectArchiveImages(model);
  projectArchiveImages(model);
  assert.deepEqual(root.props, { src, width });
  assert.deepEqual(model.diagnostics, [
    {
      code: "archive-image-unavailable",
      message: "Image unavailable because this archive does not ship the asset.",
      location: root.location,
    },
  ]);
});

test("reused Pages output drops only the private bilingual fixture", (t) => {
  const archive = fs.mkdtempSync(path.join(os.tmpdir(), "dui-public-runs-"));
  t.after(() => fs.rmSync(archive, { recursive: true, force: true }));
  const fixture = path.join(archive, "locale-products");
  const runs = [{ key: "workspace" }, { key: "dispatch" }];
  for (const key of ["dispatch", "locale-products"]) fs.mkdirSync(path.join(archive, key));
  assert.throws(
    () => writePublicRuns(archive, [...runs, { key: "locale-products" }]),
    /local only/,
  );
  assert(fs.existsSync(fixture));
  writePublicRuns(archive, runs);
  assert(!fs.existsSync(fixture));
  assert(fs.existsSync(path.join(archive, "dispatch")));
  assert.deepEqual(JSON.parse(fs.readFileSync(path.join(archive, "runs.json"), "utf8")), runs);
});
