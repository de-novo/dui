import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { compile } from '../../platform-style-rules/registry.mjs';

export const VIEWPORTS = [390, 1440];
export const SCALES = [1, 2];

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

export function validateDirection(direction) {
  if (direction !== 'ltr' && direction !== 'rtl') {
    throw Error(`unsupported inline direction: ${String(direction)}`);
  }
  return direction;
}

export function validateRuns(runs) {
  if (!Array.isArray(runs) || runs.length < 3) {
    throw Error('flow.inline requires at least three runs with an anchored widget between text runs');
  }
  const anchorIndices = [];
  for (let index = 0; index < runs.length; index += 1) {
    const run = runs[index];
    if (!run || typeof run !== 'object') {
      throw Error(`invalid run at index ${index}`);
    }
    if (run.kind === 'text') {
      if (typeof run.text !== 'string' || run.text.trim().length === 0) {
        throw Error(`empty text run at index ${index}`);
      }
    } else if (run.kind === 'anchor') {
      if (typeof run.widget !== 'string' || run.widget.trim().length === 0) {
        throw Error(`empty anchor widget id at index ${index}`);
      }
      anchorIndices.push(index);
    } else {
      throw Error(`unknown run kind at index ${index}: ${String(run.kind)}`);
    }
  }
  if (anchorIndices.length !== 1) {
    throw Error(`expected exactly one anchor run, found ${anchorIndices.length}`);
  }
  const anchorIndex = anchorIndices[0];
  if (anchorIndex === 0 || anchorIndex === runs.length - 1) {
    throw Error('anchor run must sit between two text runs in the source fixture');
  }
  const before = runs[anchorIndex - 1];
  const after = runs[anchorIndex + 1];
  if (before.kind !== 'text' || after.kind !== 'text') {
    throw Error('anchor run must be flanked by text runs');
  }
  if (before.text.trim() === after.text.trim()) {
    throw Error('flanking text runs must be distinguishable');
  }
  return anchorIndex;
}

export function repeatPlan(plan) {
  if (plan?.operation !== 'text-child-anchor') {
    throw Error(`expected text-child-anchor plan, got ${String(plan?.operation)}`);
  }
  return structuredClone(plan);
}

export function moveAnchor(plan, position = 'end') {
  if (plan?.operation !== 'text-child-anchor') {
    throw Error(`expected text-child-anchor plan, got ${String(plan?.operation)}`);
  }
  const runs = plan?.fields?.runs;
  if (!Array.isArray(runs) || runs.length < 2) {
    throw Error('plan has no runs to move an anchor across');
  }
  const fromIndex = runs.findIndex((run) => run?.kind === 'anchor');
  if (fromIndex < 0) {
    throw Error('plan has no anchor run');
  }
  const toIndex = position === 'end'
    ? runs.length - 1
    : position === 'start'
      ? 0
      : position;
  if (!Number.isInteger(toIndex) || toIndex < 0 || toIndex >= runs.length) {
    throw Error(`invalid target anchor index: ${String(position)}`);
  }
  if (toIndex === fromIndex) {
    throw Error('identical-source-to-itself');
  }
  const next = structuredClone(plan);
  const [anchor] = next.fields.runs.splice(fromIndex, 1);
  next.fields.runs.splice(toIndex, 0, anchor);
  next.falsifier = {
    kind: 'moved-anchor',
    widget: anchor.widget,
    fromIndex,
    toIndex,
  };
  if (canonical(plan) === canonical(next)) {
    throw Error('identical-source-to-itself');
  }
  return next;
}

export function lowerExtracted(input, registry = compile(), location = { file: 'source.ui', line: 2 }) {
  if (input?.operation !== 'Gtk.TextView.anchor') {
    throw Error(`expected Gtk.TextView.anchor extraction, got ${String(input?.operation)}`);
  }
  validateRuns(input?.values?.runs);
  validateDirection(input?.values?.direction);

  const fact = registry.extract({
    platform: 'gtk',
    operation: input.operation,
    values: input.values,
    location,
  });
  assert.equal(fact.meaning, 'flow.inline');
  assert.deepEqual(fact.diagnostics, []);

  const target = registry.lower(fact, 'gtk');
  assert.equal(target.operation, 'text-child-anchor');
  assert.deepEqual(target.diagnostics, []);
  assert.notEqual(canonical(fact), canonical(target));

  const repeat = repeatPlan(target);
  const moved = moveAnchor(target, 'end');
  assert.equal(canonical(repeat), canonical(target));
  assert.notEqual(canonical(moved), canonical(target));
  assert.notEqual(canonical(moved), canonical(repeat));

  const hashes = {
    fact: sha256Text(canonical(fact)),
    target: sha256Text(canonical(target)),
    repeat: sha256Text(canonical(repeat)),
    moved: sha256Text(canonical(moved)),
  };
  return { fact, target, repeat, moved, hashes };
}

export function lowerDirectory(rootDir, registry = compile()) {
  const cases = [];
  for (const width of VIEWPORTS) {
    for (const scale of SCALES) {
      const dir = join(rootDir, `${width}-${scale}`);
      const input = JSON.parse(readFileSync(join(dir, 'read.json'), 'utf8'));
      const lowered = lowerExtracted(input, registry);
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
