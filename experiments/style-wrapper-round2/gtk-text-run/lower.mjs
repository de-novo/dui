import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { compile } from '../../platform-style-rules/registry.mjs';

const here = dirname(fileURLToPath(import.meta.url));
export const VIEWPORTS = [390, 1440];
export const SCALES = [1, 2];
export const GTK_TEXT_RUN_LOSS = 'GtkLabel uses one Pango layout. Markup is not a CSS font-feature run list.';
export const WEB_TEXT_RUN_LOSS = 'fallback-and-features';
export const VALID_FONT_UNITS = new Set(['px', 'pt']);
export const VALID_FONT_STYLES = new Set(['normal', 'italic', 'oblique']);
export const VALID_DIRECTIONS = new Set(['ltr', 'rtl']);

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

export function validateText(text) {
  if (typeof text !== 'string' || text.length === 0) {
    throw Error(`text.run text must be a non-empty string, got ${String(text)}`);
  }
  return text;
}

export function validateFont(font) {
  if (!font || typeof font !== 'object' || Array.isArray(font)) {
    throw Error('text.run font must be an object');
  }
  if (typeof font.family !== 'string' || font.family.trim().length === 0) {
    throw Error(`text.run font.family must be a non-empty string, got ${String(font.family)}`);
  }
  if (typeof font.size !== 'number' || !Number.isFinite(font.size) || font.size <= 0) {
    throw Error(`text.run font.size must be a positive finite number, got ${String(font.size)}`);
  }
  if (!VALID_FONT_UNITS.has(font.unit)) {
    throw Error(`unsupported text.run font.unit: ${String(font.unit)}`);
  }
  if (!Number.isInteger(font.weight) || font.weight < 100 || font.weight > 1000) {
    throw Error(`invalid text.run font.weight: ${String(font.weight)}`);
  }
  if (!VALID_FONT_STYLES.has(font.style)) {
    throw Error(`unsupported text.run font.style: ${String(font.style)}`);
  }
  return font;
}

export function validateLanguage(language) {
  if (typeof language !== 'string' || !/^[a-z]{2,3}(?:-[a-z0-9]{2,8})*$/i.test(language)) {
    throw Error(`invalid text.run language tag: ${String(language)}`);
  }
  return language;
}

export function validateDirection(direction) {
  if (!VALID_DIRECTIONS.has(direction)) {
    throw Error(`unsupported text.run direction: ${String(direction)}`);
  }
  return direction;
}

export function validateTextRunValues(values) {
  if (!values || typeof values !== 'object' || Array.isArray(values)) {
    throw Error('text.run values must be an object');
  }
  validateText(values.text);
  validateFont(values.font);
  validateLanguage(values.language);
  validateDirection(values.direction);
  return values;
}

function assertPlan(plan) {
  if (plan?.operation !== 'pango-layout') {
    throw Error(`expected pango-layout plan, got ${String(plan?.operation)}`);
  }
  validateTextRunValues(plan?.fields);
}

export function repeatPlan(plan) {
  assertPlan(plan);
  return structuredClone(plan);
}

export function changeText(plan, nextText) {
  assertPlan(plan);
  validateText(nextText);
  const next = structuredClone(plan);
  const from = next.fields.text;
  next.fields.text = nextText;
  next.control = {
    kind: 'text-change',
    field: 'text',
    from,
    to: nextText,
  };
  if (canonical(plan.fields) === canonical(next.fields)) {
    throw Error('identical-source-to-itself');
  }
  return next;
}

export function changeFontSize(plan, nextSize) {
  assertPlan(plan);
  const next = structuredClone(plan);
  const fromSize = next.fields.font.size;
  next.fields.font.size = nextSize;
  validateFont(next.fields.font);
  next.control = {
    kind: 'font-size-change',
    field: 'font',
    property: 'size',
    fromSize,
    toSize: nextSize,
  };
  if (canonical(plan.fields) === canonical(next.fields)) {
    throw Error('identical-source-to-itself');
  }
  return next;
}

export function changeFontFamily(plan, nextFamily) {
  assertPlan(plan);
  const next = structuredClone(plan);
  const fromFamily = next.fields.font.family;
  next.fields.font.family = nextFamily;
  validateFont(next.fields.font);
  next.control = {
    kind: 'font-family-fallback',
    field: 'font',
    property: 'family',
    fromFamily,
    toFamily: nextFamily,
  };
  if (canonical(plan.fields) === canonical(next.fields)) {
    throw Error('identical-source-to-itself');
  }
  return next;
}

