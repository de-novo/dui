import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { readPng } from "../../../adapters/render-gpui/scripts/png.mjs";
import {
  effect,
  samePicture,
} from "../../../adapters/render-gpui/scripts/metric-lengths/proof.mts";
import {
  cellUses,
  rewrittenModel,
  withoutCell,
} from "../../../adapters/render-gpui/scripts/platform-proofs.mjs";
import { cell, scene } from "./scenes.mts";
import { checkbox, treatment } from "./controls.mts";
const here = import.meta.dirname;
function table(name: string) {
  return readFileSync(join(here, name + ".tsv"), "utf8")
    .trimEnd()
    .split("\n")
    .slice(1)
    .map((r) => r.split("\t"));
}
const views = ["390x844-1", "390x844-2", "1440x920-1", "1440x920-2"];
const picture = (tag: string, key: string) =>
  readPng(join(here, "captures", tag + "-" + key + ".png"));
const sha = (bytes: Uint8Array) => createHash("sha256").update(bytes).digest("hex");

test("TextKit 1 by-word lines change only the skip declaration", () => {
  for (const name of ["line", "strike"]) {
    const plain = treatment(name, "plain"),
      words = treatment(name, "words");
    assert.deepEqual(
      words.filter((d) => d.property !== "textDecorationSkipSpaces"),
      plain,
    );
    assert.deepEqual(
      words.filter((d) => d.property === "textDecorationSkipSpaces").map((d) => d.value),
      [{ kind: "keyword", value: "all" }],
    );
    assert.deepEqual(treatment(name, "words", "UILabel"), plain);
    assert.deepEqual(treatment(name, "omitted"), []);
    assert.throws(() => treatment(name, "unknown"));
  }
  assert.throws(() => treatment("unknown", "words"));
});
test("the converted checkbox size can be removed or inherited without fixing its frame", () => {
  const node = checkbox("small"),
    key = "style.controlSize=small";
  assert.ok(cellUses(node).has(key));
  assert.deepEqual(withoutCell(node, key), checkbox("omitted"));
  assert.throws(() => checkbox("invalid"));
});
test("one independent clip declaration, equivalent forms and negative controls", () => {
  const screen = { width: 390, height: 844 },
    base = scene(390, 844, false, 40);
  const root = base.components[0].root;
  assert.deepEqual(
    withoutCell(root, cell + "length:dp"),
    scene(390, 844, false).components[0].root,
  );
  for (const n of [-1, Infinity, NaN]) assert.throws(() => scene(390, 844, false, n), RangeError);
  assert.equal(rewrittenModel(base, cell + "length:dp", "length:bad", screen), undefined);
  assert.equal(rewrittenModel(base, cell + "length:px", "token", screen), undefined);
  const inherited = rewrittenModel(base, cell + "length:dp", "inherit", screen)!.model.components[0]
    .root;
  assert.ok(
    inherited.style.some((d) => d.property === "overflowClipRadius" && d.value.value === 40),
  );
  assert.ok(cellUses(inherited.children[0]).has(cell + "inherit"));
  assert.ok(!cellUses(withoutCell(inherited, cell + "inherit")).has(cell + "inherit"));
  assert.ok(cellUses(root).has(cell + "length:dp"));
});

test("every stored comparison is reproducible from full frames", () => {
  const rows = table("sources");
  assert.equal(new Set(rows.map(([v, k]) => v + "/" + k)).size, rows.length);
  for (const [v, k, ref, draw, diff] of rows) {
    const a = picture(v, k);
    assert.equal(sha(a.pixels), ref);
    assert.ok(views.includes(v));
    const [w, h, s] = v.split(/[x-]/).map(Number);
    assert.deepEqual([a.width, a.height, a.channels], [w * s, h * s, 4]);
    if (draw === "-") {
      assert.equal(diff, "-");
      continue;
    }
    const b = picture(v, k + "-gpui");
    assert.equal(sha(b.pixels), draw);
    assert.deepEqual([a.width, a.height, a.channels], [b.width, b.height, b.channels]);
    const x = Buffer.from(a.pixels),
      y = Buffer.from(b.pixels);
    let count = 0;
    for (let i = 0; i < x.length; i += 4) if (x.readUInt32LE(i) !== y.readUInt32LE(i)) count++;
    assert.equal(count, Number(diff));
  }
});

