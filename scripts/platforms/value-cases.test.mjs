import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { cases } from "./value-cases/index.mjs";

const read = (path) => readFileSync(new URL(`../../${path}`, import.meta.url), "utf8");

test("every known difference of a value case is in the list of the docs, and every case is recorded", () => {
  const listed = [...read("docs/en/platform-inventory.md").matchAll(/^\| `([\w-]+)` \| (host|dui) \| \d+ \| /gm)].map(([, name, side]) => [name, side]);
  const known = Object.values(cases).flatMap(Object.entries).filter(([, { gap }]) => gap);
  assert.deepEqual(listed, known.map(([name, { gap }]) => [name, gap.of]));
  for (const [host, own] of Object.entries(cases)) {
    const measured = JSON.parse(read(`rules/controls/measured/${host}-values.v1.json`)).cases;
    assert.deepEqual(Object.entries(measured).map(([name, { size, gap }]) => [name, size, gap]), Object.entries(own).map(([name, { size, gap }]) => [name, size, gap]));
  }
});
