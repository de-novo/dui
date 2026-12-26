import assert from "node:assert/strict";
import fs from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { groups, phases, resources, source, stem, variants } from "./controls.mts";
import { convert, model, remove, declaration } from "./model.mts";

test("each layout or referenced stroke changes one SDK attribute", () => {
  const names = new Set<string>();
  for (const group of groups) {
    const xml = fs.readFileSync(
      group.drawable
        ? join(source, "drawable", group.drawable + ".xml")
        : join(source, "layout", group.layout + ".xml"),
      "utf8",
    );
    const set = variants(xml, group);
    assert.equal(set.original, xml);
    assert.equal(variants(set.original, group).omitted, set.omitted);
    assert.ok(set.alternate.includes("android:" + group.attribute + '="' + group.alternate + '"'));
    assert.equal(
      set.alternate.replace(new RegExp("\\s+android:" + group.attribute + '="[^"]+"'), ""),
      set.omitted,
    );
    assert.throws(() => variants(set.omitted, group));
    assert.throws(() => variants(xml + xml, group));
    for (const phase of phases) names.add(stem(group, phase));
  }
  assert.equal(names.size, 27);
  assert.equal(new Set(groups.map((g) => g.property)).size, 7);
});
test("Android XML conversion reads both authored amounts independently", async (t) => {
  const res = fs.mkdtempSync(join(tmpdir(), "android-lengths-"));
  t.after(() => fs.rmSync(res, { recursive: true, force: true }));
  resources(res);
  const inputs = await convert(res);
  assert.equal(inputs.size, 27);
  const effective = (doc: ReturnType<typeof model>) =>
    JSON.stringify(doc.components[0].root, (key, value) => (key === "from" ? undefined : value));
  for (const g of groups) {
    const docs = phases.map((p) => model(inputs, stem(g, p), 390, 844));
    const [a, b] = docs.slice(0, 2).map((doc) => declaration(doc.components[0].root, g.property));
    assert.notEqual(a.value, b.value);
    assert.equal(String(b.value) + b.unit, g.alternate);
    assert.equal(a.unit, b.unit);
    assert.deepEqual(effective(remove(docs[0], g)), effective(remove(docs[1], g)));
    assert.equal(docs[0].components[0].root.tag, "div");
    for (const doc of docs.slice(0, 2)) {
      assert.throws(() => declaration(remove(doc, g).components[0].root, g.property));
      assert.ok(declaration(doc.components[0].root, g.property));
    }
  }
});

test("only a complete, visibly different set of raw, omitted and measured controls qualifies", async () => {
  const { exact } = await import("./replay.mts");
  const { sizes } = await import("./controls.mts");
  const { layout, property } = groups[0];
  const rows = sizes.flatMap(([w, h]) =>
    [1, 2].map((z) => ({
      w,
      h,
      z,
      layout,
      property,
      direct: [0, 0, 0],
      deleted: 0,
      changed: [40, 60, 20],
      measured: [0, 0, 0],
    })),
  );
  assert.ok(exact(rows, groups[0]));
  assert.ok(!exact(rows, groups[1]));
  assert.ok(!exact(rows.slice(1), groups[0]));
  assert.ok(!exact([...rows, rows[0]], groups[0]));
  for (const bad of [
    { direct: [0, 0, 1] },
    { deleted: 1 },
    { changed: [30, 20, 0] },
    { measured: [0, 1, 0] },
    { measured: [] },
    { z: 2 },
  ]) {
    assert.ok(!exact([{ ...rows[0], ...bad }, ...rows.slice(1)], groups[0]));
  }
});
