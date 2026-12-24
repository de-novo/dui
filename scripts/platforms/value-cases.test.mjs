import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { cases } from "./value-cases/index.mjs";

const read = (path) => readFileSync(new URL(`../../${path}`, import.meta.url), "utf8");

test("every known difference of a value case is in the list of the docs, and every case is recorded", () => {
  // A row names every case that shows the same difference.
  const rows = [...read("docs/en/platform-inventory.md").matchAll(/^\| ((?:`[\w-]+`(?:, )?)+) \| (host|dui) \| \d+(?: to \d+)? \| (.+) \|$/gm)];
  const listed = rows.flatMap(([, names, side]) => names.split(", ").map((name) => `${name.slice(1, -1)} ${side}`));
  const known = Object.values(cases).flatMap(Object.entries).filter(([, { gap }]) => gap);
  assert.deepEqual(listed.sort(), known.map(([name, { gap }]) => `${name} ${gap.of}`).sort());
  for (const [host, own] of Object.entries(cases)) {
    const measured = JSON.parse(read(`rules/controls/measured/${host}-values.v1.json`)).cases;
    assert.deepEqual(Object.entries(measured).map(([name, { size, gap }]) => [name, size, gap]), Object.entries(own).map(([name, { size, gap }]) => [name, size, gap]));
  }
});
