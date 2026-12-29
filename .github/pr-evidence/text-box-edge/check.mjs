import assert from "node:assert/strict";
import fs from "node:fs";
import { readPng } from "../../../adapters/render-gpui/scripts/png.mjs";
import { exactMarks, marks } from "../../../adapters/render-gpui/scripts/picture-diff.mjs";

// No arguments checks the committed measurements and original PNGs. A path
// checks a fresh replay against its own browser reference.
const replay = process.argv[2];
const dir = replay ?? import.meta.dirname;
const groups = JSON.parse(fs.readFileSync(dir + "/groups.json"));
function table(name) {
  const [head, ...rows] = fs
    .readFileSync(dir + "/" + name + ".tsv", "utf8")
    .trimEnd()
    .split("\n");
  const keys = head.split("\t");
  return rows.map((line) => {
    const parts = line.split("\t");
    assert.equal(parts.length, keys.length);
    return Object.fromEntries(keys.map((key, i) => [key, parts[i]]));
  });
}
const count = (mask) => mask.reduce((sum, pixel) => sum + pixel, 0);
for (const stage of replay ? ["after"] : ["before", "after"]) {
  const prefix = replay ? "" : stage + "-";
  const rows = table(prefix + "rows"),
    screens = table(prefix + "screens");
  assert.equal(screens.length, 10);
  assert.equal(rows.length, 80);
  for (const [width, height] of [
    [390, 844],
    [1440, 920],
  ]) {
    for (const [group, controls] of Object.entries(groups)) {
      const label = stage + " " + group + " " + width;
      const match = (r) => r.group === group && +r.width === width;
      const screen = screens.find(match);
      const cases = rows.filter(match);
      assert.deepEqual(
        cases.map((r) => r.control),
        controls.map((c) => c[0]),
        label,
      );
      const [a, b] = ["chrome", stage].map((tag) =>
        readPng(
          replay
            ? dir +
                "/" +
                width +
                "/" +
                (tag === "chrome" ? "original" : "gpui") +
                "/" +
                group +
                ".png"
            : dir + "/" + width + "x" + height + "/" + group + "-" + tag + ".png",
        ),
      );
      for (const image of [a, b])
        assert.deepEqual([image.width, image.height], [width, height], label);
      const raw = exactMarks(a, b, 0),
        fixed = exactMarks(a, b, 24),
        nearby = marks(a, b, 24);
      for (const [key, mask] of [
        ["raw", raw],
        ["exact24", fixed],
        ["marks24", nearby],
      ]) {
        assert.equal(count(mask), +screen[key], label);
        for (const [i, r] of cases.entries()) {
          assert.equal(+r.y, 16 + i * 100, label);
          const start = (+r.y - 10) * width;
          assert.equal(
            count(mask.subarray(start, start + 100 * width)),
            +r[key],
            label + " " + r.control,
          );
        }
      }
      if (stage === "after" && !replay) {
        const prior = readPng(dir + "/" + width + "x" + height + "/" + group + "-before.png");
        const changed = exactMarks(prior, b, 0);
        const baseline = table("before-rows").filter(match);
        for (const [i, r] of cases.entries()) {
          const old = baseline[i];
          const start = (+r.y - 10) * width;
          assert.equal(old.control, r.control, label);
          assert.equal(old.chromeHeight, r.chromeHeight, label);
          assert.equal(
            changed.subarray(start, start + 100 * width).some(Boolean),
            old.gpuiHeight !== r.chromeHeight,
            label + " " + r.control,
          );
        }
      }
      if (stage === "after") {
        for (const r of cases) {
          assert.equal(+r.gpuiHeight, +r.chromeHeight, label + " " + r.control);
          assert.equal(+r.followingY, +r.y + +r.chromeHeight, label + " " + r.control);
        }
        assert.equal(+screen.marks24, 0, label);
      }
    }
  }
}
console.log(
  "Checked section and following box positions and the original pictures at both widths.",
);
