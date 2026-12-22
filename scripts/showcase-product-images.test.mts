import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import test, { type TestContext } from "node:test";
import { writePublicRuns } from "./lib/pagesProjects.ts";
import { projectArchiveImages, stageProductImages } from "./lib/pagesProductImages.ts";

function fixture(t: TestContext) {
  const run = fs.mkdtempSync(path.join(os.tmpdir(), "dui-product-images-"));
  t.after(() => fs.rmSync(run, { recursive: true, force: true }));
  const dest = path.join(run, "demo", "archive", "locale-products");
  fs.mkdirSync(dest, { recursive: true });
  const images = ["tea.svg", "rice.svg"].map((name) => {
    const bytes = fs.readFileSync(
      new URL("../examples/locale-products/public/" + name, import.meta.url),
    );
    const asset = "asset-" + createHash("sha256").update(bytes).digest("hex") + ".svg";
    fs.writeFileSync(path.join(run, asset), bytes);
    const node = {
      kind: "element",
      tag: "img",
      props: {
        src: { kind: "literal", value: "/" + name },
        assetSrc: { kind: "literal", value: asset },
      },
    };
    return { node, asset, bytes };
  });
  const nodes = images.map((i) => i.node);
  const models = ["expanded-model.json", "expanded-model-1440x920.json"].map((file) =>
    path.join(dest, file),
  );
  for (const file of models)
    fs.writeFileSync(file, JSON.stringify({ components: nodes.map((root) => ({ root })) }));
  return { run, dest, images, nodes, models, stage: () => stageProductImages(run, dest) };
}

test("Pages stages only the two original product images beside both viewport models", (t) => {
  const { run, dest, images, stage } = fixture(t);
  fs.writeFileSync(path.join(run, "asset-" + "a".repeat(64) + ".svg"), "private");
  stage();
  assert.equal(fs.readdirSync(dest).length, 4);
  for (const { asset, bytes } of images)
    assert.deepEqual(fs.readFileSync(path.join(dest, asset)), bytes);
});
test("Pages rejects missing, swapped, external and traversing image references in either viewport", (t) => {
  const { dest, models, nodes, stage } = fixture(t);
  for (const file of models) {
    const original = fs.readFileSync(file);
    for (const value of [
      "../" + nodes[0]!.props.assetSrc.value,
      "https://example.org/image.svg",
      "asset-" + "b".repeat(64) + ".svg",
      nodes[1]!.props.assetSrc.value,
    ]) {
      const copy = structuredClone(nodes);
      copy[0]!.props.assetSrc.value = value;
      fs.writeFileSync(file, JSON.stringify(copy));
      assert.throws(stage, /Unexpected product image reference/);
    }
    fs.writeFileSync(file, JSON.stringify(nodes.slice(1)));
    assert.throws(stage, /Missing product image/);
    fs.writeFileSync(file, original);
  }
  assert.equal(fs.readdirSync(dest).length, 2);
});
test("Pages rejects altered bytes, links and existing destinations before writing", (t) => {
  const { run, dest, images, stage } = fixture(t);
  const { asset, bytes } = images[1]!;
  const file = path.join(run, asset);
  fs.writeFileSync(file, Buffer.alloc(bytes.length));
  assert.throws(stage, /digest mismatch/);
  fs.unlinkSync(file);
  assert.throws(stage, /ENOENT/);
  const other = path.join(run, "original");
  fs.writeFileSync(other, bytes);
  fs.symlinkSync(other, file);
  assert.throws(stage, /ELOOP/);
  fs.unlinkSync(file);
  fs.linkSync(other, file);
  assert.throws(stage, /Invalid product illustration/);
  fs.unlinkSync(file);
  fs.writeFileSync(file, bytes);
  fs.symlinkSync(other, path.join(dest, asset));
  assert.throws(stage, /destination already exists/);
  assert(!fs.existsSync(path.join(dest, images[0]!.asset)));
});

test("public projection preserves original image geometry and reports omitted siblings once", (t) => {
  const { nodes } = fixture(t);
  const root = {
    ...nodes[0]!,
    location: { file: "example.tsx", line: 1, column: 1 },
    props: { ...nodes[0]!.props, width: { kind: "literal", value: 90 } },
  };
  const model = { components: [{ template: { children: [root] } }], diagnostics: [] };
  const original = structuredClone(root.props);
  projectArchiveImages(model);
  projectArchiveImages(model);
  assert.deepEqual(root.props, { src: original.src, width: original.width });
  assert.deepEqual(model.diagnostics, [
    {
      code: "archive-image-unavailable",
      message: "Image unavailable because this archive does not ship the asset.",
      location: root.location,
    },
  ]);
});

test("product projection checks exact source and digest and omits unshipped images", (t) => {
  const { nodes } = fixture(t);
  const model = { components: nodes };
  const original = structuredClone(nodes);
  projectArchiveImages(model, true);
  assert.deepEqual(nodes, original);
  nodes[0]!.props.assetSrc.value = nodes[1]!.props.assetSrc.value;
  assert.throws(() => projectArchiveImages(model, true), /Conflicting/);
  nodes[0]!.props.src.value = "/missing.png";
  projectArchiveImages(model, true);
  assert(!Object.hasOwn(nodes[0]!.props, "assetSrc"));
});

test("reused Pages output drops only the private bilingual fixture", (t) => {
  const { dest } = fixture(t);
  const archive = path.dirname(dest);
  const runs = [{ key: "workspace" }, { key: "dispatch" }];
  fs.mkdirSync(path.join(archive, "dispatch"));
  assert.throws(
    () => writePublicRuns(archive, [...runs, { key: "locale-products" }]),
    /local only/,
  );
  assert(fs.existsSync(dest));
  writePublicRuns(archive, runs);
  assert(!fs.existsSync(dest));
  assert(fs.existsSync(path.join(archive, "dispatch")));
  assert.deepEqual(JSON.parse(fs.readFileSync(path.join(archive, "runs.json"), "utf8")), runs);
});
