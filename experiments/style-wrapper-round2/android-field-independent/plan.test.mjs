import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import { buildPlan } from './plan.mjs';

const root = new URL('.', import.meta.url);

test('authored values are frozen before compile and stay off the lowered plan', () => {
  const text = readFileSync(new URL('./plan.mjs', root), 'utf8');
  assert.ok(text.indexOf('const snapshot = JSON.stringify(table)') < text.indexOf('const registry = compile()'));
  const plan = buildPlan();
  assert.equal(plan.authoredBeforeCompile, true);
  assert.equal(plan.rows.length, 12);
  assert.deepEqual(plan.viewports.map((item) => item.width), [390, 1440]);
  assert.equal(Object.hasOwn(plan.omitted, 'layout.grid'), true);
  const ids = plan.rows.map((row) => row.id);
  for (const banned of ['layout.grid', 'layout.overlay', 'list.items', 'navigation.destination']) {
    assert.equal(ids.includes(banned), false, banned);
  }
  for (const row of plan.rows) {
    assert.notEqual(row.sourceOperation, row.viewOperation);
    assert.equal(row.inputs.samePlanFieldsPassedToBoth, false);
    assert.equal(row.inputs.reference, 'source');
    assert.equal(row.inputs.candidate, 'candidatePlan.fields');
    assert.equal(row.inputs.candidateReference, 'source');
    assert.equal(row.inputs.sourceNegativeNative, 'nativePlan.fields');
    assert.notDeepEqual(row.candidatePlan.fields, row.nativePlan.fields);
    assert.notDeepEqual(row.candidatePlan.fields, row.source);
    assert.notDeepEqual(row.sourceNegative, row.source);
    assert.equal(row.candidatePlan.operation, row.viewOperation);
    assert.equal(row.nativePlan.operation, row.viewOperation);
    const changed = Object.keys(row.candidatePlan.fields).filter((key) => JSON.stringify(row.candidatePlan.fields[key]) !== JSON.stringify(row.nativePlan.fields[key]));
    assert.deepEqual(changed, [row.varied]);
  }
  const winner = plan.rows.find((row) => row.id === 'style.winner');
  assert.equal(winner.referenceControl.operation, 'Modifier.chain');
  assert.deepEqual(winner.source.declarations, ['background', 'padding']);
  assert.deepEqual(winner.sourceNegative.declarations, ['padding', 'background']);
  assert.deepEqual(winner.candidatePlan.fields.declarations, ['padding']);
  assert.equal(winner.nativePlan.fields.scope, 'element');
  const action = plan.rows.find((row) => row.id === 'control.action');
  assert.equal(action.referenceControl.operation, 'Button');
  assert.equal(action.source.enabled, false);
  assert.equal(action.sourceNegative.enabled, true);
  assert.equal(action.candidatePlan.fields.enabled, false);
  assert.equal(action.candidatePlan.fields.label, 'Archive');
  const expected = {
    'Adapter.kt': '5c561dd7c065f610f5e928f7a6746da0f306d1f93640f401cc792abe323cf37a',
    'ComposeReplay.kt': '0dc81f575cd9cd04ad9c0107ad55d367adf55d1a10a7acd2b4e529fe0cc4fc98',
    'Measure.kt': '9b28a1bb54966ba82beda33ad4852c23bf74cdb27a5960599c97e18e7b2fea7b',
    'PlanFields.kt': '6e5c718ed7fcdc3799fcaed1d79ce3b7c38f93396d00de01f97f0e4d8dce9208',
  };
  for (const [name, entry] of Object.entries(plan.painters)) {
    assert.equal(entry.sha256, expected[name], name);
    if (entry.priorSha256) assert.equal(entry.matchesFieldReplay, true, name);
  }
});

test('the reused painters are the field-replay sources and do not take a negative flag', () => {
  const adapter = readFileSync(new URL('./src/test/java/sh/dui/fieldreplay/Adapter.kt', root), 'utf8');
  try {
    const prior = readFileSync(new URL('../android-field-replay/src/test/java/sh/dui/fieldreplay/Adapter.kt', root), 'utf8');
    assert.equal(adapter, prior);
  } catch (error) {
    if (error.code !== 'ENOENT') throw error;
  }
  const signature = adapter.slice(adapter.indexOf('fun drawView'), adapter.indexOf('fun drawView') + 400);
  assert.match(signature, /fields: PlanFields/);
  assert.doesNotMatch(signature, /negative/);
});
