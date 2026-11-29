import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync, mkdirSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { compile } from '../../platform-style-rules/registry.mjs';

const here = dirname(fileURLToPath(import.meta.url));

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

export function withholdCss(registry = compile()) {
  const location = { file: 'layout-grid.css', line: 1 };
  const fact = registry.extract({
    platform: 'web',
    operation: 'display:grid',
    location,
    values: {
      tracks: { property: 'grid-template-columns', value: '40px 60px', important: false },
      spans: { property: 'grid-column', value: 'span 2', important: false },
    },
  });
  return { fact, plan: registry.lower(fact, 'gtk') };
}

export function lowerNative(native, registry = compile()) {
  if (!Array.isArray(native?.columnWidths) || native.columnWidths.length === 0) {
    throw Error('native placement has no measured column widths');
  }
  if (!Array.isArray(native?.children) || native.children.length === 0) {
    throw Error('native placement has no children');
  }
  const location = {
    file: 'experiments/style-wrapper-round2/gtk-grid-native/evidence/native-placement.json',
    line: 1,
  };
  const items = [];
  const spans = {};
  const placement = [];
  for (const child of native.children) {
    items.push(child.id);
    spans[child.id] = child.width;
    placement.push({
      id: child.id,
      column: child.column,
      row: child.row,
      width: child.width,
      height: child.height,
      color: child.color,
    });
  }
  const fact = registry.extract({
    platform: 'gtk',
    operation: 'Gtk.Grid.attach',
    location,
    values: {
      tracks: native.columnWidths,
      items,
      spans,
      placement,
      rowHeight: native.rowHeight,
      background: native.background,
      columnSpacing: native.columnSpacing,
      rowSpacing: native.rowSpacing,
    },
  });
  const target = registry.lower(fact, 'gtk');
  if (canonical(fact) === canonical(target)) {
    throw Error('target fixture is not distinct from the source fact');
  }
  if (target.operation !== 'grid-attach') {
    throw Error('gtk layout.grid did not lower to grid-attach');
  }
  const changed = changeSpan(target, 'span', 1);
  return { fact, target, changed };
}

export function changeSpan(plan, id, width) {
  const next = structuredClone(plan);
  if (!next.fields?.spans || !Object.hasOwn(next.fields.spans, id)) {
    throw Error(`missing span: ${id}`);
  }
  const placed = next.platformFields?.placement?.find((child) => child.id === id);
  if (!placed) throw Error(`missing placement: ${id}`);
  const previous = next.fields.spans[id];
  if (previous === width && placed.width === width) {
    throw Error('identical-source-to-itself');
  }
  next.fields.spans[id] = width;
  placed.width = width;
  next.change = { id, from: previous, width, kind: 'span-and-attach-width' };
  if (canonical(plan) === canonical(next)) throw Error('identical-source-to-itself');
  return next;
}

function writeJson(path, value) {
  writeFileSync(path, `${JSON.stringify(value, null, 2)}\n`);
}

export function writeFixtures(native, evidence = join(here, 'evidence')) {
  mkdirSync(evidence, { recursive: true });
  const lowered = lowerNative(native);
  const withheld = withholdCss();
  writeJson(join(evidence, 'neutral-fact.json'), lowered.fact);
  writeJson(join(evidence, 'target-fixture.json'), lowered.target);
  writeJson(join(evidence, 'changed-fixture.json'), lowered.changed);
  writeJson(join(evidence, 'withheld-css.json'), withheld);
  return {
    factSha256: sha256Text(canonical(lowered.fact)),
    targetSha256: sha256Text(canonical(lowered.target)),
    changedSha256: sha256Text(canonical(lowered.changed)),
    withheldOperation: withheld.plan.operation ?? null,
  };
}

if (import.meta.url === pathToFileURL(process.argv[1]).href) {
  const native = JSON.parse(readFileSync(join(here, 'evidence', 'native-placement.json'), 'utf8'));
  const summary = writeFixtures(native);
  writeJson(join(here, 'evidence', 'lower-summary.json'), summary);
  console.log(JSON.stringify(summary));
}
