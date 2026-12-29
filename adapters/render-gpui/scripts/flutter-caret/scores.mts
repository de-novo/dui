// Compare every pixel. The filled field still has a glyph discrepancy and
// a fractional advance, so it is recorded separately from the empty field.
import assert from "node:assert/strict";
import { join } from "node:path";
import { readPng } from "../png.mjs";
import { different } from "../flutter-focus/measure.mts";
import { read, sizes } from "../metric-lengths/flutter.mts";
import { ready, type Report } from "../metric-lengths/proof.mts";

export const states = ["empty", "filled", "idle", "disabled"];
export const amounts = ["default", "6", "10"];
function rows(sdk: string, out: string, w: number, h: number, z: number, state: string) {
  const focused = state === "empty" || state === "filled";
  const key = w + "x" + h + "/" + z;
  const dir = join(sdk, key);
  const side = (mode: string, name: string) => join(out, mode, key, name + ".png");
  const normal = readPng(join(dir, state + "-default.png"));
  const old = readPng(side("before", state + "-default"));
  const base = readPng(side("after", state + "-default"));
  assert.equal(different(old, base).count, 0);
  return amounts.map((amount) => {
    const name = state + "-" + amount;
    const expected = read(join(dir, name + ".geometry.json"));
    const width = amount === "default" ? 2 : Number(amount);
    assert.equal(expected.width, width);
    assert.equal(expected.cursor[2], width);
    const native = readPng(join(dir, name + ".png"));
    assert.deepEqual([native.width, native.height], [w * z, h * z]);
    const before = readPng(side("before", name));
    const after = readPng(side("after", name));
    const report = (mode: string): Report => read(side(mode, name) + ".json");
    const prior = report("before"),
      now = report("after");
    for (const r of [prior, now]) {
      ready(r);
      const parts = r.boxes.filter((box) => box.id.endsWith("-caret"));
      assert.equal(parts.length, focused ? 1 : 0);
      if (focused)
        assert.deepEqual(
          [parts[0].width, parts[0].height],
          [r === prior ? 2 : width, expected.cursor[3]],
        );
    }
    assert.deepEqual(prior.texts, now.texts);
    assert.deepEqual(
      prior.boxes,
      now.boxes.map((box) => (box.id.endsWith("-caret") ? { ...box, width: 2 } : box)),
    );
    const initial = different(native, before),
      result = different(native, after);
    const changed = different(before, after).count;
    assert.equal(different(old, before).count, 0);
    assert.equal(changed, focused ? (width - 2) * expected.cursor[3] * z * z : 0);
    assert.equal(different(normal, native).count, changed);
    assert.equal(different(base, after).count, changed);
    if (state === "empty") assert.equal(result.count, 0);
    if (changed) assert.ok(result.count < initial.count);
    else assert.deepEqual(result, initial);
    return { w, h, z, state, amount, initial, result, changed };
  });
}
export function scores(sdk: string, out: string) {
  return sizes.flatMap(([w, h]) =>
    [1, 2].flatMap((z) => states.flatMap((state) => rows(sdk, out, w, h, z, state))),
  );
}
