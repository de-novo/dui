import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';

const load = path => JSON.parse(readFileSync(new URL(path, import.meta.url), 'utf8'));
const widths = [390, 1440];
const verdict = counts => `${counts.some(count => count > 0) ? 'L' : 'P'} ${counts.join('/')}`;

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
  const inline = load('./ios-inline/evidence/results.json');
  const mac = load('./macos/evidence/results.json');
  const imageOrientation = load('./macos-image-orientation/evidence/results.json');
  const buttonLabels = load('./macos-button-label/evidence/results.json');
  const grid = load('./android-grid-source/evidence/results.json');
  const hosted = load('./macos-hosted/full-frame/results.json');
  const context = load('./macos-context/evidence/results.json');
  const web = load('./web-ledger/diagnostics.json');
  const webContext = load('./web-context-replay/evidence/results.json');
  const contextPlans = load('./web-context-replay/evidence/plan.json');
  const input = load('./web-registered-input/evidence/results.json');
  const actions = load('./web-registered-actions/evidence/results.json');
  const layout = load('./web-layout-plates/evidence/results.json');
  const android = load('./android-negative-results.json');
  const independent = load('./android-field-independent/evidence/results.json');
  const order = load('./android-field-replay/evidence/results.json').rows.find(row => row.id === 'style.winner');
  assert.equal(independent.status, 'recorded');
  assert.equal(independent.authoredBeforeCompile, true);
  assert.deepEqual(independent.errors, []);
  const clip = load('./android-clip-isolation/evidence/results.json');
  const listNav = load('./android-list-nav-independent/evidence/results.json');
  for (const [meaning, displayed] of ledger) {
    const cell = web.cells.find(item => item.id === meaning);
    assert.ok(cell, `web/${meaning}`);
    const webMapped = cell.targeted && meaning !== 'layout.overlay';
    const webSamples = widths.map(width => cell.widths[width].whole);
    const webLoss = webSamples.some(sample => sample.candidateVsChrome > sample.repeat);
    const webGrade = webMapped ? (webLoss ? 'L' : 'P') : 'C';
    let webResult = `${webGrade} ${webSamples.map(s => s.candidateVsChrome).join('/')}`;
    const contextId = meaning.replace('.', '-');
    if (Object.hasOwn(webContext.widths[390], contextId)) {
      for (const width of widths) {
        const {gates, pixels} = webContext.widths[width][contextId];
        assert.ok(Object.values(gates).every(passed => passed === true), contextId);
        assert.equal(pixels.candidate.mismatch, 0);
        assert.ok(pixels.negativeVsCandidate.mismatch > pixels.repeat.mismatch);
      }
      webResult = 'P 0/0';
      if (meaning === 'length.resolve') {
        const row = contextPlans.rows.find(row => row.file === contextId);
        const em = row.facts.find(fact => fact.fields.unit === 'em');
        assert.equal(em.fields.reference, 'containing');
        webResult = 'L 0/0'; // CSS replay preserved the paint but the neutral basis is wrong.
      }
    }
    if (Object.hasOwn(layout.summary, `${meaning}:390`)) {
      const counts = widths.map(width => {
        const row = layout.summary[`${meaning}:${width}`];
        const {neutral, negative, repeat, combined} = row.roles;
        assert.deepEqual(row.imageSize, [width, width === 390 ? 844 : 920]);
        assert.equal(row.referenceBVsA.full, 0);
        assert.equal(repeat.fullNeutral, 0);
        assert.ok(negative.fullNeutral > row.referenceBVsA.full);
        assert.equal(neutral.fullA, neutral.fullB);
        if (combined) {
          assert.equal(combined.fullA, 0);
          assert.equal(row.roles['combined-repeat'].fullCombined, 0);
        }
        return neutral.fullA;
      });
      webResult = `${counts.some(value => value > 0) ? 'L' : 'P'} ${counts.join('/')}`;
    }
    if (meaning === 'control.edit') {
      for (const width of widths) {
        const {whole} = input.metrics[width];
        assert.equal(whole.registeredVsChrome.mismatch, 0);
        assert.equal(whole.registeredRepeat.mismatch, whole.chromeRepeat.mismatch);
        for (const key of ['hintVsRegistered', 'valueVsRegistered', 'disabledVsRegistered']) {
          assert.ok(whole[key].mismatch > whole.chromeRepeat.mismatch, key);
        }
      }
      webResult = 'P 0/0';
    }
    if (Object.hasOwn(actions.rows, contextId)) {
      assert.deepEqual(actions.errors, []);
      const counts = widths.map(width => {
        const {whole, nonblank, behavior} = actions.rows[contextId].widths[width];
        assert.equal(whole.candidate.width, width);
        assert.equal(whole.candidate.height, width === 390 ? 844 : 920);
        assert.equal(whole.candidateRepeat.mismatch, 0);
        assert.equal(whole.repeat.mismatch, 0);
        assert.ok(nonblank.candidate > 20 && nonblank.oracle > 20 && whole.negative.mismatch > 30);
        if (meaning === 'control.action') {
          assert.equal(behavior.candidate.disabled, true);
          assert.equal(behavior.candidate.click, 0);
          assert.equal(behavior.flip.disabled, false);
          assert.equal(behavior.flip.click, 1);
        } else {
          assert.equal(whole.hrefVsCandidate.mismatch, 0);
          assert.equal(behavior.declaredMatched, true);
        }
        return whole.candidate.mismatch;
      });
      webResult = `${counts.some(value => value > 0) ? 'L' : 'P'} ${counts.join('/')}`;
    }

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
    } else if (['list.items', 'navigation.destination'].includes(meaning)) {
      const list = meaning === 'list.items';
      const study = list ? listNav.list : listNav.navigation;
      const phase = list ? 'before' : 'push';
      const counts = widths.map(width => {
        const row = study.viewports.find(item => item.width === width);
        assert.ok(row.checks.composeReadsAuthored && row.checks.viewReadsPlanFields);
        assert.ok(row.checks[list ? 'identity' : 'history']);
        assert.ok(row.checks[list ? 'planKeysComposeUnmoved' : 'planDestinationComposeUnmoved']);
        assert.ok(row.checks[list ? 'planKeysViewMoved' : 'planDestinationViewMoved']);
        assert.equal(row.checks.composeRepeatWholeDeltaOver20, 0);
        assert.equal(row.checks.viewRepeatWholeDeltaOver20, 0);
        for (const toolkit of ['compose', 'view']) {
          assert.ok(row.baseline[toolkit].phases[phase].whole.nonblank > 20);
        }
        if (list) {
          for (const comparison of Object.values(row.wrongArm.baseline)) {
            assert.equal(comparison.whole.deltaOver20, 0);
          }
        }
        return row.wrongArm.baseline[phase].whole.deltaOver20;
      });
      androidResult = `${counts.some(value => value > 0) ? 'L' : 'P'} ${counts.join('/')}`;
    } else if (independent.rows.some(row => row.id === meaning)) {
      const row = independent.rows.find(row => row.id === meaning);
      assert.equal(row.inputs.samePlanFieldsPassedToBoth, false);
      assert.equal(row.inputs.reference, 'source');
      assert.equal(row.inputs.native, 'nativePlan.fields');
      const counts = widths.map(width => {
        const {counts, nonblank} = row.viewports.find(sample => sample.width === width);
        assert.equal(counts.frame.pixels, width * (width === 390 ? 844 : 920));
        assert.ok(nonblank.source > 20 && nonblank.native > 20);
        for (const key of ['sourceRepeat', 'nativeRepeat', 'candidateRepeat', 'sourceNegativeRepeat', 'referenceAfterCandidate']) {
          assert.equal(counts[key].maxDelta, 0);
        }
        assert.ok(counts.candidateNative.deltaOver20 > 30 && counts.sourceNegativeSource.deltaOver20 > 30);
        if (meaning === 'style.winner') {
          const arm = order.viewports.find(sample => sample.width === width);
          assert.equal(arm.viewDrives.twin.deltaOver20, 0);
          assert.ok(arm.composeDrives.twin.deltaOver20 > 0);
        }
        return counts.sourceNative.deltaOver20;
      });
      androidResult = ['style.winner', 'length.resolve'].includes(meaning)
        ? `L ${counts.join('/')}` : verdict(counts);
    } else if (meaning === 'layout.grid') {
      const plan = load('./android-grid-source/evidence/plan.json').arms.find(arm => arm.name === 'row2-height1');
      assert.equal(plan.composeFields.rowSpan.span, 2);
      assert.ok(!Object.hasOwn(plan.viewFields, 'rowSpan'));
      assert.equal(grid.status, 'recorded');
      assert.deepEqual(grid.errors, []);
      assert.ok(grid.classpath.foundationGrid && !grid.classpath.lazyVerticalGridUsedAsReference);
      assert.ok(grid.nativeProbe.matchesDrawnColor && !grid.oracle.emulatorFramebuffer);
      assert.equal(grid.oracle.captureBackend, 'robolectric-bitmap-canvas');
      assert.equal(grid.oracle.sdk, 33);
      const counts = widths.map(width => {
        const viewport = grid.viewports.find(row => row.width === width);
        const arm = viewport.arms.find(row => row.name === plan.name);
        assert.equal(arm.viewAgainstCompose.pixels, width * (width === 390 ? 844 : 920));
        assert.ok(arm.nonblank.compose > 20 && arm.nonblank.view > 20);
        assert.equal(arm.composeRepeat.maxDelta, 0);
        assert.equal(arm.viewRepeat.maxDelta, 0);
        const fixedHeight = viewport.rowPlacementAtFixedHeight.find(row => row.heightCells === 1);
        assert.ok(fixedHeight.placementLossIsolated && fixedHeight.rowSpanRepair.repairVerified);
        assert.equal(fixedHeight.rowSpanRepair.sourceChange.maxDelta, 0);
        assert.equal(fixedHeight.rowSpanRepair.extendedViewError.maxDelta, 0);
        assert.equal(fixedHeight.rowSpanRepair.originalViewError.deltaOver20, arm.viewAgainstCompose.deltaOver20);
        return arm.viewAgainstCompose.deltaOver20;
      });
      androidResult = verdict(counts);
    } else {
      const rows = android.filter(item => item.id === meaning);
      assert.ok(rows.length, `android/${meaning}`);
      if (!rows.some(row => row.missing)) {
        const counts = widths.map(width => rows.find(item => item.width === width).candidateError);
        androidResult = `C ${counts.join('/')}`;
      }
    }
    let iosResult = appleEvidence('iOS', 'uikit', ios.rows, meaning);
    if (meaning === 'flow.inline') {
      assert.ok(inline.planOnlyReferenceIsolated);
      const counts = widths.map(width => {
        const row = inline.rows.find(row => row.width === width && row.id === 'bidi-rtl');
        const value = row.candidateAgainstReference.whole.deltaOver20;
        assert.ok(value > row.referenceRepeat.deltaOver20);
        return value;
      });
      iosResult = `L ${counts.join('/')}`;
    }
    let macResult = appleEvidence('macOS', 'appkit', mac.rows, meaning);
    if (meaning === 'image.fit') {
      const counts = widths.map(width => {
        const arm = name => imageOrientation.rows.find(row => row.width === width && row.arm === name);
        const none = arm('cache-flipped-cgimage-none');
        const fill = arm('cache-flipped-cgimage-fill');
        for (const row of [none, fill]) {
          assert.equal(row.planFitSource, 'plan.fields');
          assert.equal(row.sourceFit, row.planFit);
          assert.equal(row.appkitRepeat.deltaOver20, 0);
          assert.equal(row.referenceRepeat.deltaOver20, 0);
          assert.ok(Object.values(row.nonblank).every(count => count > 20));
        }
        assert.equal(none.againstSwiftUI.whole.deltaOver20, 0);
        assert.ok(arm('plan-fill-source-none').againstSwiftUI.whole.deltaOver20 > 0);
        return fill.againstSwiftUI.whole.deltaOver20;
      });
      macResult = `${counts.some(value => value > 0) ? 'L' : 'P'} ${counts.join('/')}`;
    }
    if (['style.default', 'length.resolve'].includes(meaning)) {
      for (const width of widths) {
        const rows = context.rows.filter(row => row.width === width && row.meaning === meaning);
        assert.ok(rows.some(row => row.role === 'plan-only' && row.verdict === 'plan-only-diverged'));
        const measured = rows.filter(row => row.role !== 'plan-only' && row.role !== 'unresolved');
        assert.ok(measured.length >= 2);
        for (const row of measured) {
          assert.ok(row.swiftuiNonblank > 20 && row.appkitNonblank > 20);
          assert.equal(row.against.full.deltaOver20, 0);
        }
      }
      macResult = 'P 0/0';
    }
    const windows = hosted.rows.filter(row => row.meaning === meaning);
    if (windows.length) {
      const counts = widths.map(width => {
        const row = windows.find(item => item.width === width);
        assert.equal(row.physical.width, 2 * width);
        assert.equal(row.physical.height, 2 * (width === 390 ? 844 : 920));
        assert.equal(row.full.pixels, row.physical.width * row.physical.height);
        assert.equal(row.repeat.reference.deltaOver20, 0);
        assert.equal(row.repeat.candidate.deltaOver20, 0);
        assert.ok(row.negative.reference.deltaOver20 > 30 && row.negative.candidate.deltaOver20 > 30);
        assert.ok(row.full.nonblankReference > 20 && row.full.nonblankCandidate > 20);
        if (meaning === 'control.action') assert.equal(row.labelInk.referenceFrameNonblank, 0);
        return row.full.deltaOver20;
      });
      macResult = meaning === 'control.action' ? `C ${counts.join('/')}` : verdict(counts);
    }
    if (meaning === 'control.action') {
      assert.deepEqual(buttonLabels.failures, []);
      const counts = widths.map(width => {
        const get = id => buttonLabels.rows.find(row => row.width === width && row.id === id);
        const source = get('positive');
        for (const toolkit of ['swiftui', 'appkit']) {
          assert.ok(source.ink[toolkit].glyph > 20);
          assert.equal(source.repeat[toolkit].maxDelta, 0);
          assert.equal(source.behavior[toolkit + 'Summary'].clicks, 1);
          assert.equal(get('disabled').behavior[toolkit + 'Summary'].clicks, 0);
        }
        for (const arm of ['plan-label', 'plan-enabled']) {
          assert.equal(get(arm).sha256.swiftui, source.sha256.swiftui);
          assert.notEqual(get(arm).sha256.appkit, source.sha256.appkit);
        }
        return source.full.deltaOver20;
      });
      macResult = verdict(counts);
    }
    assert.deepEqual(displayed, [webResult, iosResult, androidResult, macResult],
      `evidence disagrees with the published ledger at ${meaning}`);
  }
}
