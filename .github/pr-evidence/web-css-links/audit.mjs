import fs from "node:fs";
import assert from "node:assert/strict";
import { join } from "node:path";
import { readPng } from "../../../adapters/render-gpui/scripts/png.mjs";
import { exactMarks } from "../../../adapters/render-gpui/scripts/picture-diff.mjs";
const out = process.argv[2];
const read = (name) => JSON.parse(fs.readFileSync(name));
const write = (key, rows) =>
  fs.writeFileSync(
    join(out, key + ".tsv"),
    rows.map((r) => r.join("\t")).join("\n") + "\n",
  );
const probes = fs
  .readFileSync(join(out, "scan.log"), "utf8")
  .split("\n")
  .flatMap((line) => {
    const m = line.match(/input (\{.+\})$/);
    return m ? [JSON.parse(m[1])] : [];
  });
const registered = new Set(
  read("rules/render/web.json").cells.map((c) => c.cell),
);
const cells = new Map(),
  names = new Set(),
  properties = new Set();
const winners = [
  [
    "case",
    "phase",
    "css",
    "property",
    "value_id",
    "concrete",
    "stylesheet",
    "start",
    "end",
  ],
];
for (const r of probes) {
  assert.deepEqual(r.issues, []);
  assert.deepEqual(r.unmodeled, []);
  const declarations = r.style.filter(
    (d) =>
      d.property === r.model ||
      (r.model.startsWith("scroll") &&
        d.property.startsWith("scroll") &&
        d.from.text.startsWith(r.input + ":")) ||
      (r.id === "clamp" && d.property === "blockEllipsis"),
  );
  assert.equal(declarations.length, r.model === "whiteSpace" ? 1 : 2);
  for (const { property, value: v, from } of declarations) {
    const id =
      "style." +
      property +
      "=" +
      (v.kind === "length"
        ? "length:" + v.unit
        : v.kind === "keyword"
          ? v.value
          : v.kind);
    assert.ok(registered.has(id), id);
    assert.equal(
      r.css.slice(from.location.start, from.location.end),
      from.text,
    );
    winners.push([
      r.id,
      r.phase,
      r.input,
      property,
      id,
      v.value,
      from.text,
      from.location.start,
      from.location.end,
    ]);
    if (!cells.has(id)) cells.set(id, new Set());
    cells.get(id).add(r.id);
    properties.add(property);
    names.add(r.input);
  }
}
write("winners", winners);
write("values", [
  ["value_id", "cases"],
  ...[...cells.keys()].sort().map((k) => [k, [...cells.get(k)].join(" ")]),
]);
console.log(
  "input names",
  names.size,
  "model properties",
  properties.size,
  "existing value IDs",
  cells.size,
);
const report = [
  [
    "width",
    "case",
    "phase",
    "ordinary_diff",
    "raw_gt2",
    "gpui_vs_removed",
    "gpui_vs_wrong",
    "diagnostics",
  ],
];
for (const w of [390, 1440]) {
  const rows = read(join(out, w + ".json.gpui"));
  const png = (kind, key) =>
    readPng(join(out, "gpui-" + w, kind, key + ".png"));
  const delta = (a, b) => exactMarks(a, b, 2).reduce((n, v) => n + v, 0);
  assert.equal(rows.length, 54);
  for (const item of rows) {
    const key = item.name.replace(/\.json$/, "");
    const id = key.slice(0, key.lastIndexOf("-")),
      phase = key.slice(key.lastIndexOf("-") + 1);
    const a = png("dui", item.name);
    const host = png("chrome", item.name);
    const reason = [...item.reported, ...(item.undrawn ?? [])];
    report.push([
      w,
      id,
      phase,
      item.pixels,
      delta(a, host),
      delta(a, png("dui", item.name.replace("-" + phase, "-before"))),
      delta(a, png("dui", item.name.replace("-" + phase, "-wrong"))),
      reason.length ? JSON.stringify(reason) : "-",
    ]);
  }
}
write("gpui", report);
assert.equal(names.size, 7);
assert.equal(properties.size, 11);
assert.equal(cells.size, 18);
for (const [, id, phase, pixels, , removed, wrong, reason] of report.slice(1)) {
  assert.equal(pixels, 0, id);
  assert.equal(reason, "-", id);
  if (phase === "after") assert.ok(removed > 0 && wrong > 0, id);
}
