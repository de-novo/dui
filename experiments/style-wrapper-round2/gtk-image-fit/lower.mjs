import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { compile } from '../../platform-style-rules/registry.mjs';

const here = dirname(fileURLToPath(import.meta.url));
export const VIEWPORTS = [390, 1440];
export const SCALES = [1, 2];
export const GTK_IMAGE_FIT_LOSS = 'content-fit scales a GdkPaintable. The paintable intrinsic size can be absent until the paintable loads.';
export const WEB_IMAGE_FIT_LOSS = 'intrinsic-ratio';
export const VALID_GTK_FITS = new Set(['contain', 'cover', 'fill', 'scale-down']);
const ASSET_ID_RE = /^[a-z0-9-]+#[0-9a-f]{16}$/;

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

export function validateAsset(asset) {
  if (typeof asset !== 'string' || !ASSET_ID_RE.test(asset)) {
    throw Error(`image.fit asset must be a stable "<key>#<sha16>" identifier, got ${String(asset)}`);
  }
  return asset;
}

export function validateFit(fit) {
  if (!VALID_GTK_FITS.has(fit)) {
    throw Error(`unsupported GTK image.fit value: ${String(fit)}`);
  }
  return fit;
}

export function validateIntrinsicSize(size) {
  if (!size || typeof size !== 'object' || Array.isArray(size)) {
    throw Error('image.fit intrinsicSize must be an object');
  }
  if (!Number.isInteger(size.width) || size.width <= 0) {
    throw Error(`image.fit intrinsicSize.width must be a positive integer, got ${String(size.width)}`);
  }
  if (!Number.isInteger(size.height) || size.height <= 0) {
    throw Error(`image.fit intrinsicSize.height must be a positive integer, got ${String(size.height)}`);
  }
  return size;
}

export function validateImageFitValues(values) {
  if (!values || typeof values !== 'object' || Array.isArray(values)) {
    throw Error('image.fit values must be an object');
  }
  validateAsset(values.asset);
  validateFit(values.fit);
  validateIntrinsicSize(values.intrinsicSize);
  return values;
}

function assertPlan(plan) {
  if (plan?.operation !== 'paint-picture') {
    throw Error(`expected paint-picture plan, got ${String(plan?.operation)}`);
  }
  validateImageFitValues(plan?.fields);
}

export function repeatPlan(plan) {
  assertPlan(plan);
  return structuredClone(plan);
}

export function changeFit(plan, nextFit, kind = 'fit-change') {
  assertPlan(plan);
  validateFit(nextFit);
  const next = structuredClone(plan);
  const from = next.fields.fit;
  next.fields.fit = nextFit;
  next.control = {
    kind,
    field: 'fit',
    from,
    to: nextFit,
  };
  if (canonical(plan.fields) === canonical(next.fields)) {
    throw Error('identical-source-to-itself');
  }
  return next;
}

export function changeAsset(plan, nextAsset, kind = 'asset-swap') {
  assertPlan(plan);
  validateAsset(nextAsset);
  const next = structuredClone(plan);
  const from = next.fields.asset;
  next.fields.asset = nextAsset;
  next.control = {
    kind,
    field: 'asset',
    from,
    to: nextAsset,
  };
  if (canonical(plan.fields) === canonical(next.fields)) {
    throw Error('identical-source-to-itself');
  }
  return next;
}

