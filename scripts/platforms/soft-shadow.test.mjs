import assert from "node:assert/strict";
import { test } from "node:test";
import { shadowOf } from "./soft-shadow.mjs";

test("a wide shadow is found from its own profile", () => {
  // A slab from 0 to 40, down 4, deviation 8, alpha 0.2: at the middle of its lower edge the
  // blur covers half, and 8 points on, one deviation, 15.9 %.
  const at = (y, dark) => ({ y, dark: dark * 0.2 });
  const profile = [at(44, 0.5), at(52, 0.158655), at(60, 0.02275), at(4, 0.5), at(-4, 0.158655)];
  assert.deepEqual(shadowOf(profile, { top: 0, bottom: 40 }), { down: 4, blur: 16, alpha: 0.2 });
});
