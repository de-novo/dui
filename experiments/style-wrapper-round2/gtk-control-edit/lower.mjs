import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { compile } from '../../platform-style-rules/registry.mjs';

const here = dirname(fileURLToPath(import.meta.url));
export const VIEWPORTS = [390, 1440];
export const SCALES = [1, 2];
export const GTK_CONTROL_EDIT_LOSS = 'GtkText is a single-line entry. Input-method and CSS node padding are not a user-agent stylesheet.';
export const WEB_CONTROL_EDIT_LOSS = 'ua-appearance-ime';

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

export function validateControlEditValues(values) {
  if (!values || typeof values !== 'object' || Array.isArray(values)) {
    throw Error('control.edit values must be an object');
  }
  if (typeof values.value !== 'string') {
    throw Error(`control.edit value must be a string, got ${typeof values.value}`);
  }
  if (values.value.includes('\n') || values.value.includes('\r')) {
    throw Error('control.edit value must be single-line');
  }
  if (typeof values.hint !== 'string') {
    throw Error(`control.edit hint must be a string, got ${typeof values.hint}`);
  }
  if (values.hint.includes('\n') || values.hint.includes('\r')) {
    throw Error('control.edit hint must be single-line');
  }
  if (typeof values.enabled !== 'boolean') {
    throw Error(`control.edit enabled must be a boolean, got ${typeof values.enabled}`);
  }
  return values;
}

function assertPlan(plan) {
  if (plan?.operation !== 'single-line-text') {
    throw Error(`expected single-line-text plan, got ${String(plan?.operation)}`);
  }
  validateControlEditValues(plan?.fields);
}

export function repeatPlan(plan) {
  assertPlan(plan);
  return structuredClone(plan);
}

export function changeValue(plan, nextValue, kind = 'value-change') {
  assertPlan(plan);
  if (typeof nextValue !== 'string' || nextValue.includes('\n') || nextValue.includes('\r')) {
    throw Error(`invalid control.edit value: ${String(nextValue)}`);
  }
  const next = structuredClone(plan);
  const from = next.fields.value;
  next.fields.value = nextValue;
  next.control = {
    kind,
    field: 'value',
    from,
    to: nextValue,
  };
  if (canonical(plan.fields) === canonical(next.fields)) {
    throw Error('identical-source-to-itself');
  }
  return next;
}

export function changeHint(plan, nextHint, kind = 'hint-change') {
  assertPlan(plan);
  if (typeof nextHint !== 'string' || nextHint.includes('\n') || nextHint.includes('\r')) {
    throw Error(`invalid control.edit hint: ${String(nextHint)}`);
  }
  const next = structuredClone(plan);
  const from = next.fields.hint;
  next.fields.hint = nextHint;
  next.control = {
    kind,
    field: 'hint',
    from,
    to: nextHint,
  };
  if (canonical(plan.fields) === canonical(next.fields)) {
    throw Error('identical-source-to-itself');
  }
  return next;
}

export function changeEnabled(plan, nextEnabled, kind = 'enabled-change') {
  assertPlan(plan);
  if (typeof nextEnabled !== 'boolean') {
    throw Error(`invalid control.edit enabled: ${String(nextEnabled)}`);
  }
  const next = structuredClone(plan);
  const from = next.fields.enabled;
  next.fields.enabled = nextEnabled;
  next.control = {
    kind,
    field: 'enabled',
    from,
    to: nextEnabled,
  };
  if (canonical(plan.fields) === canonical(next.fields)) {
    throw Error('identical-source-to-itself');
  }
  return next;
}

export function makeBlank(plan, kind = 'blank') {
  assertPlan(plan);
  const next = structuredClone(plan);
  const from = { value: next.fields.value, hint: next.fields.hint };
  next.fields.value = '';
  next.fields.hint = '';
  next.control = {
    kind,
    fields: ['value', 'hint'],
    from,
    to: { value: '', hint: '' },
  };
  if (canonical(plan.fields) === canonical(next.fields)) {
    throw Error('identical-source-to-itself');
  }
  return next;
}

function assertWebCrossPlatform(webPlan) {
  assert.equal(webPlan.operation, 'text-input');
  assert.deepEqual(webPlan.platformFields, {});
  assert.ok(
    webPlan.diagnostics.some(
      (entry) => entry.code === 'check-platform-semantics'
        && entry.platform === 'gtk'
        && entry.detail === GTK_CONTROL_EDIT_LOSS,
    ),
  );
  assert.ok(
    webPlan.diagnostics.some(
      (entry) => entry.code === 'check-platform-semantics'
        && entry.platform === 'web'
        && entry.detail === WEB_CONTROL_EDIT_LOSS,
    ),
  );
}

