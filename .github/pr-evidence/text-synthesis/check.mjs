import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";

function table(file) {
  const [header, ...data] = fs
    .readFileSync(path.join(process.argv[2] ?? import.meta.dirname, file + ".tsv"), "utf8")
    .trimEnd()
    .split("\n");
  const keys = header.split("\t");
  return data.map((row) => {
    const parts = row.split("\t");
    assert.equal(parts.length, keys.length, row);
    return Object.fromEntries(keys.map((key, i) => [key, parts[i]]));
  });
}
const screens = table("screens"),
  rows = table("rows"),
  native = table("native");
assert.equal(screens.length, 30);
assert.equal(rows.length, 360);
assert.equal(native.length, 32);
for (const width of ["390", "1440"]) {
  for (const [kind, axis] of [
    ["bold", "Weight"],
    ["italic", "Style"],
  ]) {
    const other = axis === "Weight" ? "Style" : "Weight";
    const request = axis.toLowerCase();
    for (const family of ["solo", "complete"]) {
      const page = family + "-" + kind;
      const screen = screens.find((s) => s.width === width && s.page === page);
      assert.equal(screen.obliqueOnly, "false", "Recheck the browser support baseline");
      assert.equal(screen.marks24, "0", page);
      assert.equal(
        screen.loaded,
        family === "solo"
          ? "Solo/400/normal"
          : kind === "bold"
            ? "Complete/700/normal"
            : "Complete/400/italic",
      );
      const cases = rows.filter((r) => r.page === page && r.width === width);
      assert.equal(cases.length, 12);
      for (const r of cases) {
        const label = page + " " + r.control;
        assert.equal(r.chromeY, r.gpuiY, label);
        assert.equal(r.chromeWidth, r.gpuiWidth, label);
        if (r.control === "oblique-only") continue;
        for (const field of [axis, other]) {
          const expected = r["chrome" + field];
          assert.equal(r["model" + field], r.control === "omitted" ? "-" : expected, label);
          assert.equal(r["layout" + field], String(expected === "auto"), label);
        }
        const active =
          family === "solo" &&
          ["disabled", request, request + "-reset", "initial"].includes(r.control);
        assert.equal(+r.chromeEffect > 0, active, label);
        assert.equal(+r.gpuiEffect > 0, active, label);
        if (r.control === request) {
          assert.equal(+r["drop" + axis + "Marks24"] > 8, family === "solo", label);
          assert.equal(+r["drop" + other], 0, label);
        }
      }
    }
  }
}
for (const item of native) {
  const key = item.case + " " + item.scene + " " + item.scale;
  assert.equal(item.extentDelta390, "0", key);
  assert.equal(item.extentDelta1440, "0", key);
  if (item.scale === "2") assert.equal(item.verdict, "equal", key);
  assert.equal(+item.originalVsNone > 0, !item.case.endsWith("_none"), key);
  assert.equal(+item.gpuiVsNone > 0, !item.case.endsWith("_none"), key);
  assert.equal(+item.removal > 0, item.cell.endsWith("=none"), key);
}
console.log(
  "Checked real and synthesized faces, independent permissions, resets and Compose removals.",
);
