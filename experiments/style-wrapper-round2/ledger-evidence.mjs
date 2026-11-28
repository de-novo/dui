import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';

const load = path => JSON.parse(readFileSync(new URL(path, import.meta.url), 'utf8'));
const widths = [390, 1440];

// Select a named regular case for the published counts. Deliberate candidate-only
// mutations have their own assertions and never enter the target error count.
function appleEvidence(platform, toolkit, rows, meaning) {
  const scoped = rows.filter(row => row.meaning === meaning
    && row.twin !== 'plan-only' && !['scale', 'coordinate-negative'].includes(row.oracle));
  const mac = platform === 'macOS';
  const controls = mac
    ? ['style.default', 'length.resolve', 'control.edit', 'control.action', 'list.items', 'navigation.destination']
    : ['flow.inline'];
  if (mac && meaning === 'scroll.axis') {
    assert.ok(scoped.length && scoped.every(row => row.nonblank.swiftuiA === 0));
    return '—';
  }
  const observations = widths.map(width => {
    const cases = scoped.filter(row => row.width === width);
    assert.ok(cases.length > 0, `${platform}/${meaning}/${width} has no capture`);
    const compare = row => row[`${toolkit}AgainstSwiftUI`].whole;
    const repeat = row => row.referenceRepeat.whole ?? row.referenceRepeat;
    const exemplar = cases.find(row => compare(row).deltaOver20 > repeat(row).deltaOver20) ?? cases[0];
    if (!controls.includes(meaning)) {
      for (const row of cases) {
        assert.ok(row.nonblank.swiftuiA > 20 && row.nonblank[`${toolkit}A`] > 20,
          `${platform}/${row.id}/${width} has a blank arm`);
        assert.equal(compare(row).pixels, width * (width === 390 ? 844 : 920));
      }
    }
    return {count: compare(exemplar).deltaOver20, repeat: repeat(exemplar).deltaOver20};
  });
  if (controls.includes(meaning)) {
    if (mac && !['style.default', 'length.resolve'].includes(meaning)) return 'C';
    return `C ${observations.map(item => item.count).join('/')}`;
  }
  const grade = observations.some(item => item.count > item.repeat) ? 'L' : 'P';
  return `${grade} ${observations.map(item => item.count).join('/')}`;
}

export function verifyEvidence(ledger) {
  const ios = load('./ios/evidence/results.json');
  const mac = load('./macos/evidence/results.json');
  const web = load('./web-ledger/diagnostics.json');
  const android = load('./android-negative-results.json');
  const clip = load('./android-clip-isolation/evidence/results.json');
  for (const [meaning, displayed] of ledger) {
    const cell = web.cells.find(item => item.id === meaning);
    assert.ok(cell, `web/${meaning}`);
    const webMapped = cell.targeted && meaning !== 'layout.overlay';
    const webSamples = widths.map(width => cell.widths[width].whole);
    const webLoss = webSamples.some(sample => sample.candidateVsChrome > sample.repeat);
    const webGrade = webMapped ? (webLoss ? 'L' : 'P') : 'C';
    const webResult = `${webGrade} ${webSamples.map(s => s.candidateVsChrome).join('/')}`;

    let androidResult = '—';
    if (meaning === 'layout.overlay') {
      for (const width of widths) {
        for (const id of ['positive', 'negative-origin', 'nested-mixed']) {
          const row = clip.cases.find(item => item.width === width && item.id === id);
          assert.ok(row?.composeChildInk > 20, `android/${id}/${width}`);
          for (const mode of ['viewport-host', 'draw-child']) {
            assert.equal(row.scores[mode].layoutMatchesFrozen, true);
            assert.equal(row.scores[mode].againstCompose.maxDelta, 0);
          }
        }
      }
      androidResult = 'P 0/0';
    } else {
      const rows = android.filter(item => item.id === meaning);
      assert.ok(rows.length, `android/${meaning}`);
      if (!rows.some(row => row.missing)) {
        const counts = widths.map(width => rows.find(item => item.width === width).candidateError);
        androidResult = `C ${counts.join('/')}`;
      }
    }
    assert.deepEqual(displayed, [
      webResult,
      appleEvidence('iOS', 'uikit', ios.rows, meaning),
      androidResult,
      appleEvidence('macOS', 'appkit', mac.rows, meaning),
    ], `evidence disagrees with the published ledger at ${meaning}`);
  }
}
