import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { compile } from '../../platform-style-rules/registry.mjs';

const here = dirname(fileURLToPath(import.meta.url));
export const VIEWPORTS = [390, 1440];
export const SCALES = [1, 2];
export const GTK_LIST_ITEMS_LOSS = 'A list item factory binds rows from a selection model. Rows are recycled and have no HTML markers.';
export const WEB_LIST_ITEMS_LOSS = 'markers';

export function canonical(value) {
  if (Array.isArray(value)) return `[${value.map(canonical).join(',')}]`;
  if (value && typeof value === 'object') {
    return `{${Object.keys(value).sort().map((key) => `${JSON.stringify(key)}:${canonical(value[key])}`).join(',')}}`;
  }
  return JSON.stringify(value);
}

export function sha256Text(text) {
  return createHash('sha256').update(text).digest('hex');
}

export function validateListItemsValues(values) {
  if (!values || typeof values !== 'object' || Array.isArray(values)) {
    throw Error('list.items values must be an object');
  }
  if (!Array.isArray(values.items)) {
    throw Error(`list.items items must be an array, got ${typeof values.items}`);
  }
  if (!Array.isArray(values.keys)) {
    throw Error(`list.items keys must be an array, got ${typeof values.keys}`);
  }
  if (values.items.length !== values.keys.length) {
    throw Error(`list.items items length (${values.items.length}) !== keys length (${values.keys.length})`);
  }
  const seenKeys = new Set();
  for (let i = 0; i < values.items.length; i += 1) {
    const item = values.items[i];
    const key = values.keys[i];
    if (typeof item !== 'string' || item.length === 0 || item.includes('\n') || item.includes('\r')) {
      throw Error(`list.items item[${i}] must be a non-empty single-line string, got ${JSON.stringify(item)}`);
    }
    if (typeof key !== 'string' || key.length === 0 || key.includes('\n') || key.includes('\r')) {
      throw Error(`list.items key[${i}] must be a non-empty single-line string, got ${JSON.stringify(key)}`);
    }
    if (seenKeys.has(key)) {
      throw Error(`list.items duplicate key: ${JSON.stringify(key)}`);
    }
    seenKeys.add(key);
  }
  return values;
}

function assertPlan(plan) {
  if (plan?.operation !== 'list-rows') {
    throw Error(`expected list-rows plan, got ${String(plan?.operation)}`);
  }
  validateListItemsValues(plan?.fields);
}

export function repeatPlan(plan) {
  assertPlan(plan);
  return structuredClone(plan);
}

export function reorderPlan(plan, permutation, kind = 'reordered') {
  assertPlan(plan);
  const n = plan.fields.items.length;
  if (!Array.isArray(permutation) || permutation.length !== n) {
    throw Error(`invalid reorder permutation length: expected ${n}`);
  }
  const sorted = [...permutation].sort((a, b) => a - b);
  for (let i = 0; i < n; i += 1) {
    if (!Number.isInteger(permutation[i]) || sorted[i] !== i) {
      throw Error(`invalid reorder permutation: ${JSON.stringify(permutation)}`);
    }
  }
  const next = structuredClone(plan);
  next.fields.items = permutation.map((idx) => plan.fields.items[idx]);
  next.fields.keys = permutation.map((idx) => plan.fields.keys[idx]);

  if (canonical(plan.fields) === canonical(next.fields)) {
    throw Error('identical-source-to-itself');
  }

  const movedKeys = [];
  const fixedKeys = [];
  for (let i = 0; i < n; i += 1) {
    const key = next.fields.keys[i];
    if (permutation[i] !== i) movedKeys.push(key);
    else fixedKeys.push(key);
  }

  // Verify every logical key stayed bound to its exact item text.
  const beforePairs = new Map(plan.fields.keys.map((key, idx) => [key, plan.fields.items[idx]]));
  for (let i = 0; i < n; i += 1) {
    assert.equal(beforePairs.get(next.fields.keys[i]), next.fields.items[i]);
  }

  next.control = {
    kind,
    permutation: [...permutation],
    movedKeys,
    fixedKeys,
  };
  return next;
}

export function rekeyPlan(plan, nextKeys, kind = 'rekeyed') {
  assertPlan(plan);
  if (!Array.isArray(nextKeys) || nextKeys.length !== plan.fields.keys.length) {
    throw Error('rekeyed keys must match item count');
  }
  const next = structuredClone(plan);
  next.fields.keys = [...nextKeys];
  validateListItemsValues(next.fields);
  if (canonical(plan.fields) === canonical(next.fields)) {
    throw Error('identical-source-to-itself');
  }
  for (let i = 0; i < nextKeys.length; i += 1) {
    if (nextKeys[i] === plan.fields.keys[i]) {
      throw Error(`rekeyed key[${i}] did not change: ${JSON.stringify(nextKeys[i])}`);
    }
  }
  next.control = {
    kind,
    field: 'keys',
    from: [...plan.fields.keys],
    to: [...nextKeys],
  };
  return next;
}

