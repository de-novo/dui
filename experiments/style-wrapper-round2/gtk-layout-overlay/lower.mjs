import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { compile } from '../../platform-style-rules/registry.mjs';

const here = dirname(fileURLToPath(import.meta.url));
export const VIEWPORTS = [390, 1440];
export const SCALES = [1, 2];
export const GTK_OVERLAY_LOSS = 'The main child is measured. Overlay children can be marked not to affect measurement, which is not CSS absolute positioning.';
export const VALID_ALIGNMENTS = new Set([
  'fill',
  'topStart',
  'topCenter',
  'topEnd',
  'centerStart',
  'center',
  'centerEnd',
  'bottomStart',
  'bottomCenter',
  'bottomEnd',
]);
export const VALID_CHILD_CLIPS = new Set(['visible', 'bounds']);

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

export function validateChildren(children) {
  if (!Array.isArray(children) || children.length < 3) {
    throw Error('layout.overlay requires a main child and at least two overlay children');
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

export function validateAlignment(alignment, children) {
  if (!alignment || typeof alignment !== 'object' || Array.isArray(alignment)) {
    throw Error('layout.overlay alignment must be a per-child map');
  }
  const keys = Object.keys(alignment).sort();
  if (canonical(keys) !== canonical([...children].sort())) {
    throw Error('layout.overlay alignment keys must match children');
  }
  for (const id of children) {
    if (!VALID_ALIGNMENTS.has(alignment[id])) {
      throw Error(`unsupported layout.overlay alignment for ${id}: ${String(alignment[id])}`);
    }
  }
  return alignment;
}

export function validateOffsets(offsets, children) {
  if (!offsets || typeof offsets !== 'object' || Array.isArray(offsets)) {
    throw Error('layout.overlay offsets must be a per-child map');
  }
  const keys = Object.keys(offsets).sort();
  if (canonical(keys) !== canonical([...children].sort())) {
    throw Error('layout.overlay offsets keys must match children');
  }
  for (const id of children) {
    const entry = offsets[id];
    if (!entry || typeof entry !== 'object' || Array.isArray(entry)) {
      throw Error(`invalid offset entry for ${id}`);
    }
    for (const edge of ['start', 'top', 'end', 'bottom']) {
      if (!Number.isInteger(entry[edge]) || entry[edge] < 0) {
        throw Error(`invalid layout.overlay offset ${id}.${edge}: ${String(entry[edge])}`);
      }
    }
  }
  return offsets;
}

export function validateChildClip(childClip) {
  if (!VALID_CHILD_CLIPS.has(childClip)) {
    throw Error(`unsupported layout.overlay childClip: ${String(childClip)}`);
  }
  return childClip;
}

export function validateMeasureOverlay(measureOverlay, children) {
  if (!Array.isArray(measureOverlay) || measureOverlay.length === 0) {
    throw Error('measureOverlay must be a non-empty array of overlay child IDs');
  }
  const overlays = new Set(children.slice(1));
  const seen = new Set();
  for (const id of measureOverlay) {
    if (!overlays.has(id)) {
      throw Error(`measureOverlay target is not an overlay child: ${String(id)}`);
    }
    if (seen.has(id)) {
      throw Error(`duplicate measureOverlay child: ${id}`);
    }
    seen.add(id);
  }
  return measureOverlay;
}

export function repeatPlan(plan) {
  if (plan?.operation !== 'overlay-child') {
    throw Error(`expected overlay-child plan, got ${String(plan?.operation)}`);
  }
  return structuredClone(plan);
}

export function reorderOverlayLayers(plan) {
  if (plan?.operation !== 'overlay-child') {
    throw Error(`expected overlay-child plan, got ${String(plan?.operation)}`);
  }
  const children = validateChildren(plan?.fields?.children);
  const next = structuredClone(plan);
  const fromOrder = [...children];
  const swapped = [children[0], children[2], children[1], ...children.slice(3)];
  next.fields.children = swapped;
  next.falsifier = {
    kind: 'layer-reorder',
    fromOrder,
    toOrder: swapped,
  };
  if (canonical(plan) === canonical(next)) {
    throw Error('identical-source-to-itself');
  }
  return next;
}

export function shiftOverlayChild(plan, shiftSpec) {
  if (plan?.operation !== 'overlay-child') {
    throw Error(`expected overlay-child plan, got ${String(plan?.operation)}`);
  }
  const children = validateChildren(plan?.fields?.children);
  const child = shiftSpec?.child;
  if (!children.slice(1).includes(child)) {
    throw Error(`shiftedControl child is not an overlay child: ${String(child)}`);
  }
  if (!VALID_ALIGNMENTS.has(shiftSpec?.alignment)) {
    throw Error(`invalid shiftedControl alignment: ${String(shiftSpec?.alignment)}`);
  }
  const next = structuredClone(plan);
  const fromAlignment = next.fields.alignment[child];
  const fromOffsets = structuredClone(next.fields.offsets[child]);
  next.fields.alignment[child] = shiftSpec.alignment;
  next.fields.offsets[child] = structuredClone(shiftSpec.offsets);
  validateAlignment(next.fields.alignment, children);
  validateOffsets(next.fields.offsets, children);
  next.falsifier = {
    kind: 'alignment-offset-shift',
    child,
    fromAlignment,
    toAlignment: shiftSpec.alignment,
    fromOffsets,
    toOffsets: structuredClone(shiftSpec.offsets),
  };
  if (canonical(plan) === canonical(next)) {
    throw Error('identical-source-to-itself');
  }
  return next;
}

export function dropMeasureOverlayPlatformField(plan) {
  if (plan?.operation !== 'overlay-child') {
    throw Error(`expected overlay-child plan, got ${String(plan?.operation)}`);
  }
  const keys = Object.keys(plan.platformFields ?? {});
  if (!keys.includes('measureOverlay')) {
    throw Error('expected measureOverlay platform field to drop');
  }
  const next = structuredClone(plan);
  next.platformFields = {};
  next.control = {
    kind: 'dropped-measure-overlay',
    droppedFields: keys.sort(),
  };
  if (canonical(plan) === canonical(next)) {
    throw Error('identical-source-to-itself');
  }
  return next;
}

export function lowerExtracted(
  input,
  registry = compile(),
  location = { file: 'source.ui', line: 2 },
  shiftSpec = JSON.parse(readFileSync(join(here, 'authored.json'), 'utf8')).shiftedControl,
) {
  if (input?.operation !== 'Gtk.Overlay') {
    throw Error(`expected Gtk.Overlay extraction, got ${String(input?.operation)}`);
  }
  const children = validateChildren(input?.values?.children);
  validateAlignment(input?.values?.alignment, children);
  validateOffsets(input?.values?.offsets, children);
  validateChildClip(input?.values?.childClip);

  const fact = registry.extract({
    platform: 'gtk',
    operation: input.operation,
    values: input.values,
    location,
  });
  assert.equal(fact.meaning, 'layout.overlay');
  assert.deepEqual(fact.diagnostics, []);
  assert.deepEqual(fact.source.residual, {});

  const target = registry.lower(fact, 'gtk');
  assert.equal(target.operation, 'overlay-child');
  assert.deepEqual(target.platformFields, {});
  assert.deepEqual(target.diagnostics, []);
  assert.notEqual(canonical(fact), canonical(target));

  const repeat = repeatPlan(target);
  const reordered = reorderOverlayLayers(target);
  const shifted = shiftOverlayChild(target, shiftSpec);
  assert.equal(canonical(repeat), canonical(target));
  assert.notEqual(canonical(reordered), canonical(target));
  assert.notEqual(canonical(shifted), canonical(target));
  assert.notEqual(canonical(reordered), canonical(shifted));

  const primaryCrossPlatformWeb = registry.lower(fact, 'web');
  assert.equal(primaryCrossPlatformWeb.operation, 'positioned-box');
  assert.deepEqual(primaryCrossPlatformWeb.platformFields, {});
  assert.ok(
    primaryCrossPlatformWeb.diagnostics.some(
      (entry) => entry.code === 'check-platform-semantics' && entry.platform === 'gtk' && entry.detail === GTK_OVERLAY_LOSS,
    ),
  );

  return { fact, target, repeat, reordered, shifted, primaryCrossPlatformWeb };
}

export function lowerMeasureControl(
  measureFalseInput,
  measureTrueInput,
  registry = compile(),
  locations = {
    measureFalse: { file: 'source.ui', line: 69 },
    measureTrue: { file: 'source.ui', line: 136 },
  },
) {
  for (const input of [measureFalseInput, measureTrueInput]) {
    if (input?.operation !== 'Gtk.Overlay') {
      throw Error(`expected Gtk.Overlay extraction, got ${String(input?.operation)}`);
    }
    const children = validateChildren(input?.values?.children);
    validateAlignment(input?.values?.alignment, children);
    validateOffsets(input?.values?.offsets, children);
    validateChildClip(input?.values?.childClip);
  }
  if ('measureOverlay' in (measureFalseInput?.values ?? {})) {
    throw Error('measure-false extraction must not carry measureOverlay');
  }
  validateMeasureOverlay(measureTrueInput?.values?.measureOverlay, measureTrueInput.values.children);

  const measureFalseFact = registry.extract({
    platform: 'gtk',
    operation: measureFalseInput.operation,
    values: measureFalseInput.values,
    location: locations.measureFalse,
  });
  assert.equal(measureFalseFact.meaning, 'layout.overlay');
  assert.deepEqual(measureFalseFact.diagnostics, []);
  assert.deepEqual(measureFalseFact.source.residual, {});

  const measureFalseTarget = registry.lower(measureFalseFact, 'gtk');
  assert.equal(measureFalseTarget.operation, 'overlay-child');
  assert.deepEqual(measureFalseTarget.platformFields, {});
  assert.deepEqual(measureFalseTarget.diagnostics, []);

  const measureTrueFact = registry.extract({
    platform: 'gtk',
    operation: measureTrueInput.operation,
    values: measureTrueInput.values,
    location: locations.measureTrue,
  });
  assert.equal(measureTrueFact.meaning, 'layout.overlay');
  assert.equal('measureOverlay' in measureTrueFact.fields, false);
  assert.deepEqual(measureTrueFact.source.residual, {
    measureOverlay: measureTrueInput.values.measureOverlay,
  });
  assert.ok(
    measureTrueFact.diagnostics.some(
      (entry) => entry.code === 'platform-specific-field' && entry.field === 'measureOverlay',
    ),
  );

  const measureTrueReplayed = registry.lower(measureTrueFact, 'gtk');
  assert.equal(measureTrueReplayed.operation, 'overlay-child');
  assert.deepEqual(measureTrueReplayed.platformFields, {
    measureOverlay: measureTrueInput.values.measureOverlay,
  });
  assert.ok(
    measureTrueReplayed.diagnostics.some(
      (entry) => entry.code === 'platform-specific-field' && entry.field === 'measureOverlay',
    ),
  );

  const measureTrueDropped = dropMeasureOverlayPlatformField(measureTrueReplayed);
  assert.deepEqual(measureTrueDropped.platformFields, {});
  assert.notEqual(canonical(measureTrueDropped), canonical(measureTrueReplayed));

  const measureTrueCrossPlatformWeb = registry.lower(measureTrueFact, 'web');
  assert.equal(measureTrueCrossPlatformWeb.operation, 'positioned-box');
  assert.deepEqual(measureTrueCrossPlatformWeb.platformFields, {});
  assert.ok(
    measureTrueCrossPlatformWeb.diagnostics.some(
      (entry) => entry.code === 'check-platform-semantics' && entry.platform === 'gtk' && entry.detail === GTK_OVERLAY_LOSS,
    ),
  );

  assert.equal(canonical(measureFalseTarget.fields), canonical(measureTrueDropped.fields));
  assert.equal(canonical(measureFalseTarget.fields), canonical(measureTrueReplayed.fields));

  return {
    measureFalseFact,
    measureFalseTarget,
    measureTrueFact,
    measureTrueDropped,
    measureTrueReplayed,
    measureTrueCrossPlatformWeb,
  };
}

export function lowerCase(
  sourceInput,
  measureFalseInput,
  measureTrueInput,
  registry = compile(),
  shiftSpec = JSON.parse(readFileSync(join(here, 'authored.json'), 'utf8')).shiftedControl,
) {
  const primary = lowerExtracted(sourceInput, registry, { file: 'source.ui', line: 2 }, shiftSpec);
  const measure = lowerMeasureControl(measureFalseInput, measureTrueInput, registry);
  const lowered = {
    ...primary,
    ...measure,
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
      const measureFalseInput = JSON.parse(readFileSync(join(dir, 'read-measure-false.json'), 'utf8'));
      const measureTrueInput = JSON.parse(readFileSync(join(dir, 'read-measure-true.json'), 'utf8'));
      const lowered = lowerCase(sourceInput, measureFalseInput, measureTrueInput, registry, authored.shiftedControl);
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
