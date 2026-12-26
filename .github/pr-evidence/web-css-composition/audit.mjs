// Compare a fresh, generated matrix against the frozen input inventory.
import assert from "node:assert/strict";
import fs from "node:fs";

const read = (file) => JSON.parse(fs.readFileSync(file, "utf8"));
const before = read(process.argv[2]);
const after = read(process.argv[3] ?? "rules/support-matrix.v1.json");
const links = new Map([
  ["-webkit-mask-position-x", "maskLayers"],
  ["-webkit-mask-position-y", "maskLayers"],
  ["-webkit-perspective-origin-x", "perspectiveOriginX"],
  ["-webkit-perspective-origin-y", "perspectiveOriginY"],
  ["view-transition-name", "isolation"],
]);
const gaps = (m) => new Set(m.styleGaps.map((r) => r.cssProperty));
const original = gaps(before);
const remaining = gaps(after);
const owners = (m, input) =>
  m.modelProperties
    .filter((p) => p.effectiveChromeCssInputNames.includes(input))
    .map((p) => p.property);
for (const [input, property] of links) {
  assert.ok(original.has(input), input);
  assert.deepEqual(owners(before, input), [], input);
  assert.deepEqual(owners(after, input), [property], input);
  assert.ok(!remaining.has(input), input);
}
const linked = [...original].filter((n) => !remaining.has(n));
const lost = [...remaining].filter((n) => !original.has(n));
console.log(
  JSON.stringify({ linked, lost, remaining: [...remaining] }, null, 2),
);
assert.deepEqual(lost, []);
assert.deepEqual(linked.sort(), [...links.keys()].sort());
