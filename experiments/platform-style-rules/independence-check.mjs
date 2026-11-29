// Portable independence probes and the maintained source-inventory guard.
// Paths in this file are checkout-relative. The guard does not establish
// universal exclusion of project-specific content.
import { spawnSync } from 'node:child_process';
import { existsSync, mkdtempSync, readdirSync, readFileSync, realpathSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, relative, sep } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import assert from 'node:assert/strict';
import { compile } from './registry.mjs';
import { loadRules, rules } from './table.mjs';
import { buildPlan, replay } from '../wrapper-followup/web/wrapper.mjs';
import { archiveDocument } from '../wrapper-followup/web/archive-document.mjs';

const here = dirname(fileURLToPath(import.meta.url));
const root = dirname(dirname(here));

export const PROBE_NAMES = [
  'syntax-node-check',
  'registry-unit-tests',
  'registry-ignores-fixture-values-and-paths',
  'overlay-keeps-nonfixture-clip-and-drops-paint-keys',
  'read-keys-do-not-cross-platforms',
  'loader-rejects-incomplete-cycle-and-misnamed-files',
  'wrapper-plans-an-unrelated-class',
  'wrapper-rejects-compound-selectors-and-nonfixture-names-still-cascade',
  'margin-left-is-independent-of-position-and-fixture-offsets',
  'nested-layer-is-a-loss-for-any-names',
  'image-replacement-uses-placeholder-and-png-prefix',
  'archive-policy-is-the-card-csp-and-png-signature',
  'fixture-tokens-are-absent-from-the-registry-sources',
  'example-oracles-are-separate-from-the-registry',
  'manifest-kinds-stay-distinct',
];

export const PROJECT_IDENTITIES = [
  { id: 'obora', pattern: /obora/i },
  { id: 'Cal.com', pattern: /cal\.com/i },
  { id: 'shadcn', pattern: /shadcn/i },
  { id: 'dui.sh', pattern: /dui\.sh/i },
];

// Distinctive authored-corpus selectors. Neutral field names such as "label"
// and "fit", and short grammatical names, are intentionally absent: a quoted
// match would collide with the registry grammar.
export const FIXTURE_CLASS_NAMES = [
  'badge', 'crop', 'stage', 'xport', 'yport', 'revert', 'tight', 'plain', 'bound',
  'kid', 'sib', 'pct', 'icon', 'fixed', 'wrap', 'init', 'wide', 'tall',
];

