import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import { buildPlan } from './plan.mjs';

const root = new URL('.', import.meta.url);

test('thirteen rows vary one field and keep a third value', () => {
  const plan = buildPlan();
  assert.deepEqual(plan.excluded, ['layout.overlay', 'list.items', 'navigation.destination']);
  assert.equal(plan.rows.length, 13);
  const varied = plan.rows.map((row) => row.varied);
  for (const name of ['spacing', 'axis', 'spans', 'runs', 'text', 'value', 'enabled', 'fit', 'offset', 'declarations', 'policy', 'depth']) {
    assert.ok(varied.includes(name), name);
  }
  for (const row of plan.rows) {
    assert.equal(row.arms.length, 3);
    assert.equal(row.arms[2].unseen, true);
    assert.equal(row.arms[0].plan.operation, row.viewOperation);
    assert.ok(plan.visuals[row.viewOperation], row.viewOperation);
    for (const arm of row.arms) {
      assert.equal(arm.plan.operation, row.viewOperation);
      assert.equal('negative' in arm, false);
      assert.deepEqual(Object.keys(arm.plan.fields).sort(), Object.keys(arm.fact.fields).sort());
    }
  }
});

test('the draw adapter does not take a fixture id or a negative flag', () => {
  const adapter = readFileSync(new URL('./src/test/java/sh/dui/fieldreplay/Adapter.kt', root), 'utf8');
  const compose = readFileSync(new URL('./src/test/java/sh/dui/fieldreplay/ComposeReplay.kt', root), 'utf8');
  const signature = adapter.slice(adapter.indexOf('fun drawView'), adapter.indexOf('fun drawView') + 500);
  assert.match(signature, /operation: String/);
  assert.match(signature, /fields: PlanFields/);
  assert.match(signature, /visuals: JSONObject/);
  assert.doesNotMatch(signature, /negative/);
  assert.doesNotMatch(signature, /fixtureId|rowId|id: String/);
  for (const banned of ['flow.block', 'layout.overlay', 'list.items', 'navigation.destination', 'LazyVerticalGrid', 'BasicTextField', 'performClick']) {
    assert.equal(adapter.includes(banned), false, banned);
    assert.equal(compose.includes(banned), false, `compose ${banned}`);
  }
  assert.match(compose, /material3\.TextField|TextField\(/);
  assert.match(compose, /material3\.Button|Button\(/);
  assert.match(compose, /held/);
});