export function lowerExtracted(
  input,
  registry = compile(),
  location = { file: 'source.ui', line: 21 },
  controls = JSON.parse(readFileSync(join(here, 'authored.json'), 'utf8')).controls,
) {
  if (input?.operation !== 'Gtk.Picture.content-fit') {
    throw Error(`expected Gtk.Picture.content-fit extraction, got ${String(input?.operation)}`);
  }
  validateImageFitValues(input.values);

  const fact = registry.extract({
    platform: 'gtk',
    operation: input.operation,
    values: input.values,
    location,
  });
  assert.equal(fact.meaning, 'image.fit');
  assert.deepEqual(fact.diagnostics, []);
  assert.deepEqual(fact.source.residual, {});

  const target = registry.lower(fact, 'gtk');
  assert.equal(target.operation, 'paint-picture');
  assert.deepEqual(target.platformFields, {});
  assert.deepEqual(target.diagnostics, []);
  assert.notEqual(canonical(fact), canonical(target));

  const repeat = repeatPlan(target);
  const fitCover = changeFit(target, controls.fitCover.fit, 'fit-cover');
  const fitFill = changeFit(target, controls.fitFill.fit, 'fit-fill');
  const fitScaleDown = changeFit(target, controls.fitScaleDown.fit, 'fit-scale-down');
  const assetSwapped = changeAsset(target, controls.assetSwapped.asset, 'asset-swapped');

  assert.equal(canonical(repeat), canonical(target));
  for (const variant of [fitCover, fitFill, fitScaleDown, assetSwapped]) {
    assert.notEqual(canonical(variant.fields), canonical(target.fields));
  }

  const primaryCrossPlatformWeb = registry.lower(fact, 'web');
  assert.equal(primaryCrossPlatformWeb.operation, 'replaced-image');
  assert.deepEqual(primaryCrossPlatformWeb.platformFields, {});
  assert.ok(
    primaryCrossPlatformWeb.diagnostics.some(
      (entry) => entry.code === 'check-platform-semantics'
        && entry.platform === 'gtk'
        && entry.detail === GTK_IMAGE_FIT_LOSS,
    ),
  );
  assert.ok(
    primaryCrossPlatformWeb.diagnostics.some(
      (entry) => entry.code === 'check-platform-semantics'
        && entry.platform === 'web'
        && entry.detail === WEB_IMAGE_FIT_LOSS,
    ),
  );

  return {
    fact,
    target,
    repeat,
    fitCover,
    fitFill,
    fitScaleDown,
    assetSwapped,
    primaryCrossPlatformWeb,
  };
}

export function lowerSmallControl(
  smallInput,
  registry = compile(),
  location = { file: 'source.ui', line: 58 },
  controls = JSON.parse(readFileSync(join(here, 'authored.json'), 'utf8')).controls,
) {
  if (smallInput?.operation !== 'Gtk.Picture.content-fit') {
    throw Error(`expected Gtk.Picture.content-fit extraction, got ${String(smallInput?.operation)}`);
  }
  validateImageFitValues(smallInput.values);

  const smallFact = registry.extract({
    platform: 'gtk',
    operation: smallInput.operation,
    values: smallInput.values,
    location,
  });
  assert.equal(smallFact.meaning, 'image.fit');
  assert.deepEqual(smallFact.diagnostics, []);
  assert.deepEqual(smallFact.source.residual, {});

  const smallTarget = registry.lower(smallFact, 'gtk');
  assert.equal(smallTarget.operation, 'paint-picture');
  assert.deepEqual(smallTarget.platformFields, {});
  assert.deepEqual(smallTarget.diagnostics, []);

  const smallContain = changeFit(smallTarget, controls.smallContain.fit, 'small-contain');
  const smallCover = changeFit(smallTarget, controls.smallCover.fit, 'small-cover');
  const smallFill = changeFit(smallTarget, controls.smallFill.fit, 'small-fill');

  for (const variant of [smallContain, smallCover, smallFill]) {
    assert.notEqual(canonical(variant.fields), canonical(smallTarget.fields));
  }

  const smallCrossPlatformWeb = registry.lower(smallFact, 'web');
  assert.equal(smallCrossPlatformWeb.operation, 'replaced-image');
  assert.deepEqual(smallCrossPlatformWeb.platformFields, {});
  assert.ok(
    smallCrossPlatformWeb.diagnostics.some(
      (entry) => entry.code === 'check-platform-semantics'
        && entry.platform === 'gtk'
        && entry.detail === GTK_IMAGE_FIT_LOSS,
    ),
  );

  return {
    smallFact,
    smallTarget,
    smallContain,
    smallCover,
    smallFill,
    smallCrossPlatformWeb,
  };
}

export function lowerCase(
  sourceInput,
  smallInput,
  registry = compile(),
  controls = JSON.parse(readFileSync(join(here, 'authored.json'), 'utf8')).controls,
) {
  const primary = lowerExtracted(sourceInput, registry, { file: 'source.ui', line: 21 }, controls);
  const small = lowerSmallControl(smallInput, registry, { file: 'source.ui', line: 58 }, controls);
  const lowered = {
    ...primary,
    ...small,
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
      const smallInput = JSON.parse(readFileSync(join(dir, 'read-small.json'), 'utf8'));
      const lowered = lowerCase(sourceInput, smallInput, registry, authored.controls);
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