test("all units have independent full matches at two radii and four viewports", () => {
  const rows = table("forms");
  const units =
    "px dp sp pt em rem vw vh svw svh lvw lvh dvw dvh vmin vmax cqw cqh cqi cqb cqmin cqmax ch ex cap ic lh rch rex rcap ric rlh";
  const expected = [
    ...units.split(" ").map((u) => "length:" + u),
    "clamp",
    "inherit",
    "token",
  ].sort();
  assert.equal(rows.length, views.length * 2 * expected.length);
  for (const v of views)
    for (const [key, amount, other] of [
      ["given", 40, "other"],
      ["other", 88, "given"],
    ] as const) {
      const cases = rows.filter(([view, k]) => view === v && k === "tiles-" + key);
      assert.deepEqual(cases.map((r) => r[2]).sort(), expected);
      const on = picture(v, "tiles-" + key),
        off = picture(v, "tiles-omitted"),
        alt = picture(v, "tiles-" + other);
      samePicture(on, picture(v, "tiles-" + key + "-gpui"));
      samePicture(off, picture(v, "tiles-omitted-gpui"));
      const removed = effect(on, off),
        changed = effect(on, alt),
        onHash = sha(on.pixels),
        offHash = sha(off.pixels);
      for (const [, , form, basis, value, x, y, a, b] of cases) {
        assert.deepEqual([Number(x), Number(y), a, b], [removed, changed, onHash, offHash]);
        if (basis !== "-")
          assert.ok(
            Number(basis) > 0 && Math.abs(Number(basis) * Number(value) - amount) < 1e-8,
            form,
          );
      }
      assert.throws(() => effect(on, on));
      assert.throws(() => samePicture(on, alt));
    }
});

test("control equivalence is scoped to its host and never erases a failed draw", () => {
  const rows = table("sources");
  assert.equal(rows.length, 4 * 42);
  for (const v of views) {
    const view = rows.filter(([tag]) => tag === v);
    assert.equal(view.length, 42);
    const find = (key: string) => {
      const row = view.find(([, k]) => k === key);
      assert.ok(row, key);
      return row;
    };
    const sdk = (key: string) => find(key)[2];
    const gpui = (key: string) => find(key)[3];
    for (const [size, n] of Object.entries({
      omitted: 16,
      mini: 12,
      small: 14,
      regular: 16,
      large: 18,
      extraLarge: 18,
    })) {
      const key = "check-" + size;
      const [, , , , diff, a, b, issues] = find(key);
      assert.deepEqual([Number(a), Number(b)], [n, n]);
      assert.ok(Number(diff) > 0);
      assert.match(issues, /check/);
      if (size !== "omitted") assert.match(issues, /controlSize/);
    }
    assert.equal(gpui("check-large"), gpui("check-extraLarge"));
    assert.throws(
      () => effect(picture(v, "check-large"), picture(v, "check-extraLarge")),
      /no visible effect/,
    );
    for (const draw of [sdk, gpui]) {
      assert.equal(draw("check-regular"), draw("check-omitted"));

      assert.equal(
        new Set(["mini", "small", "regular", "large"].map((k) => draw("check-" + k))).size,
        4,
      );
      for (const key of ["line", "strike"]) {
        assert.equal(
          new Set(["plain", "words", "omitted"].map((k) => draw(key + "-" + k))).size,
          3,
        );
        assert.notEqual(sdk(key + "-words"), gpui(key + "-words"));
      }
      assert.equal(draw("press-pressed"), draw("press-omitted"));
      assert.equal(draw("baseline-up"), draw("baseline-omitted"));
    }
    assert.match(find("press-pressed")[7], /textLetterpress/);
    assert.notEqual(sdk("baseline-down"), sdk("baseline-omitted"));
    assert.equal(gpui("baseline-down"), gpui("baseline-omitted"));
    assert.equal(sdk("button-omitted"), sdk("button-regular"));
    assert.notEqual(sdk("button-large"), sdk("button-extraLarge"));
    assert.equal(sdk("scroll-omitted"), sdk("scroll-end"));
    assert.equal(sdk("scroll-omitted"), sdk("scroll-center"));
    assert.equal(sdk("ltr-start"), sdk("rtl-end"));
    assert.equal(sdk("ltr-end"), sdk("rtl-start"));
    assert.notEqual(sdk("ltr-start"), sdk("ltr-end"));
    for (const key of ["solid-given", "solid-other"]) assert.ok(Number(find(key)[4]) > 0);
    for (const key of ["tiles-given", "tiles-other", "tiles-omitted"])
      assert.deepEqual(find(key).slice(4), ["0", "-", "-", "[]"]);
  }
});

test("side changes and material spacing retain the earlier negative controls", () => {
  const ticks = table("../apple-safe/ticks").filter(([, a, b]) => a === "above" && b === "below");
  assert.deepEqual(
    ticks.map((r) => r[0]),
    views,
  );
  for (const row of ticks) assert.ok(row.slice(3).every((n) => Number(n) > 0));
  for (const v of views) {
    const glass = (k: string) =>
      readPng(join(here, "../apple-proof/captures", v + "-glass-" + k + ".png"));
    samePicture(glass("narrow"), glass("wide"));
    samePicture(glass("narrow"), glass("omitted"));
  }
});

test("matched checkbox sides retain both failed geometry controls", () => {
  const boxes = table("boxes");
  assert.equal(boxes.length, 24);
  for (const view of views) {
    const rows = boxes.filter(([tag]) => tag === view);
    assert.equal(new Set(rows.map((r) => r[1])).size, 6);
    for (const [, key, sdk, side, width, offset] of rows) {
      assert.equal(sdk, side);
      assert.equal(Number(width) - Number(side), Number(side) < 16 ? 4 : 6);
      assert.equal(Number(offset), key === "check-mini" ? 0.5 : 0);
    }
  }
});
