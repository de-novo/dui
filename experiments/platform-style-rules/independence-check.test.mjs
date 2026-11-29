import assert from 'node:assert/strict';
import { test } from 'node:test';
import { mkdtempSync, mkdirSync, readFileSync, rmSync, writeFileSync, existsSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import {
  GUARD_SCOPE,
  PROBE_NAMES,
  classifyManifest,
  discoverPlatformJson,
  evaluateGuard,
  loadInventory,
} from './independence-check.mjs';

const checkout = fileURLToPath(new URL('../../', import.meta.url));
const source = readFileSync(new URL('./independence-check.mjs', import.meta.url), 'utf8');

test('the portable check keeps fifteen probes and no machine or unpublished benchmark paths', () => {
  assert.equal(PROBE_NAMES.length, 15);
  assert.equal(new Set(PROBE_NAMES).size, 15);
  for (const needle of ['/Users/', '/home/user', '/tmp/trace-sites', 'Minga' + 'laba', 'astro-' + 'paper']) {
    assert.equal(source.includes(needle), false, needle);
  }
  assert.equal(source.includes("['compose','swiftui','uikit','view','web']"), false);
  assert.equal(GUARD_SCOPE.universalExclusion, false);
  assert.match(GUARD_SCOPE.claim, /does not establish universal exclusion/);
  assert.ok(GUARD_SCOPE.blindSpots.length >= 5);
});

test('platform filenames are discovered, and a new name is not a closed-list failure', () => {
  const dir = mkdtempSync(join(tmpdir(), 'platforms-'));
  try {
    writeFileSync(join(dir, 'zz-extra.json'), '{"id":"zz-extra"}\n');
    mkdirSync(join(dir, 'next'));
    writeFileSync(join(dir, 'next', 'aa-nested.json'), '{"id":"aa-nested","reuse":"zz-extra"}\n');
    assert.deepEqual(discoverPlatformJson(dir), ['next/aa-nested.json', 'zz-extra.json']);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
  const allowed = evaluateGuard([{
    path: 'experiments/platform-style-rules/platforms/extra-shell.json',
    role: 'reusable-mapping',
    scope: 'platform-columns',
    text: '{"id":"extra-shell"}\n',
    missing: false,
  }]);
  assert.equal(allowed.ok, true);
  assert.deepEqual(allowed.violations, []);
  const platformTerms = evaluateGuard([{
    path: 'experiments/platform-style-rules/platforms/sample.json',
    role: 'reusable-mapping', scope: 'platform-columns', missing: false,
    text: '{"read":"topLeading","draw":"fixed","loss":"revert"}',
  }]);
  assert.equal(platformTerms.ok, true);
});

test('an injected reusable sample is rejected without writing the checkout', () => {
  const samplePath = join(checkout, 'experiments/platform-style-rules/platforms/injected-sample.json');
  assert.equal(existsSync(samplePath), false);
  const text = [
    '.badge { color: #921c36 }',
    'asset ./mark.png',
    'path src/image-fit.tsx',
    'alignment topLeading topStart',
    'label Ada',
    'projects obora Cal.com shadcn dui.sh',
  ].join('\n');
  const verdict = evaluateGuard([{
    path: 'experiments/platform-style-rules/platforms/injected-sample.json',
    role: 'reusable-mapping',
    scope: 'injected-sample',
    text,
    missing: false,
  }]);
  assert.equal(verdict.ok, false);
  const identities = new Set(verdict.violations.filter((item) => item.kind === 'project-identity').map((item) => item.id));
  assert.deepEqual([...identities].sort(), ['Cal.com', 'dui.sh', 'obora', 'shadcn']);
  for (const id of ['class:badge', 'asset:./mark.png', 'path:src/image-fit.tsx', 'color:#921c36', 'text:Ada']) {
    assert.ok(verdict.violations.some((item) => item.id === id), id);
  }
  assert.equal(existsSync(samplePath), false);
  const named = evaluateGuard([{
    path: 'experiments/platform-style-rules/platforms/obora.json',
    role: 'reusable-mapping',
    scope: 'platform-columns',
    text: '{"id":"sample"}\n',
    missing: false,
  }]);
  assert.equal(named.ok, false);
  assert.ok(named.violations.some((item) => item.id === 'obora' && item.where === 'path'));
});

test('oracle and fixture roles keep fixture literals, and a missing file is not a pass', () => {
  const literals = '.badge { color: #921c36 } src/image-fit.tsx ./mark.png topLeading';
  const oracle = evaluateGuard([{
    path: 'experiments/run39-rule-fixtures/score.mjs',
    role: 'oracle',
    scope: 'oracle',
    text: literals,
    missing: false,
  }]);
  assert.equal(oracle.ok, true);
  const fixture = evaluateGuard([{
    path: 'experiments/style-wrapper-round2/fit/fit.mjs',
    role: 'generic-fixture',
    scope: 'fit-sources',
    text: literals,
    missing: false,
  }]);
  assert.equal(fixture.ok, true);
  const identified = evaluateGuard([{
    path: 'experiments/style-wrapper-round2/fit/fit.mjs',
    role: 'generic-fixture',
    scope: 'fit-sources',
    text: literals + '\nCal.com\n',
    missing: false,
  }]);
  assert.equal(identified.ok, false);
  assert.ok(identified.violations.some((item) => item.id === 'Cal.com'));
  const namedFixture = evaluateGuard([{
    path: 'experiments/style-wrapper-round2/fit/obora/page.swift',
    role: 'generic-fixture', scope: 'fit-sources', text: '', missing: false,
  }]);
  assert.equal(namedFixture.ok, false);
  assert.equal(namedFixture.violations[0].where, 'path');
  const timing = evaluateGuard([{
    path: 'experiments/model-efficiency/trace/cal-config.json',
    role: 'timing-workload',
    scope: 'timing-manifest',
    text: '{"project":"bench/cal","needle":"Cal.com","file":"index.html","widths":[390]}',
    missing: false,
  }]);
  assert.equal(timing.ok, true);
  const missing = evaluateGuard([{
    path: 'experiments/platform-style-rules/platforms/missing.json',
    role: 'reusable-mapping',
    scope: 'platform-columns',
    text: null,
    missing: true,
  }]);
  assert.equal(missing.ok, false);
  assert.equal(missing.missing[0].status, 'absent');
  assert.equal(missing.missing[0].pass, false);
  assert.equal(missing.missing.some((item) => item.pass === true), false);
});

test('the live inventory distinguishes fixtures from timing workloads', () => {
  const inventory = loadInventory();
  assert.ok(inventory.length > 0);
  for (const item of inventory) {
    assert.equal(item.path.startsWith('/'), false, item.path);
    assert.equal(item.path.includes('/Users/'), false);
    assert.equal(item.path.includes('/home/'), false);
    assert.equal(item.path.includes('\\'), false);
  }
  const byPath = new Map(inventory.map((item) => [item.path, item]));
  assert.equal(byPath.get('experiments/wrapper-followup/web/wrapper.mjs').role, 'reusable-mapping');
  for (const file of ['read', 'drawer', 'box']) {
    const input = byPath.get(`experiments/style-wrapper-round2/web-registered-input/${file}.mjs`);
    assert.equal(input?.role, 'reusable-mapping', file);
  }
  assert.equal(byPath.get('experiments/run39-rule-fixtures/score.mjs').role, 'oracle');
  assert.equal(byPath.get('experiments/style-wrapper-round2/fit/fit.mjs').role, 'generic-fixture');
  assert.equal(byPath.get('experiments/wrapper-followup/ios/plan.mjs').role, 'generic-fixture');
  assert.equal(byPath.get('experiments/model-efficiency/trace/astro-config.json').role, 'timing-workload');
  assert.equal(byPath.get('experiments/style-wrapper-round2/invalidation-inputs/manifest.json').role, 'timing-workload');
  for (const name of ['electron', 'gpui', 'gtk', 'tauri', 'winui', 'wpf', 'web']) {
    assert.ok(inventory.some((item) => item.scope === 'platform-columns' && item.path === `experiments/platform-style-rules/platforms/${name}.json`), name);
  }
  const guard = evaluateGuard(inventory);
  assert.deepEqual(guard.violations, []);
  assert.deepEqual(guard.missing, []);
  assert.equal(guard.ok, true);
  assert.equal(guard.universalExclusion, false);
  assert.equal(classifyManifest({ project: 'bench/app', needle: 'marker', file: 'index.html', widths: [390] }), 'timing-benchmark-app-manifest');
  assert.equal(classifyManifest({ rows: [{ id: 'image.fit' }], mark: { sha256: 'abc' } }), 'style-fixture-inventory');
  assert.notEqual(
    classifyManifest({ project: 'bench/app', needle: 'marker', file: 'index.html', widths: [390] }),
    'style-fixture-inventory',
  );
});
