import assert from 'node:assert/strict';
import test from 'node:test';
import { scoreColumns } from './column-placement.mjs';

// Constructed observations exercise the scorer without invoking an Android renderer.
const plan = { visuals: { cell: { width: 54, height: 18 }, gap: 0 } };
const rect = (x, y) => ({ x, y, ...plan.visuals.cell });
function sample(width, height) {
  const pixels = width * height;
  const before = { span: rect(8, 8), b: rect(62, 8), c: rect(8, 26) };
  const after = { span: rect(8, 8), b: rect(8, 26), c: rect(62, 26) };
  function arm(name, rects) {
    return {
      name, composeRects: rects, viewRects: structuredClone(rects),
      composeRepeat: { pixels, deltaOver20: 0 }, viewRepeat: { pixels, deltaOver20: 0 },
      viewAgainstCompose: { pixels, deltaOver20: 0 }, nonblank: { compose: 100, view: 100 },
      itemCentersPainted: { compose: true, view: true },
    };
  }
  return {
    width, height, widthPx: width, heightPx: height, density: 1,
    arms: [arm('column1-fixed', before), arm('column2-fixed', after)],
    fixedColumnChange: { compose: { pixels, deltaOver20: 100 }, view: { pixels, deltaOver20: 100 } },
  };
}

function report() {
  return {
    status: 'recorded', oracle: { captureBackend: 'robolectric-bitmap-canvas' },
    nativeProbe: { matchesDrawnColor: true }, viewports: [sample(390, 844), sample(1440, 920)],
  };
}

test('both complete frames, source and target move the two siblings at fixed track spacing', () => {
  const observed = scoreColumns(report(), plan);
  assert.deepEqual(observed.viewports.map(v => v.verdict), ['match', 'match']);
});

test('different source track spacing or unstable repeats leave attribution open', () => {
  const record = report();
  record.viewports[0].arms[1].composeRects.c.x -= 1;
  record.viewports[1].arms[0].viewRepeat.deltaOver20 = 1;
  assert.deepEqual(scoreColumns(record, plan).viewports.map(v => v.verdict), ['inconclusive', 'inconclusive']);
});

test('a wider painted item or a missing sibling cannot pass the fixed-width comparison', () => {
  const record = report();
  record.viewports[0].arms[1].viewRects.span.width *= 2;
  record.viewports[1].arms[1].itemCentersPainted.view = false;
  assert.deepEqual(scoreColumns(record, plan).viewports.map(v => v.verdict), ['loss', 'loss']);
});

test('require an independent change on the source and full-frame agreement for a match', () => {
  const record = report();
  record.viewports[0].fixedColumnChange.compose.deltaOver20 = 0;
  record.viewports[1].arms[0].viewAgainstCompose.deltaOver20 = 1;
  assert.deepEqual(scoreColumns(record, plan).viewports.map(v => v.verdict), ['inconclusive', 'loss']);
});

test('refuse missing viewports, incomplete captures, and crop-only counts', () => {
  const record = report();
  record.viewports.pop();
  assert.throws(() => scoreColumns(record, plan));
  assert.throws(() => scoreColumns({ ...report(), status: 'failed' }, plan));
  const cropped = report();
  cropped.viewports[1].arms[1].viewAgainstCompose.pixels = 360 * 300;
  assert.throws(() => scoreColumns(cropped, plan));
});
