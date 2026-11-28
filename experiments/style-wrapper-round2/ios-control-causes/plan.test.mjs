import { readFileSync } from 'node:fs';
import { spawnSync } from 'node:child_process';
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { fileURLToPath } from 'node:url';

const here = fileURLToPath(new URL('.', import.meta.url));
const run = spawnSync(process.execPath, ['plan.mjs'], { cwd: here, encoding: 'utf8' });
assert.equal(run.status, 0, run.stderr);
const document = JSON.parse(run.stdout);
const source = readFileSync(new URL('./plan.mjs', import.meta.url), 'utf8').split('\n');
const probe = readFileSync(new URL('./Probe.swift', import.meta.url), 'utf8');

test('registry keeps edit and action fields and drops box and font', () => {
  assert.deepEqual(document.viewports.map((item) => item.width), [390, 1440]);
  assert.equal(document.cases.length, 8);
  for (const item of document.cases) {
    assert.deepEqual(item.repeat, ['a', 'b']);
    assert.deepEqual(item.dropped, ['box', 'fontSize']);
    assert.equal(item.fixed.fontSize, 17);
    assert.equal(Object.hasOwn(item.plan.fields, 'box'), false);
    assert.equal(Object.hasOwn(item.plan.fields, 'fontSize'), false);
    const location = item.fact.source.location;
    assert.equal(location.file, 'experiments/style-wrapper-round2/ios-control-causes/plan.mjs');
    assert.match(source[location.line - 1], new RegExp(item.id === 'field-plan-only-value' ? 'field-value' : item.id));
    assert.equal(item.trace[0].step, 'compile');
  }
});

test('field rows and the single plan-only mutation', () => {
  const value = document.cases.find((item) => item.id === 'field-value');
  const placeholder = document.cases.find((item) => item.id === 'field-placeholder');
  const empty = document.cases.find((item) => item.id === 'field-empty');
  const planOnly = document.cases.find((item) => item.id === 'field-plan-only-value');
  assert.equal(value.plan.fields.value, 'Oak');
  assert.equal(placeholder.plan.fields.value, '');
  assert.equal(placeholder.plan.fields.hint, 'Species');
  assert.equal(empty.plan.fields.hint, '');
  assert.equal(empty.plan.fields.value, '');
  assert.equal(planOnly.sourceDeclaration.values.value, 'Oak');
  assert.equal(planOnly.fact.fields.value, 'Oak');
  assert.equal(planOnly.plan.fields.value, '');
  assert.deepEqual(
    { hint: planOnly.plan.fields.hint, enabled: planOnly.plan.fields.enabled },
    { hint: placeholder.plan.fields.hint, enabled: placeholder.plan.fields.enabled },
  );
  assert.equal(planOnly.planOnly.field, 'value');
  assert.equal(value.losses.swiftui, 'environment-style');
  assert.equal(value.losses.uikit, 'native-insets');
  assert.equal(value.referenceIgnoresBoxHeight, true);
});

test('enabled toggles inside one button model and configuration assigns no insets', () => {
  const buttons = document.cases.filter((item) => item.meaning === 'control.action');
  assert.deepEqual(buttons.map((item) => item.buttonModel), [
    'legacy-system', 'legacy-system', 'configuration-bordered', 'configuration-bordered',
  ]);
  assert.deepEqual(buttons.map((item) => item.plan.fields.enabled), [false, true, false, true]);
  for (const item of buttons) {
    assert.equal(item.referenceStyle, 'bordered');
    assert.equal(item.referenceIgnoresBoxSize, true);
    assert.equal(item.plan.fields.label, 'Save');
    assert.equal(item.plan.fields.action, 'save');
    assert.equal(item.losses.swiftui, 'role-and-style');
    assert.equal(item.losses.uikit, 'configuration-insets');
    assert.equal(item.fixed.fontSize, buttons[0].fixed.fontSize);
  }
  const banned = ['contentInsets', 'cornerRadius', 'contentEdgeInsets', '1710', '1879'];
  const serialized = JSON.stringify(document);
  for (const word of banned) assert.equal(serialized.includes(word), false, word);
  assert.equal(probe.includes('contentInsets ='), false);
  assert.equal(probe.includes('cornerRadius ='), false);
  assert.equal(probe.includes('contentEdgeInsets ='), false);
  assert.match(probe, /UIButton\(type: \.system\)/);
  assert.match(probe, /UIButton\.Configuration\.bordered\(\)/);
});
