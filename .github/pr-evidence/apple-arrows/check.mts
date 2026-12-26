import assert from "node:assert/strict";
import fs from "node:fs";
import { join } from "node:path";
import { createHash } from "node:crypto";
import { readPng, rgbaPixels } from "../../../adapters/render-gpui/scripts/png.mjs";
import {
  cellUses,
  withoutCell,
  rewrittenModel,
  sameValueTries,
} from "../../../adapters/render-gpui/scripts/platform-proofs.mjs";
import {
  family,
  sizes,
  read,
  wrongFace,
} from "../../../adapters/render-gpui/scripts/metric-lengths/flutter.mts";
import {
  alternatives,
  effect,
  ready,
  restored,
  samePicture,
  type Node,
  type Report,
} from "../../../adapters/render-gpui/scripts/metric-lengths/proof.mts";
import { direct, edges, property, tree, controls } from "./inputs.mts";
import { cells, classify, type Score } from "./forms.mts";
import { model, render } from "./render.mts";

const [tool, out, mode] = process.argv.slice(2);
const capture = mode === "capture";
const sdk = join(capture ? out : import.meta.dirname, "captures");
const draws = join(out, "draws");
fs.mkdirSync(draws, { recursive: true });
const scores: Score[] = [];
const lines = ["view\tedge\tcell\tdp\tvalue\tbasis\tomission\talternate\trgbaSHA256\tresult"];
const sha = (pixels: Buffer) => createHash("sha256").update(pixels).digest("hex");
const tries = sameValueTries(new Map([[direct, "offset"]]), new Set(cells));
type Model = ReturnType<typeof model>;
type Trial = { cell: string; input: Model; basis?: number; value?: number };

function variants(
  base: Node,
  omitted: Node,
  report: Report,
  amount: number,
  screen: { width: number; height: number },
) {
  const input = model(base);
  const expected = { kind: "length", unit: "dp", value: amount };
  const declarations = base.children[0].style.filter((d) => d.property === property);
  assert.deepEqual(
    declarations.map((d) => d.value),
    [expected],
  );
  const result: Trial[] = [{ cell: direct, input }];
  for (const one of tries) {
    const written = rewrittenModel(input, direct, one.form, screen);
    if (!written) continue;
    assert.deepEqual(written.original, expected);
    result.push({ cell: one.cell, input: written.model });
  }
  for (const alt of alternatives(base, property, report, family)) {
    result.push({
      cell: alt.cell,
      input: model(alt.tree),
      basis: alt.basis,
      value: alt.value,
    });
  }
  assert.deepEqual(result.map((t) => t.cell).sort(), [...cells].sort());
  for (const trial of result) {
    const root = trial.input.components[0].root;
    assert.ok(cellUses(root).has(trial.cell));
    let removed = withoutCell(root, trial.cell);
    if (trial.cell.endsWith("=inherit")) {
      assert.deepEqual(removed.style.at(-1), declarations[0]);
      removed = withoutCell(removed, direct);
    }
    assert.deepEqual(removed, omitted);
  }
  return result;
}

function compare(width: number, height: number, scale: number) {
  const view = width + "x" + height + "-" + scale,
    dir = join(out, view);
  const report = (key: string): Report => read(join(dir, key + ".png.json"));
  const ref = (key: string) => {
    const image = readPng(join(sdk, view + "-" + key + ".png"));
    return { width: image.width, height: image.height, channels: 4, pixels: rgbaPixels(image) };
  };
  const draw = (key: string) => readPng(join(dir, key + ".png"));
  const treeOf = (key: string) => {
    const c = controls().find((i) => i.key === key);
    assert.ok(c);
    return tree(width, height, c);
  };
  const variantsByName = new Map<string, Trial[]>();
  const models = new Map<string, Model>();
  for (const side of edges) {
    const omission = treeOf(side + "-omitted");
    for (const [variant, amount] of [
      ["given", 14],
      ["other", -18],
    ] as const) {
      const key = side + "-" + variant,
        base = treeOf(key);
      const trials = variants(base, omission, report(key), amount, { width, height });
      variantsByName.set(key, trials);
      for (const [i, trial] of trials.entries()) if (i) models.set(key + "-" + i, trial.input);
      if (variant === "given") models.set(side + "-remove", model(withoutCell(base, direct)));
    }
  }
  for (const [key, face] of [
    ["missing", "Unknown arrow face"],
    ["latin", "Roboto Mono"],
  ]) {
    models.set(key, model(wrongFace(treeOf("top-given"), face)));
  }
  render(tool, dir, models, width, height, scale);
  for (const [key, reason] of [
    ["missing", "missing face"],
    ["latin", "missing metric glyph"],
  ]) {
    const bad = report(key);
    ready(bad);
    assert.equal(bad.fontUnits["case.0"].unavailable, reason);
    assert.throws(
      () => alternatives(treeOf("top-given"), property, bad, family),
      /unverified face or glyphs/,
    );
  }
  const wrong = structuredClone(report("top-given"));
  const local = wrong.fontUnits["case.0"];
  assert.ok(!("unavailable" in local));
  local.ric += 1;
  assert.throws(() => alternatives(treeOf("top-given"), property, wrong, family), /wrong root/);

  for (const side of edges) {
    const omit = side + "-omitted";
    samePicture(draw(omit), ref(omit));
    samePicture(draw(omit), draw(side + "-remove"));
    restored(report(omit), report(side + "-remove"));
    for (const [variant, amount] of [
      ["given", 14],
      ["other", -18],
    ] as const) {
      const key = side + "-" + variant,
        other = side + (variant === "given" ? "-other" : "-given");
      const image = draw(key),
        original = report(key);
      samePicture(image, ref(key));
      const omission = effect(image, draw(omit)),
        alternate = effect(image, draw(other));
      const trials = variantsByName.get(key);
      assert.ok(trials);
      for (const [i, trial] of trials.entries()) {
        const id = i ? key + "-" + i : key;
        const candidate = draw(id);
        restored(original, report(id));
        const equal = image.pixels.equals(candidate.pixels);
        if (equal) samePicture(image, candidate);
        scores.push({ view, side, cell: trial.cell, amount, omission, alternate, equal });
        lines.push(
          [
            view,
            side,
            trial.cell,
            amount,
            trial.value ?? "",
            trial.basis ?? "",
            omission,
            alternate,
            sha(candidate.pixels),
            equal ? "equal" : "different",
          ].join("\t"),
        );
        if (side === "top" && trial.cell.endsWith(variant === "given" ? ":ic" : ":ric"))
          fs.copyFileSync(join(dir, id + ".png"), join(draws, view + "-" + variant + ".png"));
      }
    }
  }
  fs.copyFileSync(join(dir, "top-omitted.png"), join(draws, view + "-omitted.png"));
  console.log(
    view,
    scores.filter((s) => s.view === view && s.equal).length,
    "of 280 offset comparisons equal",
  );
}
for (const [w, h] of sizes) for (const scale of [1, 2]) compare(w, h, scale);
const findings = classify(scores);
fs.writeFileSync(join(out, "forms.tsv"), lines.join("\n") + "\n");
fs.writeFileSync(join(out, "findings.json"), JSON.stringify(findings, null, 2) + "\n");
console.log(Object.keys(findings).length, "complete offset forms");