export function changeLanguage(plan, nextLanguage) {
  assertPlan(plan);
  validateLanguage(nextLanguage);
  const next = structuredClone(plan);
  const from = next.fields.language;
  next.fields.language = nextLanguage;
  next.control = {
    kind: 'language-change',
    field: 'language',
    from,
    to: nextLanguage,
  };
  if (canonical(plan.fields) === canonical(next.fields)) {
    throw Error('identical-source-to-itself');
  }
  return next;
}

export function changeDirection(plan, nextDirection, kind = 'direction-change') {
  assertPlan(plan);
  validateDirection(nextDirection);
  const next = structuredClone(plan);
  const from = next.fields.direction;
  next.fields.direction = nextDirection;
  next.control = {
    kind,
    field: 'direction',
    from,
    to: nextDirection,
  };
  if (canonical(plan.fields) === canonical(next.fields)) {
    throw Error('identical-source-to-itself');
  }
  return next;
}

export function lowerDirectionExplicitAutoDir(
  input,
  nextDirection,
  autoDir,
  registry = compile(),
  location = { file: 'source.ui', line: 2 },
) {
  if (input?.operation !== 'Gtk.Label') {
    throw Error(`expected Gtk.Label extraction, got ${String(input?.operation)}`);
  }
  validateTextRunValues(input.values);
  validateDirection(nextDirection);
  if (typeof autoDir !== 'boolean') {
    throw Error(`pangoAutoDir must be boolean, got ${String(autoDir)}`);
  }
  const values = {
    ...structuredClone(input.values),
    direction: nextDirection,
    pangoAutoDir: autoDir,
  };
  const fact = registry.extract({
    platform: 'gtk',
    operation: input.operation,
    values,
    location,
  });
  assert.equal(fact.meaning, 'text.run');
  assert.equal('pangoAutoDir' in fact.fields, false);
  assert.deepEqual(fact.source.residual, { pangoAutoDir: autoDir });
  assert.ok(
    fact.diagnostics.some(
      (entry) => entry.code === 'platform-specific-field' && entry.field === 'pangoAutoDir',
    ),
  );

  const loweredGtk = registry.lower(fact, 'gtk');
  assert.equal(loweredGtk.operation, 'pango-layout');
  assert.deepEqual(loweredGtk.platformFields, { pangoAutoDir: autoDir });
  assert.ok(
    loweredGtk.diagnostics.some(
      (entry) => entry.code === 'platform-specific-field' && entry.field === 'pangoAutoDir',
    ),
  );
  loweredGtk.control = {
    kind: 'direction-rtl-explicit-auto-dir',
    field: 'direction',
    from: input.values.direction,
    to: nextDirection,
    pangoAutoDir: autoDir,
  };

  const loweredWeb = registry.lower(fact, 'web');
  assert.equal(loweredWeb.operation, 'shape-text');
  assert.deepEqual(loweredWeb.platformFields, {});
  assert.ok(
    loweredWeb.diagnostics.some(
      (entry) => entry.code === 'check-platform-semantics' && entry.platform === 'gtk' && entry.detail === GTK_TEXT_RUN_LOSS,
    ),
  );

  return { fact, loweredGtk, loweredWeb };
}

