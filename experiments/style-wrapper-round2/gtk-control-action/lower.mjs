import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { compile } from '../../platform-style-rules/registry.mjs';

const here = dirname(fileURLToPath(import.meta.url));
export const VIEWPORTS = [390, 1440];
export const SCALES = [1, 2];
export const GTK_CONTROL_ACTION_LOSS = 'GtkButton size comes from CSS and the child. There is no HTML user-agent button appearance.';
export const WEB_CONTROL_ACTION_LOSS = 'ua-appearance';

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

export function validateControlActionValues(values) {
  if (!values || typeof values !== 'object' || Array.isArray(values)) {
    throw Error('control.action values must be an object');
  }
  if (typeof values.label !== 'string') {
    throw Error(`control.action label must be a string, got ${typeof values.label}`);
  }
  if (values.label.includes('\n') || values.label.includes('\r')) {
    throw Error('control.action label must be single-line');
  }
  if (typeof values.enabled !== 'boolean') {
    throw Error(`control.action enabled must be a boolean, got ${typeof values.enabled}`);
  }
  if (typeof values.action !== 'string') {
    throw Error(`control.action action must be a string, got ${typeof values.action}`);
  }
  if (values.action.includes('\n') || values.action.includes('\r')) {
    throw Error('control.action action must be single-line');
  }
  if (values.action.length > 0 && !/^[a-z][a-z0-9-]*\.[a-z][a-z0-9-]*$/i.test(values.action)) {
    throw Error(`control.action action must be empty or <group>.<name>, got ${JSON.stringify(values.action)}`);
  }
  return values;
}

function assertPlan(plan) {
  if (plan?.operation !== 'button') {
    throw Error(`expected button plan, got ${String(plan?.operation)}`);
  }
  validateControlActionValues(plan?.fields);
}

export function repeatPlan(plan) {
  assertPlan(plan);
  return structuredClone(plan);
}

export function changeLabel(plan, nextLabel, kind = 'label-change') {
  assertPlan(plan);
  if (typeof nextLabel !== 'string' || nextLabel.includes('\n') || nextLabel.includes('\r')) {
    throw Error(`invalid control.action label: ${String(nextLabel)}`);
  }
  const next = structuredClone(plan);
  const from = next.fields.label;
  next.fields.label = nextLabel;
  next.control = {
    kind,
    field: 'label',
    from,
    to: nextLabel,
  };
  if (canonical(plan.fields) === canonical(next.fields)) {
    throw Error('identical-source-to-itself');
  }
  return next;
}

