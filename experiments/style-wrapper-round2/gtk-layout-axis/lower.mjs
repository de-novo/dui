import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { compile } from '../../platform-style-rules/registry.mjs';

export const VIEWPORTS = [390, 1440];
export const SCALES = [1, 2];
export const GTK_AXIS_LOSS = 'Orientation and spacing set the axis. Homogeneous allocation is not flex-basis or flex-shrink.';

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

export function validateAxis(axis) {
  if (axis !== 'horizontal' && axis !== 'vertical') {
    throw Error(`unsupported layout.axis orientation: ${String(axis)}`);
  }
  return axis;
}

export function validateChildren(children) {
  if (!Array.isArray(children) || children.length < 2) {
    throw Error('layout.axis requires at least two distinguishable children');
  }
  const seen = new Set();
  for (let index = 0; index < children.length; index += 1) {
    const id = children[index];
    if (typeof id !== 'string' || id.trim().length === 0) {
      throw Error(`invalid child id at index ${index}`);
    }
    if (seen.has(id)) {
      throw Error(`duplicate child id: ${id}`);
    }
    seen.add(id);
  }
  return children;
}

export function validateSpacing(spacing) {
  if (!Number.isInteger(spacing) || spacing < 0) {
    throw Error(`invalid layout.axis spacing: ${String(spacing)}`);
  }
  return spacing;
}

export function repeatPlan(plan) {
  if (plan?.operation !== 'box-allocate') {
    throw Error(`expected box-allocate plan, got ${String(plan?.operation)}`);
  }
  return structuredClone(plan);
}

export function flipAxis(plan) {
  if (plan?.operation !== 'box-allocate') {
    throw Error(`expected box-allocate plan, got ${String(plan?.operation)}`);
  }
  const fromAxis = validateAxis(plan?.fields?.axis);
  const toAxis = fromAxis === 'horizontal' ? 'vertical' : 'horizontal';
  const next = structuredClone(plan);
  next.fields.axis = toAxis;
  next.falsifier = {
    kind: 'axis-flip',
    fromAxis,
    toAxis,
  };
  if (canonical(plan) === canonical(next)) {
    throw Error('identical-source-to-itself');
  }
  return next;
}

export function dropHomogeneousPlatformField(plan) {
  if (plan?.operation !== 'box-allocate') {
    throw Error(`expected box-allocate plan, got ${String(plan?.operation)}`);
  }
  const keys = Object.keys(plan.platformFields ?? {});
  if (!keys.includes('homogeneous')) {
    throw Error('expected homogeneous platform field to drop');
  }
  const next = structuredClone(plan);
  next.platformFields = {};
  next.control = {
    kind: 'dropped-homogeneous',
    droppedFields: keys.sort(),
  };
  if (canonical(plan) === canonical(next)) {
    throw Error('identical-source-to-itself');
  }
  return next;
}

export function lowerExtracted(input, registry = compile(), location = { file: 'source.ui', line: 2 }) {
  if (input?.operation !== 'Gtk.Box.orientation') {
    throw Error(`expected Gtk.Box.orientation extraction, got ${String(input?.operation)}`);
  }
  validateAxis(input?.values?.axis);
  validateChildren(input?.values?.children);
  validateSpacing(input?.values?.spacing);

  const fact = registry.extract({
    platform: 'gtk',
    operation: input.operation,
    values: input.values,
    location,
  });
  assert.equal(fact.meaning, 'layout.axis');
  assert.deepEqual(fact.diagnostics, []);

  const target = registry.lower(fact, 'gtk');
  assert.equal(target.operation, 'box-allocate');
  assert.deepEqual(target.platformFields, {});
  assert.deepEqual(target.diagnostics, []);
  assert.notEqual(canonical(fact), canonical(target));

  const repeat = repeatPlan(target);
  const flipped = flipAxis(target);
  assert.equal(canonical(repeat), canonical(target));
  assert.notEqual(canonical(flipped), canonical(target));
  assert.notEqual(canonical(flipped), canonical(repeat));

  return { fact, target, repeat, flipped };
}

