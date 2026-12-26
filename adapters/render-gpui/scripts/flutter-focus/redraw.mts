// Draw each amount and the deletion of its exact cell. A token or an
// inherited value must survive the same comparisons as an absolute length.
import assert from "node:assert/strict";
import fs from "node:fs";
import { join } from "node:path";
import { drawInDui } from "../chrome-models.mjs";
import { read, wrongFace } from "../metric-lengths/flutter.mts";
import { restored, samePicture, type Report } from "../metric-lengths/proof.mts";
import { readPng } from "../png.mjs";
import { expanded, inputs, type Case } from "./controls.mts";
import { variants, drop, type Variant } from "./variants.mts";

type Job = { file: string; png: string; expected: string };
const sides = ["direct", "changed"] as const;
function originals(dir: string, scale: number) {
  const png = (name: string) => join(dir, name + "-" + scale + ".png");
  const report = (name: string): Report => read(png(name) + ".json");
  return { png, report };
}

// Only font-relative alternatives carry measurements. Absent keys must
// stay absent when the score is saved as JSON and read back for comparison.
export function amounts(
  item: Pick<Variant, "form" | "value" | "basis">,
  other: Pick<Variant, "form" | "value" | "basis">,
) {
  assert.equal(item.form, other.form);
  assert.equal(item.basis, other.basis);
  if (item.basis === undefined) {
    assert.equal(item.value, undefined);
    assert.equal(other.value, undefined);
    return {};
  }
  assert.ok(Number.isFinite(item.value) && Number.isFinite(other.value));
  assert.notEqual(item.value, other.value);
  return { basis: item.basis, amount: item.value, other: other.value };
}

export async function redraw(
  out: string,
  group: Case,
  width: number,
  height: number,
  scale: number,
) {
  const [property, name, , , id] = group;
  const size = join(out, width + "x" + height);
  const where = join(size, name + "-" + property);
  const folder = join(where, "equivalents-" + scale);
  fs.mkdirSync(folder);
  const { png, report } = originals(where, scale);
  const trees = inputs(join(size, "controls"), group);
  const jobs: Job[] = [];
  function schedule(label: string, doc: Variant["doc"], expected: string) {
    const file = join(folder, label + ".json");
    fs.writeFileSync(file, JSON.stringify(doc), { flag: "wx" });
    jobs.push({ file, png: join(folder, label + ".png"), expected });
  }
  const screen = { width, height };
  for (const side of sides) {
    const list = variants(group, trees[side], trees.omitted, report(side), screen);
    for (const { form, doc } of list) {
      const key = side + "-" + form.replace(":", "-");
      schedule(key, doc, side);
      schedule(key + "-omitted", drop(doc, property, form), "omitted");
    }
  }
  const negatives = [
    ["missing", "Absent metric proof face", "missing face"],
    ["latin", "Roboto Mono", "missing metric glyph"],
  ];
  for (const [key, face] of negatives)
    schedule(key, expanded(wrongFace(trees.direct, face, id), undefined), "");
  const list = join(folder, "draw.tsv");
  fs.writeFileSync(
    list,
    jobs.map((j) => [j.file, j.png, width, height, scale, 1].join("\t")).join("\n") + "\n",
  );
  await drawInDui(list);
  for (const [key, face, reason] of negatives) {
    const bad = read(join(folder, key + ".png.json"));
    assert.equal(bad.fontUnits[id].unavailable, reason);
    assert.throws(
      () =>
        variants(
          group,
          wrongFace(trees.direct, face, id),
          wrongFace(trees.omitted, face, id),
          bad,
          screen,
        ),
      /unverified face or glyphs/,
    );
  }
  const rows = [];
  for (const job of jobs) {
    if (!job.expected) continue;
    try {
      restored(report(job.expected), read(job.png + ".json"));
      samePicture(readPng(png(job.expected)), readPng(job.png));
    } catch (cause) {
      throw new Error("Failed comparison for " + job.png, { cause });
    }
  }
  const direct = variants(group, trees.direct, trees.omitted, report("direct"), screen);
  const other = variants(group, trees.changed, trees.omitted, report("changed"), screen);
  for (const [i, item] of direct.entries()) {
    rows.push({
      property,
      name,
      width,
      height,
      scale,
      form: item.form,
      ...amounts(item, other[i]),
    });
  }
  return rows;
}
