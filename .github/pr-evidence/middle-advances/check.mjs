import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import { pathToFileURL } from "node:url";

const tools = pathToFileURL(path.resolve("adapters/render-gpui/scripts") + "/");
const { readPng } = await import(new URL("png.mjs", tools));
const { exactMarks, marks } = await import(new URL("picture-diff.mjs", tools));
const out = process.argv[2];
const read = f => JSON.parse(fs.readFileSync(f, "utf8"));
const facts = read(out + "/sdk/runs.json");
const rows = [];
const changes = [];
const regressions = [];
const sum = xs => xs.reduce((a, b) => a + b, 0);
const clusters = new Intl.Segmenter("en", { granularity: "grapheme" });

// Check the original glyph, face and advance at each retained UTF-16 index.
// Matching by the text alone is ambiguous for repeated sequences.
function retained({ original, visible, text }) {
  const starts = new Set([...clusters.segment(text)].map(x => x.index));
  starts.add(text.length);
  const glyphs = run => run.indices.map((index, i) =>
    [index, run.face, run.glyphs[i], run.advances[i]]);
  const source = original.flatMap(glyphs);
  for (const run of visible.filter(run => !run.marker)) {
    const [start, length] = run.range;
    assert.equal(run.text, text.slice(start, start + length));
    assert(starts.has(start) && starts.has(start + length));
    assert.deepEqual(glyphs(run), source.filter(([i]) => start <= i && i < start + length));
  }
}

function groups(visible) {
  const pieces = [];
  for (const run of visible) {
    const last = pieces.at(-1);
    if (!last || last.marker || run.marker) {
      pieces.push({ marker: run.marker, text: run.text, x: run.x[0], width: run.width });
    } else {
      last.width += run.width;
      last.text += run.text;
    }
  }
  return pieces;
}

function checkPicture(sdk, file) {
  const current = readPng(file);
  assert.equal(current.width, sdk.width);
  assert.equal(current.height, sdk.height);
  return [sum(exactMarks(current, sdk, 2)), sum(marks(current, sdk, 24))];
}

for (const test of facts) {
  retained(test);
  const { id, name, visible, advance } = test;
  const expected = groups(visible);
  const text = expected.map(r => r.text).join("");
  const isMiddle = expected.length === 3;
  for (const scale of [1, 2]) {
    const png = stage => out + "/" + stage + "/" + id + "-" + scale + ".png";
    const sdk = readPng(png("sdk"));
    assert.deepEqual([sdk.width, sdk.height], [test.width * scale, test.height * scale]);
    const before = read(png("before") + ".json");
    const after = read(png("after") + ".json");
    const equal = fs.readFileSync(png("before")).equals(fs.readFileSync(png("after")));
    // Each box embeds a second copy of its fragment positions. Check it against
    // the corresponding report, preserving all other fields across revisions.
    function boxes(report) {
      return report.boxes.map(box => {
        if (!box.textLines) return box;
        assert.deepEqual(box.textLines.map(t => [box.x+t.x, t.width]),
          report.texts.map(t => [t.x, t.width]));
        return { ...box, textLines: box.textLines.map(({x, width, ...line}) => line) };
      });
    }
    assert.deepEqual(boxes(before), boxes(after));
    const fixed = report => report.texts.map(({ node, text, y, height }) => [node, text, y, height]);
    assert.deepEqual(fixed(before), fixed(after));
    assert.deepEqual(before.unrenderable, after.unrenderable);
    assert.deepEqual(before.unresolved, after.unresolved);
    if (isMiddle) {
      const [head, marker, tail] = after.texts;
      const [oldHead, oldMarker, oldTail] = before.texts;
      const up = value => Math.ceil(value * 64 - 0.001) / 64;
      assert.equal(oldHead.width, up(head.width));
      assert.equal(oldMarker.width, up(marker.width));
      assert.equal(oldTail.width, tail.width);
      assert.equal(head.x, oldHead.x);
      assert.equal(marker.x, head.x + head.width);
      assert.equal(tail.x, marker.x + marker.width);
      changes.push([id, scale, oldHead.width - head.width, oldMarker.width - marker.width,
        oldTail.width - tail.width, oldTail.x - tail.x]);
    }
    if (!isMiddle) {
      assert.deepEqual(before, after);
      assert(equal);
    }
    for (const [stage, report] of [["before", before], ["after", after]]) {
      const { texts } = report;
      const actual = texts.map(t => t.text).join("");
      const widths = texts.map(t => t.width);
      const origins = texts.map(t => t.x - 32);
      const sameRun = texts.length === expected.length && texts.every((t, i) =>
        t.text === expected[i].text && widths[i] === expected[i].width && origins[i] === expected[i].x);
      const total = sum(widths);
      if (stage === "after") {
        assert.equal(actual, text);
        const asFloats = sum(visible.map(r => sum(r.advances.map(Math.fround))));
        assert.equal(total, asFloats);
        if (total !== advance) console.error(id, scale, "SDK advance mismatch", total - advance);
      }
      if (stage === "after" && name === "middle") {
        assert.equal(total, advance);
        assert.equal(actual, text);
        assert(sameRun);
      }
      rows.push([id,scale,stage,actual === text,sameRun,advance,total,total - advance,
        ...checkPicture(sdk,png(stage)),equal,widths.join(","),origins.join(","),actual,text]);
    }
    const [old, current] = rows.slice(-2);
    if (current[8] > old[8] || current[9] > old[9]) {
      regressions.push([id, scale, current[8] - old[8], current[9] - old[9]]);
    }
  }
}
const header = "case scale stage textMatch runsMatch sdkWidth width delta exact2 marks24 pngUnchanged widths origins actual sdk";
fs.writeFileSync(out + "/checks.tsv", [header.replaceAll(" ","\t"), ...rows.map(r => r.join("\t"))].join("\n") + "\n");
fs.writeFileSync(out + "/rounding.tsv",
  ["case\tscale\theadExtra\tmarkerExtra\ttailExtra\ttailOriginExtra", ...changes.map(r => r.join("\t"))].join("\n") + "\n");
for (const phase of ["before", "after"]) {
  const subset = rows.filter(r => r[2] === phase);
  console.log(phase, {
    cases: subset.length,
    sameText: subset.filter(r => r[3]).length,
    sameRuns: subset.filter(r => r[4]).length,
    sameAdvance: subset.filter(r => r[7] === 0).length,
    exact2: sum(subset.map(r => r[8])),
    marks24: sum(subset.map(r => r[9])),
    samePNG: subset.filter(r => r[10]).length,
  });
}
if (regressions.length) console.error("Case, scale and changes in exact2 and marks24", regressions);
if (regressions.length || rows.some(r => r[2] === "after" && !r[4])) process.exitCode = 1;
