// Read full --proofs output, SDK facts and reference PNGs. No model or image edits.
// node check-table-stripes.mjs RUNS appkit-values-stripes|swiftui-stripes
// A non-equal host comparison sets exit code 2 after reporting all scenes.
import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import { isDeepStrictEqual } from "node:util";
import { exactMarks } from "./picture-diff.mjs";
import { withoutCell } from "./platform-proofs.mjs";
import { readPng } from "./png.mjs";

const [folder, host] = process.argv.slice(2);
const read = (file) => JSON.parse(fs.readFileSync(file, "utf8"));
const sum = (bytes) => bytes.reduce((n, bit) => n + bit, 0);
const cell = "style.rowStripeColor=none";
const appkit = "appkit-values-stripes";

// Find the redraw by comparing the entire model. In particular, the earlier
// enabled setter must survive the removal of the later disabled setter.
function redraw(dir, model) {
  const expected = structuredClone(model);
  for (const component of expected.components) component.root = withoutCell(component.root, cell);
  const files = fs.readdirSync(dir).filter((file) => /^\d+\.json$/.test(file));
  const match = files.find((file) => isDeepStrictEqual(read(path.join(dir, file)), expected));
  assert.ok(match, "missing reset redraw");
  return readPng(path.join(dir, match.replace(/json$/, "png")));
}

function checkModel(model, state) {
  const table = model.components[0].root.children[0].children[0];
  assert.deepEqual(table.unresolvedStyle ?? [], []);
  const values = table.style.filter((item) => item.property === "rowStripeColor").map((item) => item.value);
  const keywords = { on: ["auto"], off: ["none"], reset: ["auto", "none"] };
  assert.deepEqual(values, keywords[state].map((value) => ({ kind: "keyword", value })));
}

// The public row frames define the phase. Check every pixel including both
// sides of each boundary, the continuation past the last row and the margins.
function checkBands(on, off, sample, scale) {
  const [width, height] = sample.size;
  const rows = sample.root.children.map((child) => child.facts[0][1]);
  assert.ok(rows.length >= 3);
  const pitch = rows[0].height.value;
  assert.ok(pitch > 0);
  rows.forEach((row, index) => {
    assert.equal(row.y.value, index * pitch);
    assert.equal(row.height.value, pitch);
  });
  const mask = exactMarks(on, off, 2);
  let wrong = 0;
  for (let y = 0; y < on.height; y += 1) {
    const top = y / scale - 8;
    const stripe = top >= 0 && top < height && Math.floor(top / pitch) % 2 === 1;
    for (let x = 0; x < on.width; x += 1) {
      const inside = x >= 8 * scale && x < (8 + width) * scale;
      if (mask[y * on.width + x] !== Number(stripe && inside)) wrong += 1;
    }
  }
  assert.equal(wrong, 0, `${wrong} pixels outside the expected band pattern`);
  assert.ok(sum(mask) > 0);
}

function check(width, scene, scale) {
  const id = (state) => `${width}-${scene}-${state}`;
  const source = path.join(folder, host);
  const dir = path.join(folder, `${host}-${scale}x`);
  const { cases } = read(path.join(source, "measured.v1.json"));
  const rows = read(path.join(folder, `${host}-${scale}.json`));
  const native = (state) => readPng(path.join(source, "pictures", `${id(state)}-${scene}@${scale}x.png`));
  const drawn = (state) => readPng(path.join(dir, "dui", `${id(state)}-${scene}.png`));
  const model = (state) => read(path.join(dir, "expanded", `${id(state)}-${scene}.json`));
  const sample = cases[id("on")];
  const measuredRows = sample.root.children.map((row) => row.facts[0][1]);
  const last = measuredRows.at(-1);
  const end = (8 + last.y.value + last.height.value) * scale;
  const compare = (label, a, b, verdict = "") => {
    const mask = exactMarks(a, b, 2);
    const rgb = sum(mask);
    const beyond = sum(mask.subarray(end * a.width));
    let alpha = 0;
    for (let at = 0; at < a.width * a.height; at += 1) {
      if ((a.channels === 4 ? a.pixels[at * 4 + 3] : 255) !== (b.channels === 4 ? b.pixels[at * 4 + 3] : 255)) alpha += 1;
    }
    console.log([host, width, scene, scale, label, rgb, alpha, beyond, verdict || "control"].join("\t"));
    assert.equal(alpha, 0);
    return rgb;
  };
  for (const state of host === appkit ? ["on", "off", "reset"] : ["on", "off"]) {
    const row = rows.find((item) => item.id === id(state));
    const reference = native(state);
    assert.equal(reference.width, width * scale);
    assert.equal(reference.height, (width === 390 ? 844 : 920) * scale);
    assert.equal(cases[id(state)].alternating, state === "on");
    checkModel(model(state), state);
    assert.equal(compare(`${state} GPUI vs host`, drawn(state), reference, row.verdict), row.pixels);
    if (row.verdict !== "equal") process.exitCode = 2;
    assert.deepEqual(row.unrenderable, []);
    assert.equal(row.skipped, 0);
  }
  assert.ok(compare("on vs off host", native("on"), native("off")) > 8);
  assert.ok(compare("on vs off GPUI", drawn("on"), drawn("off")) > 8);
  // Check every real row centre on each side even if the full pictures disagree.
  for (const render of [native, drawn]) {
    const mask = exactMarks(render("on"), render("off"), 2);
    measuredRows.forEach(({ y, height }, index) => {
      const middle = Math.floor((8 + y.value + height.value / 2) * scale);
      assert.equal(mask[middle * width * scale + width * scale / 2], index % 2);
    });
  }
  if (host === appkit) {
    for (const render of [native, drawn]) checkBands(render("on"), render("off"), cases[id("on")], scale);
    assert.equal(compare("reset vs off host", native("reset"), native("off")), 0);
    assert.equal(compare("reset vs off GPUI", drawn("reset"), drawn("off")), 0);
    const without = redraw(path.join(dir, "without"), model("reset"));
    assert.equal(compare("without reset vs on host", without, native("on")), 0);
    assert.ok(compare("without reset vs reset host", without, native("reset")) > 8);
  }
}

assert.ok([appkit, "swiftui-stripes"].includes(host), "expected a table host");
const actual = read(path.join(folder, host, "measured.v1.json"));
const fixture = read(new URL(`../../../rules/controls/measured/${host}.v1.json`, import.meta.url));
assert.deepEqual({ ...actual, source: fixture.source }, fixture);
console.log("host\twidth\tscene\tscale\tcomparison\tRGB>2\talpha\tRGB>2 after rows\tverdict");
for (const width of [390, 1440])
  for (const scene of ["light", "dark"])
    for (const scale of [1, 2]) check(width, scene, scale);
