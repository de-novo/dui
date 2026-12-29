// Validate the complete inset publication before using it as the baseline
// for the Android gains. No live findings are subtracted from the old pins.
import assert from "node:assert/strict";
import fs from "node:fs";

export const insetPin = "eb9a0dd600c21084486091d837a72ce567785a4f";
const web = "rules/render/web.json";
const pictures = "adapters/render-gpui/fixtures/picture-verdicts.json";
const measurements = ".github/pr-evidence/web-decoration-insets/measurements.tsv";
const live = (path: string) => JSON.parse(fs.readFileSync(path, "utf8"));
type Cell = { cell: string; status: string; reason?: string };
type Column = { cells: Cell[] };

function gains(old: Column, next: Column) {
  const names = new Set<string>();
  const expected = old.cells.map((entry, i) => {
    const match = /^style\.textDecorationInset(Start|End)=(.+)$/.exec(entry.cell);
    if (!match || match[2] === "unresolved") return entry;
    assert.equal(entry.status, "unsupported");
    assert.equal(entry.reason, "no-official-renderer-proof");
    const current = next.cells[i];
    assert.equal(current.cell, entry.cell);
    assert.equal(current.status, "supported");
    const id = entry.cell.replace("=", "--").replace(":", "@");
    assert.ok(!names.has(id));
    names.add(id);
    return current;
  });
  assert.deepEqual(next, { ...old, cells: expected });
  for (const side of ["Start", "End"])
    assert.equal(
      [...names].filter((n) => n.startsWith("style.textDecorationInset" + side + "--")).length,
      37,
    );
  return names;
}

function controls(names: Set<string>) {
  const needed = new Set([...names].flatMap((n) => ["390/" + n + ".json", "1440/" + n + ".json"]));
  const lines = fs.readFileSync(measurements, "utf8").trimEnd().split("\n");
  assert.equal(lines.length, 149);
  for (const line of lines.slice(1)) {
    const [width, model, diff, equal, ...numbers] = line.split("\t");
    assert.ok(needed.delete(width + "/" + model), model);
    assert.equal(diff, "0");
    assert.equal(equal, "true");
    assert.equal(numbers.length, 10);
    assert.ok(numbers.every((n) => Number.isSafeInteger(Number(n)) && Number(n) > 0));
    assert.ok(numbers.slice(-4).every((n) => Number(n) > 8));
  }
  assert.equal(needed.size, 0);
}

export function checkInsets(
  read: (path: string, rev?: string) => ReturnType<typeof JSON.parse>,
  column: string,
  ledger: string,
  matrix: string,
) {
  assert.deepEqual(read(ledger, insetPin), read(ledger));
  const names = gains(read(column), read(column, insetPin));
  assert.deepEqual(gains(read(web), read(web, insetPin)), names);
  assert.deepEqual(live(web), read(web, insetPin));
  const expected = read(pictures);
  for (const name of names) {
    assert.ok(!Object.hasOwn(expected.pictures, name));
    expected.pictures[name] = "equal";
  }
  assert.deepEqual(read(pictures, insetPin), expected);
  assert.deepEqual(live(pictures), expected);
  controls(names);
  const before = read(matrix);
  for (const side of ["Start", "End"]) {
    const item = before.modelProperties.find(
      (r: { property: string }) => r.property === "textDecorationInset" + side,
    );
    item.gpuiExamples.chrome += 37;
    item.gpuiExamples.noOfficialProof -= 37;
    item.renderers.web.supported += 37;
    item.renderers.gpui.supported += 37;
  }
  const sum = before.summary;
  sum.gpuiChromeTestable.noWebForm -= 74;
  sum.gpuiChromeTestable.supported += 74;
  sum.gpuiChromeTestable.total += 74;
  sum.gpuiExamples.chrome += 74;
  sum.gpuiExamples.noOfficialProof -= 74;
  sum.modelPropertiesWithoutRendererSupport -= 2;
  sum.renderers.gpui.supported += 74;
  sum.renderers.web.supported += 74;
  assert.deepEqual(read(matrix, insetPin), before);
  console.log("74 inset gains, both viewports and 114 earlier gains preserved");
}