export function lowerHomogeneousExtracted(input, registry = compile(), location = { file: 'source.ui', line: 47 }) {
  if (input?.operation !== 'Gtk.Box.orientation') {
    throw Error(`expected Gtk.Box.orientation extraction, got ${String(input?.operation)}`);
  }
  validateAxis(input?.values?.axis);
  validateChildren(input?.values?.children);
  validateSpacing(input?.values?.spacing);
  if (input?.values?.homogeneous !== true) {
    throw Error(`expected homogeneous: true on homogeneous control, got ${String(input?.values?.homogeneous)}`);
  }

  const homogeneousFact = registry.extract({
    platform: 'gtk',
    operation: input.operation,
    values: input.values,
    location,
  });
  assert.equal(homogeneousFact.meaning, 'layout.axis');
  assert.equal('homogeneous' in homogeneousFact.fields, false);
  assert.deepEqual(homogeneousFact.source.residual, { homogeneous: true });
  assert.ok(
    homogeneousFact.diagnostics.some((entry) => entry.code === 'platform-specific-field' && entry.field === 'homogeneous'),
  );

  const homogeneousReplayed = registry.lower(homogeneousFact, 'gtk');
  assert.equal(homogeneousReplayed.operation, 'box-allocate');
  assert.deepEqual(homogeneousReplayed.platformFields, { homogeneous: true });
  assert.ok(
    homogeneousReplayed.diagnostics.some((entry) => entry.code === 'platform-specific-field' && entry.field === 'homogeneous'),
  );

  const homogeneousDropped = dropHomogeneousPlatformField(homogeneousReplayed);
  assert.deepEqual(homogeneousDropped.platformFields, {});
  assert.notEqual(canonical(homogeneousDropped), canonical(homogeneousReplayed));

  const homogeneousCrossPlatformWeb = registry.lower(homogeneousFact, 'web');
  assert.equal(homogeneousCrossPlatformWeb.operation, 'flex-layout');
  assert.deepEqual(homogeneousCrossPlatformWeb.platformFields, {});
  assert.ok(
    homogeneousCrossPlatformWeb.diagnostics.some(
      (entry) => entry.code === 'check-platform-semantics' && entry.platform === 'gtk' && entry.detail === GTK_AXIS_LOSS,
    ),
  );

  return {
    homogeneousFact,
    homogeneousDropped,
    homogeneousReplayed,
    homogeneousCrossPlatformWeb,
  };
}

export function lowerCase(sourceInput, homogeneousInput, registry = compile()) {
  const primary = lowerExtracted(sourceInput, registry);
  const homogeneous = lowerHomogeneousExtracted(homogeneousInput, registry);
  assert.equal(canonical(primary.target.fields), canonical(homogeneous.homogeneousDropped.fields));
  assert.equal(canonical(primary.target.fields), canonical(homogeneous.homogeneousReplayed.fields));
  const lowered = {
    ...primary,
    ...homogeneous,
  };
  const hashes = Object.fromEntries(
    Object.entries(lowered).map(([key, value]) => [key, sha256Text(canonical(value))]),
  );
  return { ...lowered, hashes };
}

export function lowerDirectory(rootDir, registry = compile()) {
  const cases = [];
  for (const width of VIEWPORTS) {
    for (const scale of SCALES) {
      const dir = join(rootDir, `${width}-${scale}`);
      const sourceInput = JSON.parse(readFileSync(join(dir, 'read.json'), 'utf8'));
      const homogeneousInput = JSON.parse(readFileSync(join(dir, 'read-homogeneous.json'), 'utf8'));
      const lowered = lowerCase(sourceInput, homogeneousInput, registry);
      writeFileSync(join(dir, 'lowered.json'), `${JSON.stringify(lowered, null, 2)}\n`);
      cases.push({ width, scale, hashes: lowered.hashes });
    }
  }
  return { cases };
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const outDir = process.argv[2];
  if (!outDir) {
    throw Error('usage: node lower.mjs <out-dir>');
  }
  const summary = lowerDirectory(outDir);
  console.log(JSON.stringify(summary));
}
