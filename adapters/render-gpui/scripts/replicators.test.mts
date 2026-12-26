import assert from "node:assert/strict";
import test from "node:test";
import { changed, samples, validate } from "./replicators.mts";

test("all four measured views are mandatory and bound to the right controls", () => {
  validate(samples());
  for (const damage of [
    "missing",
    "duplicate",
    "wrong width",
    "one scale",
    "swapped",
    "wrong control",
  ]) {
    const data = samples();
    const [first, second] = data.views;
    switch (damage) {
      case "missing":
        data.views.pop();
        break;
      case "duplicate":
        data.views[1] = first;
        break;
      case "one scale":
        data.views = data.views.filter((v) => v.scale === 1);
        break;
      case "wrong width":
        first.width++;
        break;
      case "swapped":
        [first.rgba, second.rgba] = [second.rgba, first.rgba];
        break;
      case "wrong control":
        first.rgba.nested = first.rgba.mixed;
        break;
    }
    assert.throws(() => validate(data), damage);
  }
});
test("the change covers all copies and nothing outside them", () => {
  const input = samples().inputs.nested;
  const view = { width: 390, scale: 1 };
  const before = Buffer.alloc(390 * 844 * 4);
  const after = Buffer.from(before);
  for (let i = 0; i < 4; i++)
    for (const y of [44, 100])
      for (let j = 0; j < 48; j++) {
        const offset = ((y + 8 * i + j) * 390 + 36 + 80 * i) * 4;
        after.fill(1, offset, offset + 64 * 4);
      }
  changed(before, after, input, view);
  assert.throws(() => changed(before, before, input, view), /unchanged tile/);
  after[0] = 1;
  assert.throws(() => changed(before, after, input, view), /outside/);
  after.fill(0, ((44 + 24) * 390 + 276) * 4, ((44 + 24) * 390 + 277) * 4);
  assert.throws(() => changed(before, after, input, view), /unchanged tile/);
});