export function lowerExtracted(
  input,
  registry = compile(),
  location = { file: 'source.ui', line: 2 },
  controls = JSON.parse(readFileSync(join(here, 'authored.json'), 'utf8')).controls,
) {
  if (input?.operation !== 'Gtk.Text') {
    throw Error(`expected Gtk.Text extraction, got ${String(input?.operation)}`);
  }
  validateControlEditValues(input.values);

  const fact = registry.extract({
    platform: 'gtk',
    operation: input.operation,
    values: input.values,
    location,
  });
  assert.equal(fact.meaning, 'control.edit');
  assert.deepEqual(fact.diagnostics, []);
  assert.deepEqual(fact.source.residual, {});

  const target = registry.lower(fact, 'gtk');
  assert.equal(target.operation, 'single-line-text');
  assert.deepEqual(target.platformFields, {});
  assert.deepEqual(target.diagnostics, []);
  assert.notEqual(canonical(fact), canonical(target));

  const repeat = repeatPlan(target);
  const valueChanged = changeValue(target, controls.valueChanged.value, 'value-changed');
  const hintChangedPopulated = changeHint(target, controls.hintChanged.hint, 'hint-changed-populated');
  const disabledPopulated = changeEnabled(target, controls.disabled.enabled, 'disabled-populated');
  const blank = makeBlank(target, 'blank');
  const disabledBlank = changeEnabled(blank, controls.disabled.enabled, 'disabled-blank');

  assert.equal(canonical(repeat), canonical(target));
  for (const variant of [valueChanged, hintChangedPopulated, disabledPopulated, blank, disabledBlank]) {
    assert.notEqual(canonical(variant.fields), canonical(target.fields));
  }

  // Distinguish GTK editable=false from neutral enabled (widget sensitivity) via platform residual.
  const readonlyEditableFalseFact = registry.extract({
    platform: 'gtk',
    operation: input.operation,
    values: {
      ...input.values,
      editable: controls.readonly.editable,
    },
    location,
  });
  assert.equal(readonlyEditableFalseFact.meaning, 'control.edit');
  assert.equal('editable' in readonlyEditableFalseFact.fields, false);
  assert.deepEqual(readonlyEditableFalseFact.source.residual, { editable: false });
  assert.ok(
    readonlyEditableFalseFact.diagnostics.some(
      (entry) => entry.code === 'platform-specific-field' && entry.field === 'editable',
    ),
  );

  const readonlyEditableFalse = registry.lower(readonlyEditableFalseFact, 'gtk');
  assert.equal(readonlyEditableFalse.operation, 'single-line-text');
  assert.deepEqual(readonlyEditableFalse.fields, target.fields);
  assert.deepEqual(readonlyEditableFalse.platformFields, { editable: false });
  readonlyEditableFalse.control = {
    kind: 'readonly-editable-false',
    platformField: 'editable',
    from: true,
    to: false,
  };

  const readonlyCrossPlatformWeb = registry.lower(readonlyEditableFalseFact, 'web');
  assertWebCrossPlatform(readonlyCrossPlatformWeb);
  assert.deepEqual(readonlyCrossPlatformWeb.platformFields, {});

  const primaryCrossPlatformWeb = registry.lower(fact, 'web');
  assertWebCrossPlatform(primaryCrossPlatformWeb);

  return {
    fact,
    target,
    repeat,
    valueChanged,
    hintChangedPopulated,
    disabledPopulated,
    readonlyEditableFalseFact,
    readonlyEditableFalse,
    readonlyCrossPlatformWeb,
    blank,
    disabledBlank,
    primaryCrossPlatformWeb,
  };
}

export function lowerEmptyControl(
  emptyInput,
  registry = compile(),
  location = { file: 'source.ui', line: 21 },
  controls = JSON.parse(readFileSync(join(here, 'authored.json'), 'utf8')).controls,
) {
  if (emptyInput?.operation !== 'Gtk.Text') {
    throw Error(`expected Gtk.Text extraction, got ${String(emptyInput?.operation)}`);
  }
  validateControlEditValues(emptyInput.values);
  if (emptyInput.values.value !== '') {
    throw Error(`expected empty control value "", got ${JSON.stringify(emptyInput.values.value)}`);
  }
  if (emptyInput.values.hint.length === 0) {
    throw Error('expected empty control to carry a non-empty hint');
  }

  const emptyFact = registry.extract({
    platform: 'gtk',
    operation: emptyInput.operation,
    values: emptyInput.values,
    location,
  });
  assert.equal(emptyFact.meaning, 'control.edit');
  assert.deepEqual(emptyFact.diagnostics, []);
  assert.deepEqual(emptyFact.source.residual, {});

  const emptyTarget = registry.lower(emptyFact, 'gtk');
  assert.equal(emptyTarget.operation, 'single-line-text');
  assert.deepEqual(emptyTarget.platformFields, {});
  assert.deepEqual(emptyTarget.diagnostics, []);

  const hintChangedEmpty = changeHint(emptyTarget, controls.hintChanged.hint, 'hint-changed-empty');
  const disabledEmptyHint = changeEnabled(emptyTarget, controls.disabled.enabled, 'disabled-empty-hint');

  for (const variant of [hintChangedEmpty, disabledEmptyHint]) {
    assert.notEqual(canonical(variant.fields), canonical(emptyTarget.fields));
  }

  const emptyCrossPlatformWeb = registry.lower(emptyFact, 'web');
  assertWebCrossPlatform(emptyCrossPlatformWeb);

  return {
    emptyFact,
    emptyTarget,
    hintChangedEmpty,
    disabledEmptyHint,
    emptyCrossPlatformWeb,
  };
}

export function lowerCase(
  sourceInput,
  emptyInput,
  registry = compile(),
  controls = JSON.parse(readFileSync(join(here, 'authored.json'), 'utf8')).controls,
) {
  const primary = lowerExtracted(sourceInput, registry, { file: 'source.ui', line: 2 }, controls);
  const empty = lowerEmptyControl(emptyInput, registry, { file: 'source.ui', line: 21 }, controls);
  const emptyFromPrimary = changeValue(primary.target, '', 'empty-with-hint');
  assert.equal(canonical(emptyFromPrimary.fields), canonical(empty.emptyTarget.fields));
  const lowered = {
    ...primary,
    ...empty,
  };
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
      const emptyInput = JSON.parse(readFileSync(join(dir, 'read-empty.json'), 'utf8'));
      const lowered = lowerCase(sourceInput, emptyInput, registry, authored.controls);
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