export function changeEnabled(plan, nextEnabled, kind = 'enabled-change') {
  assertPlan(plan);
  if (typeof nextEnabled !== 'boolean') {
    throw Error(`invalid control.action enabled: ${String(nextEnabled)}`);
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

export function changeAction(plan, nextAction, kind = 'action-change') {
  assertPlan(plan);
  if (typeof nextAction !== 'string' || nextAction.includes('\n') || nextAction.includes('\r')) {
    throw Error(`invalid control.action action: ${String(nextAction)}`);
  }
  if (nextAction.length > 0 && !/^[a-z][a-z0-9-]*\.[a-z][a-z0-9-]*$/i.test(nextAction)) {
    throw Error(`invalid control.action action: ${String(nextAction)}`);
  }
  const next = structuredClone(plan);
  const from = next.fields.action;
  next.fields.action = nextAction;
  next.control = {
    kind,
    field: 'action',
    from,
    to: nextAction,
  };
  if (canonical(plan.fields) === canonical(next.fields)) {
    throw Error('identical-source-to-itself');
  }
  return next;
}

function assertWebCrossPlatform(webPlan) {
  assert.equal(webPlan.operation, 'button');
  assert.deepEqual(webPlan.platformFields, {});
  assert.ok(
    webPlan.diagnostics.some(
      (entry) => entry.code === 'check-platform-semantics'
        && entry.platform === 'gtk'
        && entry.detail === GTK_CONTROL_ACTION_LOSS,
    ),
  );
  assert.ok(
    webPlan.diagnostics.some(
      (entry) => entry.code === 'check-platform-semantics'
        && entry.platform === 'web'
        && entry.detail === WEB_CONTROL_ACTION_LOSS,
    ),
  );
}

export function lowerExtracted(
  input,
  registry = compile(),
  location = { file: 'source.ui', line: 2 },
  controls = JSON.parse(readFileSync(join(here, 'authored.json'), 'utf8')).controls,
) {
  if (input?.operation !== 'Gtk.Button') {
    throw Error(`expected Gtk.Button extraction, got ${String(input?.operation)}`);
  }
  validateControlActionValues(input.values);

  const fact = registry.extract({
    platform: 'gtk',
    operation: input.operation,
    values: input.values,
    location,
  });
  assert.equal(fact.meaning, 'control.action');
  assert.deepEqual(fact.diagnostics, []);
  assert.deepEqual(fact.source.residual, {});

  const target = registry.lower(fact, 'gtk');
  assert.equal(target.operation, 'button');
  assert.deepEqual(target.platformFields, {});
  assert.deepEqual(target.diagnostics, []);
  assert.notEqual(canonical(fact), canonical(target));

  const repeat = repeatPlan(target);
  const labelChanged = changeLabel(target, controls.labelChanged.label, 'label-changed');
  const actionRebound = changeAction(target, controls.actionRebound.action, 'action-rebound');
  const unbound = changeAction(target, controls.unbound.action, 'unbound');
  const disabled = changeEnabled(target, controls.disabled.enabled, 'disabled');
  const blank = changeLabel(target, controls.blank.label, 'blank');
  const disabledBlank = changeEnabled(blank, controls.disabled.enabled, 'disabled-blank');

  assert.equal(canonical(repeat), canonical(target));
  for (const variant of [labelChanged, actionRebound, unbound, disabled, blank, disabledBlank]) {
    assert.notEqual(canonical(variant.fields), canonical(target.fields));
  }

  // Distinguish GSimpleAction.set_enabled(False) (propagated via GtkActionHelper)
  // from widget-only Gtk.Widget.set_sensitive(False) via a GTK platform residual.
  const disabledActionFact = registry.extract({
    platform: 'gtk',
    operation: input.operation,
    values: {
      ...input.values,
      enabled: controls.disabledAction.enabled,
      actionEnabled: controls.disabledAction.actionEnabled,
    },
    location,
  });
  assert.equal(disabledActionFact.meaning, 'control.action');
  assert.equal('actionEnabled' in disabledActionFact.fields, false);
  assert.deepEqual(disabledActionFact.source.residual, { actionEnabled: false });
  assert.ok(
    disabledActionFact.diagnostics.some(
      (entry) => entry.code === 'platform-specific-field' && entry.field === 'actionEnabled',
    ),
  );

  const disabledAction = registry.lower(disabledActionFact, 'gtk');
  assert.equal(disabledAction.operation, 'button');
  assert.deepEqual(disabledAction.fields, disabled.fields);
  assert.deepEqual(disabledAction.platformFields, { actionEnabled: false });
  disabledAction.control = {
    kind: 'disabled-action',
    field: 'enabled',
    platformField: 'actionEnabled',
    from: true,
    to: false,
  };

  const disabledActionCrossPlatformWeb = registry.lower(disabledActionFact, 'web');
  assertWebCrossPlatform(disabledActionCrossPlatformWeb);
  assert.deepEqual(disabledActionCrossPlatformWeb.platformFields, {});

  const primaryCrossPlatformWeb = registry.lower(fact, 'web');
  assertWebCrossPlatform(primaryCrossPlatformWeb);

  return {
    fact,
    target,
    repeat,
    labelChanged,
    actionRebound,
    unbound,
    disabled,
    disabledActionFact,
    disabledAction,
    disabledActionCrossPlatformWeb,
    blank,
    disabledBlank,
    primaryCrossPlatformWeb,
  };
}

export function lowerCase(
  sourceInput,
  registry = compile(),
  controls = JSON.parse(readFileSync(join(here, 'authored.json'), 'utf8')).controls,
) {
  const lowered = lowerExtracted(sourceInput, registry, { file: 'source.ui', line: 2 }, controls);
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