export const FIXTURE_ASSUMPTIONS = [
  ...FIXTURE_CLASS_NAMES.map((name) => ({
    id: `class:${name}`,
    pattern: new RegExp(String.raw`(?<![\w.-])\.${name}(?![\w-])|class(?:Name)?\s*=\s*['"]${name}['"]|classList\.contains\(\s*['"]${name}['"]`),
  })),
  { id: 'asset:./mark.png', pattern: /\.\/mark\.png/ },
  { id: 'asset:/source/oracle/mark.png', pattern: /\/source\/oracle\/mark\.png/ },
  { id: 'path:src/image-fit.tsx', pattern: /src\/image-fit\.tsx/ },
  { id: 'color:#921c36', pattern: /#921c36/ },
  { id: 'color:#e7e1d6', pattern: /#e7e1d6/ },
  { id: 'color:#16745c', pattern: /#16745c/ },
  { id: 'color:#1d4e89', pattern: /#1d4e89/ },
  { id: 'color:#c4a35a', pattern: /#c4a35a/ },
  { id: 'text:Ada', pattern: /\bAda\b/ },
];

const REGISTRY_SOURCE_TOKENS = [
  '#921c36', '#e7e1d6', '#16745c', './mark.png', 'Ada',
];

export const GUARD_SCOPE = {
  universalExclusion: false,
  claim: 'This guard scans a maintained inventory only. It does not establish universal exclusion of project-specific content.',
  scans: [
    'Reusable registry sources: registry.mjs, table.mjs, meanings.json, and every platforms/**/*.json filename the directory contains.',
    'Reusable web adapter: experiments/wrapper-followup/web/wrapper.mjs and archive-document.mjs.',
    'Reusable round-two reader and drawer modules, generic fixture source filenames and contents, and oracle source files.',
    'Oracle modules are inventoried so fixture class, asset, and path literals there are not treated as mapping assumptions.',
    'Timing-workload manifests are classified and are not scanned as style fixtures.',
  ],
  reusableMappingRejects: [
    'Project identities obora, Cal.com, shadcn, and dui.sh, including those identities in a platform filename.',
    'Maintained fixture CSS class selectors, the mark.png asset paths, src/image-fit.tsx, fixture colors and the Ada label.',
  ],
  doesNotReject: [
    'The same fixture literals inside oracle modules and inside authored generic fixtures.',
    'Project identities inside reused app timing workloads.',
    'A new platform filename that matches the loader id pattern and does not carry a project identity.',
  ],
  blindSpots: [
    'New round-two directories are discovered automatically. Code outside the inventory and mixed source/harness files can require manual classification.',
    'Generated results, observations, screenshots, and evidence directories are not scanned.',
    'Short or grammatical fixture class names, and names that are also neutral fields, are not banned as quoted tokens.',
    'className and the [img] placeholder are web-adapter mechanisms. The registry-source probe still rejects those literals in registry sources. The adapter guard does not.',
    'The inventory scanner walks nested platform JSON. table.mjs loads only top-level platforms/*.json, so a nested file is not a column.',
    'Split, encoded, or concatenated identities are not detected. A timing manifest may name any app, including the four identities, without failing this guard.',
    'An absent inventoried file is a gap. An absent fixture scope is reported and is not a pass.',
  ],
};

const TEXT_EXTENSIONS = new Set(['.mjs', '.js', '.cjs', '.mts', '.ts', '.tsx', '.swift', '.kt', '.kts', '.css', '.html', '.json', '.sh']);
const SKIP_DIRS = new Set(['node_modules', 'evidence', 'raw', 'build', '.gradle']);
const SKIP_FILES = new Set(['results.json', 'observations.json', 'package.json', 'package-lock.json']);

const REQUIRED_FILES = [
  ['experiments/platform-style-rules/registry.mjs', 'reusable-mapping', 'registry-runtime'],
  ['experiments/platform-style-rules/table.mjs', 'reusable-mapping', 'registry-runtime'],
  ['experiments/platform-style-rules/meanings.json', 'reusable-mapping', 'registry-runtime'],
  ['experiments/wrapper-followup/web/wrapper.mjs', 'reusable-mapping', 'web-adapter'],
  ['experiments/wrapper-followup/web/archive-document.mjs', 'reusable-mapping', 'web-adapter'],
  ['experiments/wrapper-followup/web/source-sheets.mjs', 'reusable-mapping', 'web-adapter'],
  ['experiments/run39-rule-fixtures/fixtures.mjs', 'oracle', 'oracle'],
  ['experiments/run39-rule-fixtures/score.mjs', 'oracle', 'oracle'],
  ['experiments/run39-rule-fixtures/capture.mjs', 'oracle', 'oracle'],
  ['experiments/run39-rule-fixtures/prepare.mjs', 'oracle', 'oracle'],
  ['experiments/run39-rule-fixtures/extract.mjs', 'oracle', 'oracle'],
  ['experiments/platform-style-rules/registry.test.mjs', 'oracle', 'oracle'],
  ['experiments/wrapper-followup/web-measure/measure.mjs', 'oracle', 'fit-harness'],
  ['experiments/wrapper-followup/image-recheck/recheck.mjs', 'oracle', 'fit-harness'],
  ['experiments/model-efficiency/trace/astro-config.json', 'timing-workload', 'timing-manifest'],
  ['experiments/model-efficiency/trace/store-config.json', 'timing-workload', 'timing-manifest'],
  ['experiments/model-efficiency/trace/evidence/shadcn-admin.json', 'timing-workload', 'timing-result'],
  ['experiments/model-efficiency/trace/evidence/dui-site.json', 'timing-workload', 'timing-result'],
];

const INVENTORY_DIRS = [
  ['experiments/style-wrapper-round2/invalidation-inputs', 'timing-workload', 'invalidation-inputs'],
  ['experiments/style-wrapper-round2/fit', 'generic-fixture', 'fit-sources'],
  ['experiments/wrapper-followup/image-recheck/fixtures', 'generic-fixture', 'fit-fixtures'],
  ['experiments/wrapper-followup/ios', 'generic-fixture', 'native-ios'],
  ['experiments/wrapper-followup/android', 'generic-fixture', 'native-android'],
  ['experiments/style-wrapper-round2/ios', 'generic-fixture', 'native-ios-round2'],
  ['experiments/style-wrapper-round2/macos', 'generic-fixture', 'native-macos'],
  ['experiments/style-wrapper-round2/android', 'generic-fixture', 'native-android-round2'],
];

export function classifyManifest(value) {
  if (value && typeof value === 'object' && !Array.isArray(value) && value.project && value.needle && value.widths && value.file) return 'timing-benchmark-app-manifest';
  if (value && value.rows && value.mark && value.mark.sha256) return 'style-fixture-inventory';
  if (value && value.files && value.harness && value.source) return 'style-fixture-hash-pin';
  if (value && value.label && value.sourceFile && Array.isArray(value.rows) && !value.mark) return 'timing-benchmark-result';
  if (Array.isArray(value) && value.every((row) => row && row.id && Array.isArray(row.fields))) return 'neutral-meaning-inventory';
  if (value && value.id && value.cells) return 'platform-column';
  if (value && value.id && value.reuse && !value.cells) return 'platform-reuse-column';
  return 'other';
}

export function discoverPlatformJson(directory) {
  const found = [];
  function walk(dir) {
    for (const name of readdirSync(dir, { withFileTypes: true })) {
      if (name.name === 'node_modules') continue;
      const path = join(dir, name.name);
      if (name.isDirectory()) walk(path);
      else if (name.name.endsWith('.json')) found.push(relative(directory, path).split(sep).join('/'));
    }
  }
  walk(directory);
  return found.sort();
}

function walkText(directory) {
  const found = [];
  function walk(dir) {
    for (const name of readdirSync(dir, { withFileTypes: true })) {
      if (SKIP_DIRS.has(name.name)) continue;
      const path = join(dir, name.name);
      if (name.isDirectory()) walk(path);
      else if (TEXT_EXTENSIONS.has(name.name.slice(name.name.lastIndexOf('.'))) && !SKIP_FILES.has(name.name)) found.push(path);
    }
  }
  walk(directory);
  return found.sort();
}

function entry(path, role, scope, text) {
  return { path, role, scope, text, missing: false, status: 'present' };
}

function absent(path, role, scope) {
  return { path, role, scope, text: null, missing: true, status: 'absent', pass: false };
}

export function loadInventory(checkout = root) {
  const items = [];
  const seen = new Set();
  function add(item) {
    if (seen.has(item.path + '\0' + item.role)) return;
    seen.add(item.path + '\0' + item.role);
    items.push(item);
  }
  for (const [path, role, scope] of REQUIRED_FILES) {
    const abs = join(checkout, path);
    if (!existsSync(abs) || !statSync(abs).isFile()) add(absent(path, role, scope));
    else add(entry(path, role, scope, readFileSync(abs, 'utf8')));
  }
  const platformDir = join(checkout, 'experiments/platform-style-rules/platforms');
  if (!existsSync(platformDir)) add(absent('experiments/platform-style-rules/platforms', 'reusable-mapping', 'platform-columns'));
  else {
    const names = discoverPlatformJson(platformDir);
    if (!names.length) add(absent('experiments/platform-style-rules/platforms/*.json', 'reusable-mapping', 'platform-columns'));
    for (const name of names) {
      const path = `experiments/platform-style-rules/platforms/${name}`;
      add(entry(path, 'reusable-mapping', 'platform-columns', readFileSync(join(checkout, path), 'utf8')));
    }
  }
  const dirs = [...INVENTORY_DIRS];
  const round = 'experiments/style-wrapper-round2';
  for (const item of readdirSync(join(checkout, round), {withFileTypes:true})) {
    if (!item.isDirectory() || SKIP_DIRS.has(item.name)) continue;
    const path = round + '/' + item.name;
    if (!dirs.some(([dir]) => dir === path) && walkText(join(checkout, path)).length > 0) dirs.push([path, 'generic-fixture', 'round-two']);
  }
  for (const [dir, role, scope] of dirs) {
    const abs = join(checkout, dir);
    if (!existsSync(abs)) {
      add(absent(dir, role, scope));
      continue;
    }
    const files = walkText(abs);
    if (!files.length) {
      add(absent(dir, role, scope));
      continue;
    }
    for (const file of files) {
      const path = relative(checkout, file).split(sep).join('/');
      const adapter = /(?:^|\/)(?:adapter|wrapper|read|draw|drawer|replay|clip-policy|provenance)\.(?:mjs|ts|kt|swift)$/i.test(path)
        || /\/(?:web-form|web-registered-input)\/(?:fields|box)\.mjs$/.test(path)
        || /\/web-layout-losses\/variant\.mjs$/.test(path);
      add(entry(path, adapter ? 'reusable-mapping' : role, scope, readFileSync(file, 'utf8')));
    }
  }
  return items.sort((a, b) => a.path.localeCompare(b.path) || a.role.localeCompare(b.role));
}

function lineOf(text, index) {
  return text.slice(0, index).split('\n').length;
}

function matchAt(pattern, text) {
  const found = pattern.exec(text);
  pattern.lastIndex = 0;
  return found;
}

export function evaluateGuard(entries) {
  const violations = [];
  const missing = [];
  for (const item of entries) {
    if (item.missing || item.text == null) {
      missing.push({ path: item.path, role: item.role, scope: item.scope, status: 'absent', pass: false });
      continue;
    }
    if (item.role === 'timing-workload') continue;
    if (item.role === 'reusable-mapping' || item.role === 'generic-fixture' || item.role === 'oracle') {
      for (const identity of PROJECT_IDENTITIES) {
        const inPath = matchAt(identity.pattern, item.path);
        const inText = matchAt(identity.pattern, item.text);
        if (!inPath && !inText) continue;
        violations.push({
          path: item.path,
          role: item.role,
          scope: item.scope,
          kind: 'project-identity',
          id: identity.id,
          line: inText ? lineOf(item.text, inText.index) : null,
          where: inPath ? 'path' : 'text',
        });
      }
    }
    if (item.role === 'reusable-mapping') {
      for (const assumption of FIXTURE_ASSUMPTIONS) {
        const found = matchAt(assumption.pattern, item.text);
        if (!found) continue;
        violations.push({
          path: item.path,
          role: item.role,
          scope: item.scope,
          kind: 'fixture-assumption',
          id: assumption.id,
          line: lineOf(item.text, found.index),
          where: 'text',
        });
      }
      if (/(^|\/)mark\.png$/.test(item.path)) {
        violations.push({ path: item.path, role: item.role, scope: item.scope, kind: 'fixture-assumption', id: 'asset:mark.png', line: null, where: 'path' });
      }
    }
  }
  return {
    ok: violations.length === 0 && missing.length === 0,
    universalExclusion: false,
    violations,
    missing,
  };
}

function sanitize(text, checkout) {
  let out = String(text);
  if (checkout) out = out.split(checkout).join('<checkout>');
  const temp = tmpdir();
  if (temp) out = out.split(temp).join('<tmp>');
  return out;
}

function runProbes(checkout, inventory) {
  const checks = [];
  const failures = [];
  function check(name, fn) {
    try {
      checks.push({ name, pass: true, detail: fn() ?? null });
    } catch (error) {
      checks.push({ name, pass: false, detail: sanitize(error && error.stack || error, checkout) });
      failures.push(name);
    }
  }
  function read(rel) {
    return readFileSync(join(checkout, rel), 'utf8');
  }
  const jsFiles = inventory.filter((item) => !item.missing && item.path.endsWith('.mjs') && item.role !== 'timing-workload');

  check('syntax-node-check', () => {
    assert.ok(jsFiles.length > 0, 'no inventoried modules to check');
    const failed = [];
    for (const item of jsFiles) {
      const run = spawnSync(process.execPath, ['--check', join(checkout, item.path)], { encoding: 'utf8' });
      if (run.status !== 0) failed.push({ file: item.path, stderr: sanitize(run.stderr || '', checkout).slice(0, 500) });
    }
    assert.equal(failed.length, 0, JSON.stringify(failed));
    return { files: jsFiles.map((item) => item.path) };
  });

  check('registry-unit-tests', () => {
    const testPath = 'experiments/platform-style-rules/registry.test.mjs';
    assert.ok(existsSync(join(checkout, testPath)), 'absent ' + testPath);
    const run = spawnSync(process.execPath, ['--test', 'registry.test.mjs'], {
      cwd: join(checkout, 'experiments/platform-style-rules'),
      encoding: 'utf8',
    });
    assert.equal(run.status, 0, sanitize((run.stdout || '') + (run.stderr || ''), checkout));
    return {
      status: run.status,
      pass: (run.stdout.match(/# pass (\d+)/) || [])[1] || null,
      fail: (run.stdout.match(/# fail (\d+)/) || [])[1] || null,
    };
  });

  check('registry-ignores-fixture-values-and-paths', () => {
    const registry = compile();
    const samples = [];
    for (const row of rules) {
      for (const [platform, cell] of Object.entries(row.platforms)) {
        const location = { file: 'not-a-fixture.css', line: 9, column: 4 };
        assert.equal(location.file.startsWith('/'), false);
        const alien = {
          [row.fields[0]]: { className: 'zeta', path: 'src/not-fixture.tsx', n: -3 },
          fixtureColor: '#921c36',
          fixtureAsset: './mark.png',
        };
        const other = { [row.fields[0]]: 'unrelated-token', width: 160, color: '#e7e1d6' };
        const factA = registry.extract({ platform, operation: cell.read, values: alien, location });
        const factB = registry.extract({ platform, operation: cell.read, values: other, location });
        assert.equal(factA.meaning, row.id);
        assert.equal(factB.meaning, row.id);
        const same = registry.lower(factA, platform);
        if (cell.draw === 'unsupported') {
          assert.equal(same.operation, undefined);
          assert.ok(same.diagnostics.some((item) => item.code === 'unsupported-target-operation' && item.target === platform && item.meaning === row.id && item.detail === cell.loss));
        } else {
          assert.equal(same.operation, cell.draw);
        }
        assert.equal(registry.lower(factB, 'web').operation, row.platforms.web.draw);
        assert.deepEqual(factA.source.location, location);
        assert.deepEqual(factA.fields[row.fields[0]], alien[row.fields[0]]);
        assert.equal(factA.source.residual.fixtureColor, '#921c36');
        assert.ok(factA.diagnostics.some((item) => item.code === 'platform-specific-field' && item.field === 'fixtureColor'));
        assert.equal('width' in factB.fields, row.fields.includes('width'));
        samples.push(platform + '/' + cell.read);
      }
    }
    return { dispatched: samples.length, platforms: [...new Set(rules.flatMap((row) => Object.keys(row.platforms)))].sort() };
  });

  check('overlay-keeps-nonfixture-clip-and-drops-paint-keys', () => {
    const registry = compile();
    const location = { file: 'NotOverlay.kt', line: 4 };
    const values = {
      children: ['outer', 'inner'],
      alignment: 'bottomTrailing',
      offsets: { child: { x: -3, y: 9 } },
      childClip: 'shaped-unresolved',
      width: 160,
      height: 90,
      color: '#921c36',
    };
    const fact = registry.extract({ platform: 'compose', operation: 'Box', values, location });
    const view = registry.lower(fact, 'view');
    const web = registry.lower(
      registry.extract({ platform: 'web', operation: 'position:absolute', values, location }),
      'uikit',
    );
    assert.equal(fact.meaning, 'layout.overlay');
    assert.equal(view.operation, 'layered-views');
    assert.equal(view.fields.childClip, 'shaped-unresolved');
    assert.equal(view.fields.alignment, 'bottomTrailing');
    assert.deepEqual(view.fields.offsets, values.offsets);
    assert.equal('width' in view.fields, false);
    assert.equal('color' in view.fields, false);
    assert.equal(web.fields.childClip, 'shaped-unresolved');
    assert.equal(view.platformFields.color, undefined);
    return {
      viewOperation: view.operation,
      webToUikit: web.operation,
      losses: view.diagnostics.filter((item) => item.code === 'check-platform-semantics').map((item) => item.detail),
    };
  });

  check('read-keys-do-not-cross-platforms', () => {
    const registry = compile();
    assert.equal(registry.extract({ platform: 'web', operation: 'Box' }).diagnostics[0].code, 'unsupported-source-operation');
    assert.equal(registry.extract({ platform: 'compose', operation: 'display:grid' }).diagnostics[0].code, 'unsupported-source-operation');
    assert.equal(registry.extract({ platform: 'web', operation: 'display:grid ' }).diagnostics[0].code, 'unsupported-source-operation');
    return { exact: true };
  });

  check('loader-rejects-incomplete-cycle-and-misnamed-files', () => {
    const dir = mkdtempSync(join(tmpdir(), 'mapping-'));
    const messages = [];
    try {
      const cells = Object.fromEntries(rules.map((row) => [row.id, row.platforms.web]));
      delete cells['paint.order'];
      writeFileSync(join(dir, 'partial.json'), JSON.stringify({ id: 'partial', cells }));
      assert.throws(() => loadRules(pathToFileURL(dir + '/')), /neutral meaning inventory/);
      messages.push('incomplete');
      rmSync(join(dir, 'partial.json'));
      writeFileSync(join(dir, 'foo.json'), JSON.stringify({ id: 'bar', cells: {} }));
      assert.throws(() => loadRules(pathToFileURL(dir + '/')), /Invalid platform filename or ID/);
      messages.push('misnamed');
      rmSync(join(dir, 'foo.json'));
      writeFileSync(join(dir, 'a.json'), JSON.stringify({ id: 'a', reuse: 'b' }));
      writeFileSync(join(dir, 'b.json'), JSON.stringify({ id: 'b', reuse: 'a' }));
      assert.throws(() => loadRules(pathToFileURL(dir + '/')), /reuse chain/);
      messages.push('cycle');
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
    return { rejected: messages };
  });

  function model(node) {
    return { components: [{ root: node }] };
  }

  check('wrapper-plans-an-unrelated-class', () => {
    const css = '.zeta { grid-template-columns: 12px 34px; grid-column: span 3; object-fit: contain; }';
    const plan = buildPlan(model({
      id: 'n1',
      tag: 'div',
      unresolvedStyle: [{ syntax: 'class', text: 'zeta extra' }],
      style: [],
      children: [],
    }), css, {});
    const fields = Object.assign({}, ...plan.nodes[0].facts.map((fact) => fact.fields));
    assert.equal(plan.diagnostics.length, 0);
    assert.equal(fields.tracks.value, '12px 34px');
    assert.equal(fields.spans.value, 'span 3');
    assert.equal(fields.fit.value, 'contain');
    assert.equal(plan.nodes[0].facts.find((fact) => fact.fields.tracks).meaning, 'layout.grid');
    assert.equal(plan.nodes[0].facts.find((fact) => fact.fields.fit).meaning, 'image.fit');
    return { diagnostics: plan.diagnostics, fields: Object.keys(fields) };
  });

  check('wrapper-rejects-compound-selectors-and-nonfixture-names-still-cascade', () => {
    const css = `@layer one, two;
@layer one { .zeta { background-color: #111111 !important; color: #abcdef; } }
@layer two { .zeta { background-color: #222222; padding-top: 3px; } }
div.zeta { color: red }
.zeta > .other { margin-left: 28px }`;
    const plan = buildPlan(model({
      id: 'n1',
      tag: 'div',
      unresolvedStyle: [{ syntax: 'class', text: 'zeta' }],
      children: [],
    }), css, {});
    const values = plan.nodes[0].facts.map((fact) => Object.values(fact.fields)[0]);
    const background = values.find((item) => item.property === 'background-color');
    assert.equal(background.value, '#111111');
    assert.equal(background.important, true);
    assert.equal(values.some((item) => item.property === 'color' && item.value === '#abcdef'), true);
    assert.equal(values.some((item) => item.property === 'padding-top' && item.value === '3px'), true);
    assert.ok(plan.diagnostics.some((item) => item.includes('div.zeta')));
    assert.ok(plan.diagnostics.some((item) => item.includes('.zeta > .other')));
    assert.equal(values.some((item) => item.property === 'margin-left'), false);
    return { diagnostics: plan.diagnostics, properties: values.map((item) => item.property) };
  });

  check('margin-left-is-independent-of-position-and-fixture-offsets', () => {
    const node = {
      id: 'n1',
      tag: 'section',
      unresolvedStyle: [{ syntax: 'class', text: 'zeta' }],
      children: [],
    };
    function margin(css) {
      const plan = buildPlan(model(node), css, {});
      const fact = plan.nodes.flatMap((item) => item.facts).find((item) => item.fields.value?.property === 'margin-left');
      const properties = plan.nodes.flatMap((item) => item.facts).flatMap((item) => Object.values(item.fields).map((field) => field.property));
      return { value: fact?.fields.value.value, meaning: fact?.meaning, properties };
    }
    const stationary = margin('.zeta { margin-left: 7px; position: static; }');
    const shifted = margin('.zeta { margin-left: 7px; position: relative; }');
    assert.equal(stationary.value, '7px');
    assert.equal(shifted.value, '7px');
    assert.equal(stationary.meaning, 'length.resolve');
    assert.equal(shifted.meaning, 'length.resolve');
    assert.deepEqual(stationary.properties, ['margin-left']);
    assert.deepEqual(shifted.properties, ['margin-left']);
    return { stationary, shifted };
  });

  check('nested-layer-is-a-loss-for-any-names', () => {
    const plan = buildPlan(model({
      id: 'n1',
      unresolvedStyle: [{ syntax: 'class', text: 'zeta' }],
      children: [],
    }), '@layer one { @layer inner { .zeta { color: red !important } } }', {});
    assert.deepEqual(plan.nodes, []);
    assert.ok(plan.diagnostics.includes('unsupported nested layer'));
    return { diagnostics: plan.diagnostics };
  });

  check('image-replacement-uses-placeholder-and-png-prefix', () => {
    globalThis.CSS = { escape: (value) => value };
    const png = 'data:image/png;base64,iVBORw0KGgoAAA';
    const jpeg = 'data:image/jpeg;base64,/9j/4AAQ';
    const css = '.zeta { object-fit: cover; width: 10px; height: 12px; background-color: #abcdef; }';
    function node(src) {
      return model({
        id: 'parent',
        children: [{
          id: 'img1',
          tag: 'img',
          props: { src: { value: src }, alt: { value: 'Other' } },
          unresolvedStyle: [{ syntax: 'class', text: 'zeta' }],
          style: [{ from: { location: { file: 'src/other.css' } } }],
          children: [],
        }],
      });
    }
    const plan = buildPlan(node('./other.png'), css, { './other.png': png });
    assert.equal(plan.nodes[0].image.alt, 'Other');
    assert.equal(plan.nodes[0].image.src, png);
    assert.equal(plan.nodes[0].image.style.width, '10px');
    assert.equal(plan.nodes[0].facts[0].source.location.file, 'src/other.css');
    const replaced = [];
    const dom = {
      querySelector() { return null; },
      createElement() {
        return { style: { props: [], setProperty(property, value, important) { this.props.push([property, value, important]); } }, dataset: {} };
      },
    };
    const parent = { childNodes: [{ textContent: '[img]', replaceWith(node) { replaced.push(node); } }] };
    dom.querySelector = (selector) => selector.includes('parent') ? parent : null;
    replay(dom, plan);
    assert.equal(replaced.length, 1);
    assert.equal(replaced[0].src, png);
    assert.equal(replaced[0].alt, 'Other');
    const skipped = [];
    const parent2 = { childNodes: [{ textContent: '[svg]', replaceWith(node) { skipped.push(node); } }] };
    dom.querySelector = (selector) => selector.includes('parent') ? parent2 : null;
    replay(dom, plan);
    assert.equal(skipped.length, 0);
    const jpegPlan = buildPlan(node('./other.jpg'), css, { './other.jpg': jpeg });
    const skippedJpeg = [];
    const parent3 = { childNodes: [{ textContent: '[img]', replaceWith(node) { skippedJpeg.push(node); } }] };
    dom.querySelector = (selector) => selector.includes('parent') ? parent3 : null;
    replay(dom, jpegPlan);
    assert.equal(skippedJpeg.length, 0);
    return { objectFit: plan.nodes[0].facts[0].fields.fit.value, replaced: replaced.length };
  });

  check('archive-policy-is-the-card-csp-and-png-signature', () => {
    const policy = "default-src 'none'; style-src 'unsafe-inline'; base-uri 'none'; form-action 'none'";
    const html = `<meta http-equiv="Content-Security-Policy" content="${policy}">`;
    const pngPlan = { nodes: [{ image: { src: 'data:image/png;base64,iVBORw0KGgoAAA' } }] };
    const otherPng = { nodes: [{ image: { src: 'data:image/png;base64,AAAA' } }] };
    const archived = archiveDocument(html, pngPlan);
    assert.ok(archived.includes('img-src data:'));
    assert.equal(archiveDocument(html, otherPng), html);
    assert.throws(() => archiveDocument('<html></html>', pngPlan), /Unrecognized archive card policy/);
    return { archived: archived.includes('img-src data:') };
  });

  check('fixture-tokens-are-absent-from-the-registry-sources', () => {
    const files = inventory.filter((item) => !item.missing && item.role === 'reusable-mapping' && item.path.startsWith('experiments/platform-style-rules/'));
    assert.ok(files.length > 0, 'no registry sources');
    const hits = [];
    for (const item of files) {
      for (const token of REGISTRY_SOURCE_TOKENS) {
        if (item.text.includes(token)) hits.push({ file: item.path, token });
      }
    }
    assert.deepEqual(hits, []);
    return { files: files.length, tokens: REGISTRY_SOURCE_TOKENS };
  });

  check('example-oracles-are-separate-from-the-registry', () => {
    const interesting = [
      'experiments/run39-rule-fixtures/fixtures.mjs',
      'experiments/run39-rule-fixtures/score.mjs',
      'experiments/run39-rule-fixtures/capture.mjs',
      'experiments/wrapper-followup/web/wrapper.mjs',
      'experiments/wrapper-followup/web/archive-document.mjs',
      'experiments/wrapper-followup/ios/plan.mjs',
      'experiments/wrapper-followup/android/plan.mjs',
    ];
    const missing = interesting.filter((rel) => !existsSync(join(checkout, rel)));
    assert.deepEqual(missing, [], 'absent oracle file');
    const tokens = ['#921c36', '[img]', 'Ada', 'topLeading', 'topStart', '28', 'zeta'];
    const hits = {};
    for (const rel of interesting) hits[rel] = tokens.filter((token) => read(rel).includes(token));
    const branches = [...read('experiments/run39-rule-fixtures/score.mjs').matchAll(/row\.id === "([^"]+)"/g)].map((match) => match[1]);
    const meaningIds = JSON.parse(read('experiments/platform-style-rules/meanings.json')).map((row) => row.id);
    assert.deepEqual(branches, meaningIds);
    assert.ok(!hits['experiments/wrapper-followup/web/wrapper.mjs'].includes('zeta'));
    const oracle = inventory.find((item) => item.path === 'experiments/run39-rule-fixtures/score.mjs');
    assert.equal(oracle && oracle.role, 'oracle');
    const oracleVerdict = evaluateGuard([{ ...oracle, text: oracle.text }]);
    assert.equal(oracleVerdict.violations.filter((item) => item.kind === 'fixture-assumption').length, 0);
    return { branches, hits };
  });

  check('manifest-kinds-stay-distinct', () => {
    const files = {
      'experiments/model-efficiency/trace/astro-config.json': 'timing-benchmark-app-manifest',
      'experiments/model-efficiency/trace/store-config.json': 'timing-benchmark-app-manifest',
      'experiments/wrapper-followup/image-recheck/fixtures/manifest.json': 'style-fixture-hash-pin',
      'experiments/platform-style-rules/meanings.json': 'neutral-meaning-inventory',
      'experiments/platform-style-rules/platforms/web.json': 'platform-column',
      'experiments/model-efficiency/trace/evidence/shadcn-admin.json': 'timing-benchmark-result',
      'experiments/model-efficiency/trace/evidence/dui-site.json': 'timing-benchmark-result',
    };
    const missing = [];
    const actual = {};
    for (const [rel, expected] of Object.entries(files)) {
      if (!existsSync(join(checkout, rel))) {
        missing.push({ path: rel, status: 'absent', pass: false });
        continue;
      }
      actual[rel] = classifyManifest(JSON.parse(read(rel)));
      assert.equal(actual[rel], expected, rel);
    }
    assert.deepEqual(missing, []);
    assert.equal(classifyManifest({ project: 'bench/app', needle: 'marker', file: 'index.html', widths: [390], edits: 1 }), 'timing-benchmark-app-manifest');
    const encoded = JSON.stringify(actual);
    for (const prefix of ['/' + 'tmp/', '/' + 'Users/', '/' + 'home/']) assert.equal(encoded.includes(prefix), false);
    return actual;
  });

  return { checks, failures };
}

export function injectedSample() {
  const text = [
    '.badge { color: #921c36 }',
    'asset ./mark.png',
    'path src/image-fit.tsx',
    'projects obora Cal.com shadcn dui.sh',
  ].join('\n');
  return {
    path: 'experiments/platform-style-rules/platforms/injected-sample.json',
    role: 'reusable-mapping',
    scope: 'injected-sample',
    text,
    missing: false,
  };
}

export function runChecks(checkout = root) {
  const inventory = loadInventory(checkout);
  const probes = runProbes(checkout, inventory);
  const guard = evaluateGuard(inventory);
  const sample = injectedSample();
  const injected = evaluateGuard([sample]);
  const checkoutWrite = existsSync(join(checkout, sample.path));
  const counts = {};
  for (const item of inventory) counts[item.role] = (counts[item.role] || 0) + (item.missing ? 0 : 1);
  const report = {
    passed: probes.checks.filter((item) => item.pass).length,
    total: probes.checks.length,
    failures: probes.failures,
    guardOk: guard.ok && injected.ok === false && checkoutWrite === false,
    universalExclusion: false,
    host: spawnSync('uname', ['-sr'], { encoding: 'utf8' }).stdout.trim(),
    node: process.version,
    probes: probes.checks,
    guard: {
      ...guard,
      scope: GUARD_SCOPE,
      counts,
      files: inventory.map(({ path, role, scope, status }) => ({ path, role, scope, status })),
      injected: {
        rejected: injected.ok === false,
        checkoutWrite,
        identities: [...new Set(injected.violations.filter((item) => item.kind === 'project-identity').map((item) => item.id))],
        assumptions: [...new Set(injected.violations.filter((item) => item.kind === 'fixture-assumption').map((item) => item.id))],
      },
    },
  };
  const blob = JSON.stringify(report);
  const machinePrefixes = ['/' + 'Users/', '/' + 'home/', '/' + 'tmp/' + 'trace-sites'];
  if (blob.includes(checkout) || machinePrefixes.some((prefix) => blob.includes(prefix))) {
    throw new Error('report contains a machine-absolute path or an unpublished benchmark input');
  }
  return report;
}

function isDirectRun() {
  const entry = process.argv[1];
  if (!entry) return false;
  try {
    return realpathSync(entry) === realpathSync(fileURLToPath(import.meta.url));
  } catch {
    return false;
  }
}

if (isDirectRun()) {
  const report = runChecks();
  const summary = {
    passed: report.passed,
    total: report.total,
    failures: report.failures,
    guardOk: report.guardOk,
    universalExclusion: report.universalExclusion,
    injected: report.guard.injected,
    counts: report.guard.counts,
    missing: report.guard.missing,
    violations: report.guard.violations,
    host: report.host,
    node: report.node,
  };
  console.log(JSON.stringify(summary));
  process.exit(report.failures.length || !report.guardOk ? 1 : 0);
}
