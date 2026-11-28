// Recompute the positive and negative comparison separately. A matching positive
// frame alone can hide a View that ignores the changed field in the negative case.
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {PNG} from 'pngjs';

const evidence = new URL('./android/evidence/', import.meta.url);
const {rows} = JSON.parse(readFileSync(new URL('results.json', evidence), 'utf8'));
const threshold = 20;

function compare(a, b) {
  assert.equal(a.width, b.width);
  assert.equal(a.height, b.height);
  let changed = 0;
  for (let i = 0; i < a.data.length; i += 4) {
    if (Math.abs(a.data[i] - b.data[i]) > threshold ||
        Math.abs(a.data[i + 1] - b.data[i + 1]) > threshold ||
        Math.abs(a.data[i + 2] - b.data[i + 2]) > threshold) changed++;
  }
  return changed;
}

const output = [];
for (const row of rows) {
  if (row.blocker) {
    output.push({id:row.id, missing:row.blocker});
    continue;
  }
  for (const viewport of row.viewports) {
    function read(platform, variant) {
      const name = `row-${platform}-${row.id}-${viewport.width}-${variant}.png`;
      const png = PNG.sync.read(readFileSync(new URL(name, evidence)));
      assert.equal(png.width, viewport.width, name);
      assert.equal(png.height, viewport.height, name);
      return png;
    }
    const reference = read('compose', 'a');
    const candidate = read('view', 'a');
    const refNegative = read('compose', 'negative');
    const viewNegative = read('view', 'negative');
    const repeat = compare(reference, read('compose', 'b'));
    const candidateRepeat = compare(candidate, read('view', 'b'));
    const candidateError = compare(reference, candidate);
    assert.equal(repeat, viewport.referenceRepeat.deltaOver20, row.id);
    assert.equal(candidateError, viewport.viewAgainstCompose.deltaOver20, row.id);
    output.push({
      id:row.id, width:viewport.width, repeat, candidateRepeat, candidateError,
      referenceNegativeChange:compare(reference, refNegative),
      candidateNegativeChange:compare(candidate, viewNegative),
      negativePairError:compare(refNegative, viewNegative),
    });
  }
}
process.stdout.write(JSON.stringify(output, null, 2) + '\n');
