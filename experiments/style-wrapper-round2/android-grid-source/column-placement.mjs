import assert from 'node:assert/strict';
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';

function observe(toolkit, one, two, change, cell) {
  const before = one[toolkit + 'Rects'];
  const after = two[toolkit + 'Rects'];
  const fixedSizes = [before, after].every(rects => ['span', 'b', 'c'].every(id =>
    rects[id].width === cell.width && rects[id].height === cell.height));
  const origin = before.span;
  const originHeld = origin.x === after.span.x && origin.y === after.span.y;
  const pitch = before.b.x - origin.x;
  const pitchHeld = Math.abs(pitch) === cell.width && after.c.x - after.b.x === pitch;
  const siblingsPlaced = before.b.y === origin.y &&
    before.c.x === origin.x && before.c.y === origin.y + cell.height &&
    after.b.x === origin.x && after.b.y === before.c.y && after.c.y === after.b.y;
  const repeatsHeld = [one, two].every(arm => arm[toolkit + 'Repeat'].deltaOver20 === 0);
  const painted = [one, two].every(arm => arm.itemCentersPainted[toolkit] && arm.nonblank[toolkit] > 20);
  return {
    fixedSizes, originHeld, pitchHeld, siblingsPlaced, repeatsHeld, painted,
    changedPixels: change.deltaOver20,
    discriminates: fixedSizes && originHeld && pitchHeld && siblingsPlaced &&
      repeatsHeld && painted && change.deltaOver20 > 0,
  };
}

export function scoreColumns(report, plan) {
  assert.equal(report.status, 'recorded', 'capture did not finish cleanly');
  assert.equal(report.oracle.captureBackend, 'robolectric-bitmap-canvas');
  assert.equal(report.nativeProbe.matchesDrawnColor, true);
  assert.equal(plan.visuals.gap, 0);
  const viewports = report.viewports.map(viewport => {
    const { width, height, widthPx, heightPx } = viewport;
    assert.equal(viewport.density, 1);
    assert.deepEqual([widthPx, heightPx], [width, height]);
    const [one, two] = ['column1-fixed', 'column2-fixed'].map(name => {
      const matches = viewport.arms.filter(arm => arm.name === name);
      assert.equal(matches.length, 1, name);
      const arm = matches[0];
      for (const comparison of [arm.composeRepeat, arm.viewRepeat, arm.viewAgainstCompose]) {
        assert.equal(comparison.pixels, widthPx * heightPx);
      }
      return arm;
    });
    const [compose, view] = ['compose', 'view'].map(toolkit => {
      const change = viewport.fixedColumnChange[toolkit];
      assert.equal(change.pixels, widthPx * heightPx);
      return observe(toolkit, one, two, change, plan.visuals.cell);
    });
    const pairedErrors = [one, two].map(arm => arm.viewAgainstCompose.deltaOver20);
    let verdict = 'inconclusive';
    if (compose.discriminates && view.repeatsHeld) {
      verdict = view.discriminates && pairedErrors.every(count => count === 0) ? 'match' : 'loss';
    }
    return { width, height, compose, view, pairedErrors, verdict };
  });
  assert.deepEqual(viewports.map(v => [v.width, v.height]).sort((a, b) => a[0] - b[0]), [[390, 844], [1440, 920]]);
  return { viewports };
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const directory = process.argv[2];
  const read = name => JSON.parse(readFileSync(join(directory, name), 'utf8'));
  const scores = scoreColumns(read('results.json'), read('plan.json'));
  writeFileSync(join(directory, 'column-placement.json'), JSON.stringify(scores, null, 2) + '\n');
}