export function emptyPlan(plan, kind = 'empty') {
  assertPlan(plan);
  if (plan.fields.items.length === 0) {
    throw Error('identical-source-to-itself');
  }
  const next = structuredClone(plan);
  next.fields.items = [];
  next.fields.keys = [];
  next.control = {
    kind,
    fromCount: plan.fields.items.length,
    toCount: 0,
  };
  return next;
}

function assertWebCrossPlatform(webPlan) {
  assert.equal(webPlan.operation, 'list-boxes');
  assert.deepEqual(webPlan.platformFields, {});
  assert.ok(
    webPlan.diagnostics.some(
      (entry) => entry.code === 'check-platform-semantics'
        && entry.platform === 'gtk'
        && entry.detail === GTK_LIST_ITEMS_LOSS,
    ),
  );
  assert.ok(
    webPlan.diagnostics.some(
      (entry) => entry.code === 'check-platform-semantics'
        && entry.platform === 'web'
        && entry.detail === WEB_LIST_ITEMS_LOSS,
    ),
  );
}

export function lowerExtracted(
  input,
  registry = compile(),
  location = { file: 'source.ui', line: 14 },
  controls = JSON.parse(readFileSync(join(here, 'authored.json'), 'utf8')).controls,
) {
  if (input?.operation !== 'Gtk.ListView') {
    throw Error(`expected Gtk.ListView extraction, got ${String(input?.operation)}`);
  }
  validateListItemsValues(input.values);

  const fact = registry.extract({
    platform: 'gtk',
    operation: input.operation,
    values: input.values,
    location,
  });
  assert.equal(fact.meaning, 'list.items');
  assert.deepEqual(fact.diagnostics, []);
  assert.deepEqual(fact.source.residual, {});

  const target = registry.lower(fact, 'gtk');
  assert.equal(target.operation, 'list-rows');
  assert.deepEqual(target.platformFields, {});
  assert.deepEqual(target.diagnostics, []);
  assert.notEqual(canonical(fact), canonical(target));

  const repeat = repeatPlan(target);
  const reordered = reorderPlan(target, controls.reorderPermutation, 'reordered');
  const rekeyed = rekeyPlan(target, controls.rekeyedKeys, 'rekeyed');
  const empty = emptyPlan(target, 'empty');

  assert.equal(canonical(repeat), canonical(target));
  for (const variant of [reordered, rekeyed, empty]) {
    assert.notEqual(canonical(variant.fields), canonical(target.fields));
  }

  const primaryCrossPlatformWeb = registry.lower(fact, 'web');
  assertWebCrossPlatform(primaryCrossPlatformWeb);

  return {
    fact,
    target,
    repeat,
    reordered,
    rekeyed,
    empty,
    primaryCrossPlatformWeb,
  };
}

export function lowerCase(
  sourceInput,
  registry = compile(),
  controls = JSON.parse(readFileSync(join(here, 'authored.json'), 'utf8')).controls,
) {
  const lowered = lowerExtracted(sourceInput, registry, { file: 'source.ui', line: 14 }, controls);
  const hashes = Object.fromEntries(
    Object.entries(lowered).map(([key, value]) => [key, sha256Text(canonical(value))]),
  );
  return { ...lowered, hashes };
}

export function lowerDirectory(rootDir, registry = compile(), authoredPath = join(here, 'authored.json')) {
  const authored = JSON.parse(readFileSync(authoredPath, 'utf8'));
  const cases = [];
  for (const width of VIEWPORTS) {
    for (const scale of SCALES) {
      const dir = join(rootDir, `${width}-${scale}`);
      const sourceInput = JSON.parse(readFileSync(join(dir, 'read.json'), 'utf8'));
      const lowered = lowerCase(sourceInput, registry, authored.controls);
      writeFileSync(join(dir, 'lowered.json'), `${JSON.stringify(lowered, null, 2)}\n`);
      cases.push({ width, scale, hashes: lowered.hashes });
    }
  }
  return { cases };
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const args = process.argv.slice(2);
  let authoredPath = join(here, 'authored.json');
  const idx = args.indexOf('--authored');
  if (idx >= 0) {
    authoredPath = args[idx + 1];
    if (!authoredPath) throw Error('missing value for --authored');
    args.splice(idx, 2);
  }
  const outDir = args[0];
  if (!outDir) {
    throw Error('usage: node lower.mjs [--authored <path>] <out-dir>');
  }
  const summary = lowerDirectory(outDir, compile(), authoredPath);
  console.log(JSON.stringify(summary));
}
