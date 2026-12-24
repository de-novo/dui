import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { cases } from "./value-cases/index.mjs";

const read = (path) => readFileSync(new URL(`../../${path}`, import.meta.url), "utf8");

test("every known difference of a value case is recorded and in the list of the docs", () => {
  const measured = JSON.parse(read("rules/controls/measured/uikit-values.v1.json")).cases;
  const listed = [...read("docs/en/platform-inventory.md").matchAll(/^\| `([\w-]+)` \| (host|dui) \| \d+ \| /gm)].map(([, name, side]) => [name, side]);
  const known = Object.entries(cases.uikit).filter(([, { gap }]) => gap);
  assert.deepEqual(listed, known.map(([name, { gap }]) => [name, gap.of]));
  for (const [name, { gap }] of known) assert.deepEqual(measured[name].gap, gap);
});
