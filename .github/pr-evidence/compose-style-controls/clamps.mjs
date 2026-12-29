// The two doses come from the independent SDK gutter measurements. Keep the
// expressions asymmetric so a constant choice of any operand fails.
import assert from "node:assert/strict";
import { targets, screens } from "./controls.mjs";
import {
  effect,
  restored,
  samePicture,
} from "../../../adapters/render-gpui/scripts/metric-lengths/proof.mts";
const doses = [
  { px: 5, low: [5, 2, 9], middle: [2, 5, 9], high: [2, 9, 5] },
  { px: 10, low: [10, 7, 14], middle: [7, 10, 14], high: [7, 14, 10] },
];
const branches = ["low", "middle", "high"];
function changed(root, g, [min, preferred, max]) {
  const copy = structuredClone(root);
  const px = (value) => ({ unit: "px", value });
  for (const { d } of targets(copy, g))
    d.value = { kind: "clamp", min: px(min), preferred: px(preferred), max: px(max) };
  return copy;
}
function geometry(report) {
  const pairs = [0, 1].map((line) => {
    const box = report.boxes.find((b) => b.id === "case." + line + "::marker");
    return [box.x, box.width];
  });
  assert.deepEqual(pairs[0], pairs[1]);
  return pairs[0];
}

export function scheduleClamps(key, g, { roots, models, images, reports }, add) {
  const trials = doses.flatMap(({ px, ...cases }, i) =>
    branches.map((branch) => {
      const operands = cases[branch];
      const draw = add(models[i], changed(roots[i], g, operands));
      return () => {
        const { report, image } = draw();
        restored(reports[i], report);
        samePicture(images[i], image);
        return { px, branch, operands, marker: geometry(report) };
      };
    }),
  );
  // Request 10px in the 5px model. The result must move to the independent
  // alternate, and both its pixels and its marker box must reject the original.
  const wrong = add(models[0], changed(roots[0], g, doses[1].middle));
  return () => {
    const { image, report } = wrong();
    restored(reports[1], report);
    samePicture(images[1], image);
    assert.notDeepEqual(geometry(report), geometry(reports[0]));
    const wrongDoseMarks = effect(images[0], image);
    const { width, height, scale, property } = key;
    return { width, height, scale, property, wrongDoseMarks, trials: trials.map((f) => f()) };
  };
}

export function verifyClamps({ clamps, scores }) {
  assert.equal(clamps.length, 8);
  for (const [width, height] of screens)
    for (const scale of [1, 2])
      for (const property of ["listMarkerGap", "listMarkerSize"]) {
        const match = (row) =>
          row.width === width &&
          row.height === height &&
          row.scale === scale &&
          row.property === property;
        const rows = clamps.filter(match);
        assert.equal(rows.length, 1);
        const [{ wrongDoseMarks, trials }] = rows;
        assert.ok(wrongDoseMarks > 8);
        assert.equal(
          wrongDoseMarks,
          scores.find((r) => match(r) && r.series === "device").changes[0],
        );
        assert.equal(trials.length, 6);
        for (const px of [5, 10])
          for (const branch of branches) {
            const hits = trials.filter((row) => row.px === px && row.branch === branch);
            assert.equal(hits.length, 1);
            const [{ operands, marker }] = hits;
            const [min, preferred, max] = operands;
            assert.equal(operands.length, 3);
            assert.ok(operands.every(Number.isFinite) && min < max);
            assert.ok(
              {
                low: preferred < min,
                middle: min < preferred && preferred < max,
                high: max < preferred,
              }[branch],
            );
            assert.equal({ low: min, middle: preferred, high: max }[branch], px);
            assert.deepEqual(marker, [23 - px, property === "listMarkerGap" ? 5 : px]);
          }
      }
}