export function lowerExtracted(
  input,
  registry = compile(),
  location = { file: 'source.ui', line: 2 },
  controls = JSON.parse(readFileSync(join(here, 'authored.json'), 'utf8')).controls,
) {
  if (input?.operation !== 'Gtk.Label') {
    throw Error(`expected Gtk.Label extraction, got ${String(input?.operation)}`);
  }
  validateTextRunValues(input.values);

  const fact = registry.extract({
    platform: 'gtk',
    operation: input.operation,
    values: input.values,
    location,
  });
  assert.equal(fact.meaning, 'text.run');
  assert.deepEqual(fact.diagnostics, []);
  assert.deepEqual(fact.source.residual, {});

  const target = registry.lower(fact, 'gtk');
  assert.equal(target.operation, 'pango-layout');
  assert.deepEqual(target.platformFields, {});
  assert.deepEqual(target.diagnostics, []);
  assert.notEqual(canonical(fact), canonical(target));

  const repeat = repeatPlan(target);
  const textChanged = changeText(target, controls.textChanged.text);
  const fontSize = changeFontSize(target, controls.fontSize.size);
  const fontFallback = changeFontFamily(target, controls.fontFallback.family);
  const languageChanged = changeLanguage(target, controls.languageChanged.language);
  const directionRtlAuto = changeDirection(target, controls.directionRtl.direction, 'direction-rtl-default-auto-dir');
  const explicit = lowerDirectionExplicitAutoDir(
    input,
    controls.directionRtl.direction,
    false,
    registry,
    location,
  );

  assert.equal(canonical(repeat), canonical(target));
  for (const variant of [textChanged, fontSize, fontFallback, languageChanged, directionRtlAuto, explicit.loweredGtk]) {
    assert.notEqual(canonical(variant.fields), canonical(target.fields));
  }
  assert.equal(canonical(directionRtlAuto.fields), canonical(explicit.loweredGtk.fields));
  assert.notEqual(canonical(directionRtlAuto.platformFields), canonical(explicit.loweredGtk.platformFields));

  const primaryCrossPlatformWeb = registry.lower(fact, 'web');
  assert.equal(primaryCrossPlatformWeb.operation, 'shape-text');
  assert.deepEqual(primaryCrossPlatformWeb.platformFields, {});
  assert.ok(
    primaryCrossPlatformWeb.diagnostics.some(
      (entry) => entry.code === 'check-platform-semantics' && entry.platform === 'gtk' && entry.detail === GTK_TEXT_RUN_LOSS,
    ),
  );
  assert.ok(
    primaryCrossPlatformWeb.diagnostics.some(
      (entry) => entry.code === 'check-platform-semantics' && entry.platform === 'web' && entry.detail === WEB_TEXT_RUN_LOSS,
    ),
  );

  return {
    fact,
    target,
    repeat,
    textChanged,
    fontSize,
    fontFallback,
    languageChanged,
    directionRtlAuto,
    directionRtlExplicitFact: explicit.fact,
    directionRtlExplicit: explicit.loweredGtk,
    directionRtlExplicitWeb: explicit.loweredWeb,
    primaryCrossPlatformWeb,
  };
}

export function lowerNeutralControl(
  neutralInput,
  registry = compile(),
  location = { file: 'source.ui', line: 23 },
  controls = JSON.parse(readFileSync(join(here, 'authored.json'), 'utf8')).controls,
) {
  if (neutralInput?.operation !== 'Gtk.Label') {
    throw Error(`expected Gtk.Label extraction, got ${String(neutralInput?.operation)}`);
  }
  validateTextRunValues(neutralInput.values);

  const neutralFact = registry.extract({
    platform: 'gtk',
    operation: neutralInput.operation,
    values: neutralInput.values,
    location,
  });
  assert.equal(neutralFact.meaning, 'text.run');
  assert.deepEqual(neutralFact.diagnostics, []);
  assert.deepEqual(neutralFact.source.residual, {});

  const neutralTarget = registry.lower(neutralFact, 'gtk');
  assert.equal(neutralTarget.operation, 'pango-layout');
  assert.deepEqual(neutralTarget.platformFields, {});
  assert.deepEqual(neutralTarget.diagnostics, []);

  const neutralRtl = changeDirection(
    neutralTarget,
    controls.directionRtl.direction,
    'neutral-direction-rtl-default-auto-dir',
  );
  assert.notEqual(canonical(neutralRtl.fields), canonical(neutralTarget.fields));

  return {
    neutralFact,
    neutralTarget,
    neutralRtl,
  };
}

export function lowerCase(
  sourceInput,
  neutralInput,
  registry = compile(),
  controls = JSON.parse(readFileSync(join(here, 'authored.json'), 'utf8')).controls,
) {
  const primary = lowerExtracted(sourceInput, registry, { file: 'source.ui', line: 2 }, controls);
  const neutral = lowerNeutralControl(neutralInput, registry, { file: 'source.ui', line: 23 }, controls);
  const lowered = {
    ...primary,
    ...neutral,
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
      const neutralInput = JSON.parse(readFileSync(join(dir, 'read-neutral.json'), 'utf8'));
      const lowered = lowerCase(sourceInput, neutralInput, registry, authored.controls);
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
