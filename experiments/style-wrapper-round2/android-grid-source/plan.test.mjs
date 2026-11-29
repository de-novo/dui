import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import { buildPlan } from './plan.mjs';

const root = new URL('./', import.meta.url);

test('stable Grid plan lowers spans and keeps rowSpan out of the View fields', () => {
  const plan = buildPlan();
  assert.equal(plan.pins.composeBom, 'androidx.compose:compose-bom:2026.11.01');
  assert.equal(plan.pins.foundationLayout, 'androidx.compose.foundation:foundation-layout:1.13.0');
  assert.equal(plan.pins.rejectedSubstitute, 'LazyVerticalGrid');
  assert.equal(plan.sources.experimentalInSource, false);
  assert.equal(plan.arms.length, 13);
  const authored = plan.arms[0];
  const negative = plan.arms[1];
  const unseen = plan.arms[2];
  const candidate = plan.arms[3];
  const rowSpan = plan.arms[4];
  assert.equal(authored.name, 'authored');
  assert.deepEqual(authored.changed, []);
  assert.deepEqual(negative.changed, []);
  assert.deepEqual(negative.composeFields.spans, { span: 1 });
  assert.deepEqual(unseen.composeFields.spans, { c: 2 });
  assert.deepEqual(candidate.composeFields, authored.composeFields);
  assert.deepEqual(candidate.viewFields, negative.viewFields);
  assert.deepEqual(candidate.changed, ['spans']);
  assert.deepEqual(rowSpan.composeFields, { ...authored.composeFields, rowSpan: { span: 2 } });
  authored.viewFields.spans.span = 1;
  assert.equal(authored.composeFields.spans.span, 2);
  authored.viewFields.spans.span = 2;
  assert.deepEqual(rowSpan.viewFields, authored.viewFields);
  assert.deepEqual(rowSpan.changed, ['rowSpan']);
  assert.equal(rowSpan.composeResidual.rowSpan.span, 2);
  assert.equal(rowSpan.composeDiagnostics.some((item) => item.field === 'rowSpan'), true);
});

test('row occupancy and item height vary independently at fixed column width', () => {
  const arms = buildPlan().arms;
  const baseline = arms.find(arm => arm.name === 'row1-height1');
  for (const span of [1, 2]) {
    for (const height of [1, 2]) {
      const arm = arms.find(item => item.name === `row${span}-height${height}`);
      assert.equal(arm.composeFields.rowSpan?.span ?? 1, span);
      assert.equal(arm.itemHeightCells.span, height);
      assert.deepEqual(arm.viewFields, baseline.viewFields);
      assert.deepEqual(arm.composeFields.spans, { span: 1 });
      assert.deepEqual(arm.composeFields.items, ['span', 'b', 'c']);
    }
  }
});

test('only the extended View mapping receives the authored row span at either fixed height', () => {
  const { arms } = buildPlan();
  for (const height of [1, 2]) {
    const baseline = arms.find(arm => arm.name === `row2-height${height}`);
    const repair = arms.find(arm => arm.name === `row2-height${height}-repair`);
    assert.deepEqual(repair.composeFields, baseline.composeFields);
    assert.deepEqual(repair.itemHeightCells, baseline.itemHeightCells);
    assert.deepEqual(repair.viewFields, { ...baseline.viewFields, rowSpan: { span: 2 } });
    assert.ok(baseline.viewDiagnostics.some(d => d.code === 'platform-specific-field' && d.field === 'rowSpan'));
    assert.ok(!repair.viewDiagnostics.some(d => d.field === 'rowSpan'));
    const other = arms.find(arm => arm.name === `row2-height${3 - height}-repair`);
    const otherSpan = other.viewFields.rowSpan.span;
    repair.viewFields.rowSpan.span = 1;
    assert.equal(other.viewFields.rowSpan.span, otherSpan);
    assert.equal(repair.composeFields.rowSpan.span, 2);
    assert.equal(baseline.viewFields.rowSpan, undefined);
  }
});

test('the column controls change only the first item’s occupancy at fixed child sizes', () => {
  const { arms } = buildPlan();
  const one = arms.find(arm => arm.name === 'column1-fixed');
  const two = arms.find(arm => arm.name === 'column2-fixed');
  assert.deepEqual(one.itemWidthCells, { span: 1, b: 1, c: 1 });
  assert.deepEqual(two.itemWidthCells, one.itemWidthCells);
  assert.deepEqual(one.itemHeightCells, two.itemHeightCells);
  assert.deepEqual(one.composeFields, { tracks: 2, items: ['span', 'b', 'c'], spans: { span: 1 } });
  assert.deepEqual(two.composeFields, { ...one.composeFields, spans: { span: 2 } });
  for (const arm of [one, two]) assert.deepEqual(arm.viewFields, arm.composeFields);
});

test('authored Compose source calls stable gridItem spans and does not call a lazy grid', () => {
  const compose = readFileSync(new URL('./src/test/java/sh/dui/gridsource/ComposeGrid.kt', root), 'utf8');
  const view = readFileSync(new URL('./src/test/java/sh/dui/gridsource/ViewGrid.kt', root), 'utf8');
  const gradle = readFileSync(new URL('./build.gradle.kts', root), 'utf8');
  assert.match(compose, /fun Grid\(|\bGrid\(/);
  assert.match(compose, /gridItem\(rowSpan = rowSpan, columnSpan = columnSpan\)/);
  assert.doesNotMatch(compose, /LazyVerticalGrid|ExperimentalGridApi|OptIn/);
  assert.doesNotMatch(view, /LazyVerticalGrid|androidx\.compose/);
  assert.match(view, /GridLayout\.spec\(GridLayout\.UNDEFINED, span\)/);
  assert.match(gradle, /compose-bom:2026\.11\.01/);
  assert.match(gradle, /id\("com\.android\.application"\) version "9\.1\.1"/);
  assert.match(gradle, /minorApiLevel = 1/);
  assert.match(gradle, /sdkDownload is disabled in gradle.properties/);
  assert.doesNotMatch(gradle, /2024\.10\.01|LazyVerticalGrid|version "9\.1\.2"/);
});
