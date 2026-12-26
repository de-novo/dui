// Keep measured errors and unsupported contexts in the same output as the
// successful controls. No path from these tables writes a support verdict.
import assert from "node:assert/strict";
import fs from "node:fs";
import { join } from "node:path";
import { read } from "../metric-lengths/flutter.mts";
import { units } from "../metric-lengths/proof.mts";
import { sizes } from "../android-lengths/controls.mts";
import { cases, patterns, strokes, widths } from "./controls.mts";
import { stepForms } from "./steps.mts";

type Line = { size: number; advance: number; baseline: number };
type Measurement = { width: number; height: number; lines: Line[]; pixels: number };
type Direct = {
  screen: string;
  z: number;
  name: string;
  metrics: string;
  prior: Measurement;
  after: Measurement;
  changed: number;
  effect: number;
};
type Row = Record<string, string | number | null>;
const [input, output] = process.argv.slice(2);
function csv(name: string, rows: Row[]) {
  const columns = [...new Set(rows.flatMap((r) => Object.keys(r)))];
  const quoted = (value: Row[string]) =>
    /[",\r\n]/.test(String(value))
      ? '"' + String(value).replaceAll('"', '""') + '"'
      : String(value ?? "");
  const lines = rows.map((r) => columns.map((k) => quoted(r[k])).join(","));
  fs.mkdirSync(output, { recursive: true });
  fs.writeFileSync(join(output, name + ".csv"), [columns.join(","), ...lines, ""].join("\n"));
  console.log(name, rows.length);
}
function direct(row: Direct): Row {
  const { screen, z, name, metrics, prior, after, changed, effect } = row;
  if (name.startsWith("invalid_")) {
    assert.match(metrics, /^java.lang.IllegalArgumentException: .*auto-size/i);
    return { screen, z, name, rejection: metrics };
  }
  const base = {
    screen,
    z,
    name,
    width: after.width,
    height: after.height,
    before_pixels: prior.pixels,
    after_pixels: after.pixels,
    sdk_vs_omitted: changed,
    dui_vs_omitted: effect,
  };
  if (/^(wide_|turn_)?(gap|dash)_/.test(name)) {
    assert.equal(metrics, "");
    return base;
  }
  const values = metrics.split(" ");
  assert.equal(values.length, 16);
  const available = JSON.parse(values.pop() ?? "") as number[];
  const n = values.map(Number);
  assert.ok(n.every(Number.isFinite));
  const [
    mode,
    step,
    min,
    max,
    size,
    advance,
    baseline,
    end,
    ellipsis,
    count,
    lineHeight,
    top,
    ascent,
    descent,
    bottom,
  ] = n;
  if (mode) assert.ok(available.includes(size));
  if (name.startsWith("step_") || name.startsWith("device_")) {
    assert.equal(mode, 1);
    assert.equal(available[0], min);
    assert.ok(available.every((v, i) => v === min + i * step && v <= max));
    assert.ok(available[available.length - 1] + step > max);
  }
  const before = prior.lines[0],
    afterLine = after.lines[0];
  assert.ok(before && afterLine);
  return {
    ...base,
    mode,
    step,
    min,
    max,
    sdk_size: size,
    before_size: before.size,
    after_size: afterLine.size,
    sdk_advance: advance,
    dui_advance: afterLine.advance,
    sdk_baseline: baseline,
    dui_baseline: afterLine.baseline,
    end,
    ellipsis,
    count,
    lineHeight,
    top,
    ascent,
    descent,
    bottom,
    available: available.join(" "),
  };
}
const results: Direct[] = read(join(input, "results.json"));
const steps: Row[] = read(join(input, "steps.json"));
const dashes: Row[] = read(join(input, "dashes.json"));
function complete(list: string[], expected: string[]) {
  assert.equal(new Set(list).size, list.length);
  assert.deepEqual(list.sort(), expected.sort());
}
const screens = sizes.flatMap(([w, h]) => [1, 2].map((z) => w + "x" + h + "/" + z));
complete(
  results.map((r) => [r.screen, r.z, r.name].join("/")),
  screens.flatMap((key) => [...cases().layouts.keys()].map((name) => key + "/" + name)),
);
const pairs = screens.flatMap((key) => ["one", "two"].map((p) => ({ key, p })));
complete(
  steps.map((r) => [r.key, r.base, r.form].join("/")),
  pairs.flatMap(({ key, p }) =>
    widths.flatMap((w) => [
      ...stepForms.map((f) => key + "/step_" + w + "_" + p + "/" + f),
      key + "/preset_" + w + "_" + p + "/auto",
    ]),
  ),
);
complete(
  dashes.map((r) => [r.key, r.phase, r.property, r.unit].join("/")),
  pairs.flatMap(({ key, p }) =>
    strokes.flatMap((k) => units.map((u) => [key, p, patterns[k].property, u].join("/"))),
  ),
);
csv("effects", results.map(direct));
csv("steps", steps);
csv("dashes", dashes);
