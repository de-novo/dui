import assert from "node:assert/strict";
import { join } from "node:path";
import { test } from "node:test";
import { repoRoot } from "./chrome-models.mjs";
import { factTree } from "./style-cases.mjs";
import { readProofs, withoutCell } from "./platform-proofs.mjs";
import {
  controls,
  firstElement,
  names,
  probes,
  read,
  sizes,
  type Probe,
} from "./strut-resets/models.mts";
import { delta, pixels } from "./strut-resets/measure.mts";
import { readPng } from "./png.mjs";

const archive = join(repoRoot, ".github/pr-evidence/flutter-strut-resets");
const folder = (w: number, h: number) => join(archive, w + "x" + h, "native");
const capture = (p: Probe, phase: string, w = 390, h = 844) =>
  read(join(folder(w, h), p + "-" + phase + ".json"));
const convert = factTree("Flutter");

test("a complete Flutter reset has a single winner, and deleting it exposes the old declaration", () => {
  for (const [w, h] of sizes) {
    for (const p of names) {
      const [property, form, , value] = probes[p];
      const before = capture(p, "before", w, h),
        given = capture(p, "given", w, h);
      assert.deepEqual(before, capture(p, "restored", w, h));
      const trees = controls(p, convert(before), convert(given));
      const writes = firstElement(trees.ordered).style.filter((d) => d.property === property);
      assert.equal(writes.length, 2);
      assert.deepEqual(writes[1].value, { kind: form === "number" ? "number" : "keyword", value });
      assert.deepEqual(trees.removed, p === "weight" ? trees.omitted : trees.before);
      assert.notDeepEqual(trees.omitted, trees.given);
      // Text.style retains the declarations in order. A replacement of
      // Text.strutStyle resolves its defaults as a whole, clearing old fields.
      const ordered = structuredClone(given);
      const facts = ordered.tree.children[0].facts;
      ordered.tree.children[0].facts = [...before.tree.children[0].facts, ...facts];
      assert.deepEqual(convert(ordered), p === "paragraph" ? trees.ordered : trees.given);
      ordered.tree.children[0].facts = [...facts, ...before.tree.children[0].facts];
      const reversed = firstElement(convert(ordered)).style.filter(
        (d: { property: string }) => d.property === property,
      );
      assert.deepEqual(reversed.at(-1), writes[0]);
    }
  }
});

test("a missing reset, the wrong value, or an unrelated edit cannot prove a cell", () => {
  const phase = (p: Probe, side: string) => convert(capture(p, side));
  for (const p of names) {
    const [prop, form] = probes[p];
    const off = phase(p, "before"),
      on = phase(p, "given");
    assert.throws(() => controls(p, off, off));
    assert.throws(() => controls(p, off, withoutCell(on, "style." + prop + "=" + form)));
    on.children[0].id = "another";
    assert.throws(() => controls(p, off, on));
  }
});

test("host coordinates are evidence only and all three baselines matter", () => {
  const given = capture("weight", "given");
  const changed = structuredClone(given);
  changed.rect[1]++;
  changed.lines[1].baseline++;
  assert.deepEqual(convert(given), convert(changed));
  assert.deepEqual(delta(given, changed), {
    rect: false,
    baseline: 2,
    height: 3,
    advances: 0,
    width: 3,
  });
  assert.throws(() => delta(given, { ...given, lines: given.lines.slice(1) }));
});

test("the SDK changes ink and restores it, including a retained no-effect observation", () => {
  for (const p of names) {
    const shot = (s: string) => readPng(join(folder(390, 844), p + "-" + s + "-1.png"));
    const before = shot("before");
    assert.deepEqual(shot("restored").pixels, before.pixels);
    const diff = pixels(before, shot("given"));
    if (p === "paragraph") assert.equal(diff.changed, 0);
    else assert.ok(diff.visible > 8, p);
  }
});

test("the four failed web assertions and the prior Flutter selection observations remain intact", () => {
  const web = read(join(repoRoot, "rules/render/web.json")).cells;
  for (const p of names) {
    const [property, form] = probes[p];
    const cell = "style." + property + "=" + form;
    assert.equal(
      web.find((row: { cell: string }) => row.cell === cell).reason,
      ["normal", "italic", "weight"].includes(p)
        ? "no-official-renderer-proof"
        : "assertion-failed",
    );
    if (p === "normal" || p === "weight")
      assert.match(
        readProofs().cells["flutter-styles " + cell],
        /^no visible effect in style\.selection_height_includeLineSpacingBottom/,
      );
  }
});

test("SDK omission uses registered face defaults and keeps missing distributions unresolved", () => {
  for (const p of names) {
    const absent = firstElement(convert(capture(p, "absent")));
    const [property] = probes[p];
    if (p === "paragraph" || p === "distribution") {
      assert.ok(absent.unresolvedStyle);
      assert.equal(absent.unresolvedStyle.length, 1);
      assert.ok(!absent.style.some((d: { property: string }) => d.property === property));
      continue;
    }
    const control = convert(capture(p, p === "weight" || p === "italic" ? "before" : "given"))
      .children[0];
    assert.deepEqual(absent, control);
  }
});

test("a fresh proportional paragraph and an in-place update have the same inputs but different baselines", () => {
  for (const [w, h] of sizes) {
    const cold = capture("paragraph", "cold", w, h);
    const retained = capture("paragraph", "given", w, h);
    assert.deepEqual(retained.tree, cold.tree);
    assert.equal(delta(retained, cold).baseline, 0);
    for (const scale of [1, 2]) {
      const dir = folder(w, h);
      const shot = (phase: string) =>
        readPng(join(dir, "paragraph-" + phase + "-" + scale + ".png"));
      assert.ok(pixels(shot("given"), shot("cold")).visible > 8);
    }
  }
});
