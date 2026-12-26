// Audit comparison output for the two text hosts. Every omission must match
// a model with exactly the target cell removed and an independently drawn
// control. Count all text pixels, including antialiasing at their original coordinates.
import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import { isDeepStrictEqual } from "node:util";
import { drawInDui } from "./chrome-models.mjs";
import { exactMarks } from "./picture-diff.mjs";
import { readProofs, withoutCell } from "./platform-proofs.mjs";
import { readPng } from "./png.mjs";

const [folder, host] = process.argv.slice(2);
const apple = host === "appkit-values-truncation";
assert.ok(apple || host === "flutter-text-mask");
const cell = apple ? "style.truncationPosition=end" : "style.textMask=text";
const balanced = "middle-balanced";
const middleCell = `style.truncationPosition=${balanced}`;
const series = {};
const middle = {};
const read = (file) => JSON.parse(fs.readFileSync(file, "utf8"));
const rgb = (a, b) => exactMarks(a, b, 2).reduce((n, bit) => n + bit, 0);

function picture(file, width, height) {
  const image = readPng(file);
  assert.equal(image.width, width);
  assert.equal(image.height, height);
  if (image.channels === 4) {
    for (let at = 3; at < image.pixels.length; at += 4)
      if (image.pixels[at] !== 255) assert.fail(`unexpected transparency in ${file}`);
  }
  return image;
}

function withoutTarget(model, id) {
  const target = apple && id.endsWith("-middle") ? middleCell : cell;
  const expected = structuredClone(model);
  for (const component of expected.components) component.root = withoutCell(component.root, target);
  assert.notDeepEqual(expected, model);
  return expected;
}

// The ledger redraws equal pictures only. Also measure the nonmatching
// controls, separately, without giving them credit in the ledger.
async function drawDiagnostics(dir, rows, scale) {
  const files = [];
  const out = path.join(dir, "diagnostic");
  fs.mkdirSync(out, { recursive: true });
  for (const { id, verdict } of rows) {
    if (verdict === "equal") continue;
    const model = read(path.join(dir, "expanded", id + "-light.json"));
    const file = path.join(out, id + ".json");
    fs.writeFileSync(file, JSON.stringify(withoutTarget(model, id)));
    const width = Number(id.split("-")[0]);
    files.push([file, path.join(out, id + ".png"), width, width === 390 ? 844 : 920, scale, scale].join("\t"));
  }
  if (!files.length) return;
  const list = path.join(out, "dui.tsv");
  fs.writeFileSync(list, files.join("\n"));
  await drawInDui(list);
}

function omission(dir, model, row) {
  const expected = withoutTarget(model, row.id);
  if (row.verdict !== "equal") {
    const file = path.join(dir, "diagnostic", row.id);
    assert.deepEqual(read(file + ".json"), expected);
    return file + ".png";
  }
  dir = path.join(dir, "without");
  for (const file of fs.readdirSync(dir).filter((name) => /^\d+\.json$/.test(name))) {
    if (isDeepStrictEqual(read(path.join(dir, file)), expected)) return path.join(dir, file.replace(/json$/, "png"));
  }
  assert.fail(`no exact omission for ${model.components[0].id}`);
}

function check(dir, rows, width, height, scale, suffix) {
  const name = (state) => `${width}${suffix}-${state}`;
  const base = apple ? "middle" : "plain";
  const image = (file) => picture(file, width * scale, height * scale);
  const reference = (state) => image(path.join(folder, host, "pictures", `${name(state)}-light@${scale}x.png`));
  const output = (state) => path.join(dir, "dui", `${name(state)}-light.png`);
  const before = image(output(base));
  const original = reference(base);
  for (const state of apple ? [base, "end", "reset"] : [base, "star", "hash"]) {
    const id = name(state);
    const row = rows.find((item) => item.id === id);
    const report = read(output(state) + ".json");
    const model = read(path.join(dir, "expanded", id + "-light.json"));
    const actual = image(output(state));
    const official = reference(state);
    const values = [];
    const fields = [];
    function visit(node) {
      if (node.tag === "input") fields.push(node.props.value.value);
      for (const item of node.style ?? []) if (item.property === (apple ? "truncationPosition" : "textMask")) values.push(item.value.value);
      for (const child of node.children ?? []) visit(child);
    }
    visit(model.components[0].root);
    const line = report.texts.map((item) => item.text).join("");
    const stats = [id, scale, row.verdict, rgb(actual, official), rgb(official, original), rgb(actual, before), row.pixels, row.text, JSON.stringify(values), line || "-"];
    assert.deepEqual(row.open, []);
    assert.deepEqual(row.unrenderable, []);
    assert.equal(row.skipped, 0);
    assert.deepEqual(report.unresolved, []);
    assert.deepEqual(report.unrenderable, []);
    if (apple) {
      assert.ok(line.includes("…"));
      assert.deepEqual(values, state === "reset" ? [balanced, "end"] : [state === base ? balanced : state]);
    } else {
      // GPUI paints the editable field through its input control. It does not
      // expose the password in the text-fragment report.
      assert.deepEqual(fields, ["Lantern42"]);
      const mark = state === "star" ? "*" : "#";
      assert.deepEqual(values, state === base ? [] : ['"•"', JSON.stringify(mark)]);
      assert.ok(!line.includes("Lantern42") || state === base);
    }
    if (row.verdict !== "equal") process.exitCode = 2;
    if (apple || state !== base) {
      const file = omission(dir, model, row);
      const diagnostic = read(file + ".json");
      assert.deepEqual(diagnostic.unresolved, []);
      assert.deepEqual(diagnostic.unrenderable, []);
      const removed = image(file);
      const standalone = apple && state === "end";
      const control = state === base ? image(output("end")) : standalone ? actual : before;
      assert.ok(removed.pixels.equals(control.pixels), id);
      if (state === base) {
        assert.ok(rgb(official, reference("end")) > 0);
      } else {
        assert.ok(stats[4] > 0 && stats[5] > 0);
      }
      const changed = rgb(removed, actual);
      if (!standalone) {
        assert.ok(changed > 0, id);
        const results = state === base ? middle : series;
        results[`${id}@${scale}x`] = row.verdict;
      }
      stats.push(changed, rgb(removed, official));
    }
    if (apple && state === "reset") {
      assert.equal(rgb(official, reference("end")), 0);
      assert.equal(rgb(actual, image(output("end"))), 0);
    }
    if (!apple && state === base) stats.push("-", "-");
    console.log(stats.join("\t"));
  }
}

console.log("sample\tscale\tverdict\tRGB>2\tSDK change\tGPUI change\tcomparator\ttext\tvalues\tpainted\tomission change\tomission vs SDK");
for (const scale of [1, 2]) {
  const dir = path.resolve(folder, `${host}-${scale}x`);
  const rows = read(path.join(folder, `${host}-${scale}.json`));
  assert.equal(rows.length, apple ? 12 : 6);
  if (apple && process.argv.includes("--draw-omissions")) await drawDiagnostics(dir, rows, scale);
  for (const suffix of apple ? ["", "-columns"] : [""]) {
    check(dir, rows, 390, 844, scale, suffix);
    check(dir, rows, 1440, 920, scale, suffix);
  }
}

// A whole series of independent effective controls qualifies a host finding.
// The default-only control stays in the report, with zero omission change.
const required = readProofs().series;
assert.deepEqual(series, required[`${host} ${cell}`]);
if (apple) assert.deepEqual(middle, required[`${host} ${middleCell}`]);
