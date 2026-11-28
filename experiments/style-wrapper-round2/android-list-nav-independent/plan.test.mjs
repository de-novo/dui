import assert from 'node:assert/strict';
import test from 'node:test';
import { buildDocument } from './plan.mjs';

const document = buildDocument();

test('compose authored declarations are frozen and are not a lower() result', () => {
  assert.equal(Object.isFrozen(document.authored), true);
  assert.equal(document.authored.plan, undefined);
  assert.equal(document.authored.list.operation, undefined);
  assert.deepEqual(document.authored.list.keys, ['a', 'b', 'c', 'd']);
  assert.deepEqual(document.authored.list.items, ['Alpha', 'Beta', 'Gamma', 'Delta']);
  assert.equal(document.authored.navigation.destination, 'archive');
  assert.equal(document.authored.navigation.arguments.from, 'inbox');
});

test('view baseline reads lowered plan.fields and does not alias authored', () => {
  const fields = document.arms.baseline.list.view.plan.fields;
  assert.equal(document.arms.baseline.list.view.plan.operation, 'adapter-items');
  assert.deepEqual(fields.keys, document.authored.list.keys);
  assert.deepEqual(fields.items, document.authored.list.items);
  assert.notEqual(fields.keys, document.authored.list.keys);
  assert.equal(document.arms.baseline.navigation.view.plan.operation, 'navigate');
  assert.equal(document.arms.baseline.navigation.view.plan.fields.destination, 'archive');
});

test('plan-only keys keep captions and leave the authored keys in place', () => {
  const fields = document.arms['plan-keys'].list.view.plan.fields;
  assert.equal(document.arms['plan-keys'].captionsConstant, true);
  assert.deepEqual(fields.items, document.authored.list.items);
  assert.deepEqual(fields.keys, ['p', 'q', 'r', 's']);
  assert.deepEqual(document.authored.list.keys, ['a', 'b', 'c', 'd']);
  assert.equal(document.arms['plan-keys'].list.viewInsertion.caption, document.authored.list.insertion.caption);
  assert.notEqual(document.arms['plan-keys'].list.viewInsertion.key, document.authored.list.insertion.key);
});

test('plan-only destination and arguments keep the authored reference', () => {
  const fields = document.arms['plan-destination'].navigation.view.plan.fields;
  assert.equal(document.arms['plan-destination'].authoredReferenceFixed, true);
  assert.equal(fields.destination, 'other');
  assert.equal(fields.arguments.from, 'spam');
  assert.equal(document.authored.navigation.destination, 'archive');
  assert.equal(document.authored.navigation.arguments.from, 'inbox');
});

test('the lock matches the prior list-navigation lock', () => {
  assert.equal(document.lock.equal, true);
  assert.equal(document.lock.sha256, document.lock.priorSha256);
  assert.equal(document.nativeEquivalent.name, 'Android View/Fragment');
});
