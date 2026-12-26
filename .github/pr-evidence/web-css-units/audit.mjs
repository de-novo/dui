// Compare only declarations that changed between two valid pixel controls.
// A single authored shorthand can change several IDs. Logical aliases and
// equivalent spellings of the same value count only once per model property.
import fs from "node:fs";
import { join } from "node:path";
import assert from "node:assert/strict";
const [log, host, out] = process.argv.slice(2);
const read = (f) => JSON.parse(fs.readFileSync(f));
const cells = new Set(read("rules/render/web.json").cells.map((r) => r.cell));
const winners = new Map(),
  companions = new Map();
for (const line of fs.readFileSync(log, "utf8").split("\n")) {
  const match = line.match(/length-(evidence|companion) (\{.+\})$/);
  if (!match) continue;
  const row = JSON.parse(match[2]);
  const map = match[1] === "evidence" ? winners : companions;
  assert.ok(!map.has(row.css), row.css);
  map.set(row.css, row);
}
const forms = [".25in", ".635cm", "6.35mm", "25.4Q", "1.5pc", "2.4e1PX"];
const reference = [...winners.values()].filter((r) =>
  r.matches.includes("24px"),
);
assert.equal(winners.size, 154);
assert.equal(reference.length, 138);
assert.equal(companions.size, 16);
const table = [
  [
    "css_property",
    "context",
    "css_value_template",
    "matched_tokens",
    "changed_properties",
    "value_ids",
    "exclusions",
  ],
];
const mapping = new Map(),
  ids = new Map(),
  details = [];
const map = (index, key, value) => {
  if (!index.has(key)) index.set(key, new Set());
  index.get(key).add(value);
};
function valueId(prop, v) {
  const kind =
    {
      length: "length:" + v.unit,
      tracks: "tracks:length",
      position: "position:length",
      transforms: "transforms:translate",
      clipShape: "clipShape:inset",
      filters: "filters:blur",
      keyword: prop === "boxShadow" ? "text" : v.value,
    }[v.kind] ?? v.kind;
  const id = "style." + prop + "=" + kind;
  return cells.has(id) ? id : null;
}
for (const [name, original] of winners) {
  const r = companions.get(name) ?? original;
  assert.deepEqual(r.matches, ["24px", ...forms], name);
  assert.notDeepEqual(r.target, r.control, name);
  assert.notDeepEqual(r.target, r.invalid, name);
  assert.equal(companions.has(name), !original.matches.length, name);
  const notes = [],
    props = new Set(),
    values = new Set();
  const controls = new Map(r.control);
  for (const [p, v] of r.target) {
    if (JSON.stringify(v) === JSON.stringify(controls.get(p))) continue;
    if (p === "fontVariationAxes") {
      notes.push("derived optical sizing");
      continue;
    }
    const id = valueId(p, v);
    map(mapping, p, name);
    props.add(p);
    if (id) {
      map(ids, id, name);
      values.add(id);
    } else notes.push("no registered ID for " + p + "/" + v.kind);
    details.push([name, p, JSON.stringify(v), JSON.stringify(controls.get(p))]);
  }
  assert.ok(props.size, name);
  table.push([
    name,
    r.context || "-",
    r.template,
    r.matches.join(" "),
    [...props].sort().join(" "),
    [...values].sort().join(" "),
    notes.join(", ") || "-",
  ]);
}
fs.mkdirSync(out, { recursive: true });
function write(name, rows) {
  fs.writeFileSync(
    join(out, name + ".tsv"),
    rows.map((r) => r.join("\t")).join("\n") + "\n",
  );
}
write("inputs", table);
write("winners", [["css_property", "property", "24px", "8px"], ...details]);
for (const [key, index] of [
  ["properties", mapping],
  ["values", ids],
])
  write(key, [
    [key, "css_inputs"],
    ...[...index.keys()]
      .sort()
      .map((id) => [id, [...index.get(id)].sort().join(" ")]),
  ]);
console.log(
  "CSS",
  winners.size,
  "distinct bare controls",
  reference.length,
  "context rows",
  companions.size,
  "model properties",
  mapping.size,
  "registered values",
  ids.size,
);
const results = [
  [
    "width",
    "property",
    "token",
    "before",
    "winner",
    "pixel_control",
    "wrong",
    "status",
  ],
];
for (const width of [390, 1440]) {
  const measured = read(join(host, width + ".json"));
  assert.equal(measured.dpr, 1);
  assert.equal(measured.observations.length, winners.size);
  const statuses = new Map();
  for (const r of measured.observations) {
    assert.ok(winners.has(r.name));
    const [[, ok, px], ...rest] = r.records;
    const [, accepted, invalid] = rest.pop();
    const [, other, wrong] = rest.pop();
    assert.ok(ok && other && !accepted);
    assert.equal(invalid, r.before);
    assert.equal(r.before, r.removed);
    assert.ok(px && px !== wrong && px !== r.before, r.name);
    assert.deepEqual(
      rest.map((row) => row[0]),
      forms,
    );
    for (const [token, supported, computed] of rest) {
      assert.ok(
        supported && computed !== wrong && computed !== r.before,
        r.name,
      );
      let status = computed === px ? "equal" : "different";
      if (
        status === "different" &&
        ["background-image", "mask-image"].includes(r.name)
      )
        status = "gradient unit retained";
      if (status === "different") {
        assert.equal(r.name, "outline-offset");
        assert.ok(["6.35mm", "25.4Q"].includes(token));
        assert.equal(computed, "23px");
      }
      results.push([
        width,
        r.name,
        token,
        r.before,
        computed,
        px,
        wrong,
        status,
      ]);
      statuses.set(status, (statuses.get(status) ?? 0) + 1);
    }
  }
  console.log(width, Object.fromEntries(statuses));
  assert.deepEqual(Object.fromEntries(statuses), {
    equal: 912,
    different: 2,
    "gradient unit retained": 10,
  });
}
write("computed", results);
