// Facts describe complete SDK settings in each state. Only the ordered precedence
// control retains a displaced declaration beneath its independently converted reset.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import fs from "node:fs";
import { join } from "node:path";
import { factTree } from "../style-cases.mjs";
import { cellUses, withoutCell } from "../platform-proofs.mjs";
import type { FactElement as Node } from "../style-cases.mjs";

export const probes = {
  paragraph: ["leadingDistribution", "proportional", 0.5, "proportional"],
  distribution: ["lineStrutLeadingDistribution", "proportional", 0.5, "proportional"],
  leading: ["lineStrutLeading", "font", 0.3, "font"],
  height: ["lineStrutLineHeight", "normal", 1.5, "normal"],
  normal: ["lineStrutFontStyle", "normal", "italic", "normal"],
  italic: ["lineStrutFontStyle", "italic", "normal", "italic"],
  weight: ["lineStrutFontWeight", "number", 400, 700],
} as const;
export type Probe = keyof typeof probes;
export const names = Object.keys(probes) as Probe[];
export const sizes = [
  [390, 844],
  [1440, 920],
] as const;
export const read = (file: string) => JSON.parse(fs.readFileSync(file, "utf8"));

export function firstElement(tree: Node) {
  const child = tree.children[0];
  assert.ok(child, "missing strut control");
  assert.equal(child.kind, "element");
  return child;
}

export function controls(probe: Probe, before: Node, given: Node) {
  const [property, form, off, on] = probes[probe];
  const cell = "style." + property + "=" + form;
  const declaration = (tree: Node) => {
    const list = firstElement(tree).style.filter((d) => d.property === property);
    assert.equal(list.length, 1);
    assert.ok(!list[0].when);
    return list[0];
  };
  const prior = declaration(before);
  const reset = declaration(given);
  assert.equal(prior.value.value, off);
  assert.equal(reset.value.value, on);
  assert.ok(cellUses(given).has(cell));
  const omitted = withoutCell(given, cell);
  assert.ok(!cellUses(omitted).has(cell));
  const strip = (root: Node) => {
    const copy = structuredClone(root);
    const item = firstElement(copy);
    item.style = item.style.filter((d) => d.property !== property);
    return copy;
  };
  assert.deepEqual(strip(before), omitted, "a second declaration changed");
  const ordered = structuredClone(before);
  firstElement(ordered).style.push(reset);
  const removed = withoutCell(ordered, cell);
  // A numeric cell covers both weights. The omission removes both,
  // so the block's actual regular weight must supply the control.
  assert.deepEqual(removed, form === "number" ? omitted : before);
  return { before, given, omitted, ordered, removed };
}

export function models(out: string) {
  const jobs: string[] = [];
  for (const [w, h] of sizes) {
    const dir = join(out, w + "x" + h);
    const dui = join(dir, "dui");
    fs.mkdirSync(dui, { recursive: true });
    for (const probe of names) {
      const sdk = (phase: string) => read(join(dir, "native", probe + "-" + phase + ".json"));
      const before = sdk("before"),
        given = sdk("given");
      assert.deepEqual(before, sdk("restored"));
      assert.ok(given.fontSize > 0 && ["light", "dark"].includes(given.brightness));
      assert.equal(before.fontSize, given.fontSize);
      assert.equal(before.brightness, given.brightness);
      const convert = (input: { tree: unknown }) => factTree("Flutter")({ tree: input.tree });
      const trees = controls(probe, convert(before), convert(given));
      const sha256 = createHash("sha256")
        .update(JSON.stringify([before.tree, given.tree]))
        .digest("hex");
      for (const [phase, root] of Object.entries(trees)) {
        const file = join(dui, probe + "-" + phase + ".json");
        const content = JSON.stringify({
          schemaVersion: 1,
          extractor: { name: "strut-resets", version: "1" },
          documentStyle: {
            rootFontSize: { value: given.fontSize, unit: "px" },
            colorScheme: given.brightness,
          },
          files: [{ path: "host", language: "json", sha256 }],
          components: [{ id: "host#scene", name: "scene", location: root.location, root }],
        });
        assert.ok(!content.includes('"unresolvedStyle"'), probe);
        fs.writeFileSync(file, content);
        for (const scale of [1, 2]) {
          const png = join(dui, probe + "-" + phase + "-" + scale + ".png");
          jobs.push([file, png, w, h, scale, 1].join("\t"));
        }
      }
    }
  }
  fs.writeFileSync(join(out, "jobs.tsv"), jobs.join("\n") + "\n");
}
