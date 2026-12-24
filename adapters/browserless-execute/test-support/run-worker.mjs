// Runs the worker on a small document, for tests of what an application sees and what is recorded.
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, readFileSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const worker = fileURLToPath(new URL('../worker.mjs', import.meta.url));
const serverWorker = fileURLToPath(new URL('../server-worker.mjs', import.meta.url));

function inFixture(files, state, commandLine) {
  const root = realpathSync(mkdtempSync(path.join(tmpdir(), 'dui-worker-test-')));
  try {
    for (const [name, content] of Object.entries({ ...files, 'state.json': JSON.stringify(state) })) {
      mkdirSync(path.dirname(path.join(root, name)), { recursive: true });
      writeFileSync(path.join(root, name), content);
    }
    const out = path.join(root, 'out.json');
    const run = spawnSync(process.execPath, [
      ...commandLine(root), '--root', root, '--state-json', path.join(root, 'state.json'), '--out', out,
    ], { encoding: 'utf8', env: { ...process.env, TZ: 'UTC', LC_ALL: 'en_US.UTF-8' } });
    assert.equal(run.status, 0, run.stderr + run.stdout);
    return JSON.parse(readFileSync(out, 'utf8'));
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
}

/**
 * The report of one execution. `files` are served next to the document, by relative path. `boxes`
 * are what an earlier round measured, by element path.
 */
export function runWorker(html, { state = {}, files = {}, boxes } = {}) {
  const measured = boxes ? { 'measurements.json': JSON.stringify({ round: 1, boxes }) } : {};
  return inFixture({ 'index.html': html, ...files, ...measured }, state, (root) => [
    '--experimental-vm-modules', worker, '--html', path.join(root, 'index.html'), '--document-scripts',
    ...(boxes ? ['--measurements', path.join(root, 'measurements.json')] : []),
  ]);
}

/** The report of one request to a CommonJS server entry that exports `handler(request, response)`. */
export function renderOnServer(entry) {
  const state = {
    serverContract: { export: 'handler', construct: 'direct', invoke: 'node' },
    serverRoute: '/',
    serverRouteMatcher: { page: '/', regex: '^/$', namedRegex: '^/$', routeKeys: {} },
  };
  return inFixture({ 'entry.cjs': entry }, state, (root) => [
    serverWorker, '--entry', path.join(root, 'entry.cjs'), '--url', '/',
  ]);
}

function bodyAttribute(node, name) {
  if (node?.tag === 'body') return node.attributes?.[name];
  for (const child of node?.children ?? []) {
    const value = bodyAttribute(child, name);
    if (value !== undefined) return value;
  }
  return undefined;
}

/** What `script` returns inside the document, passed through JSON. `script` may await. */
export function evaluateInDocument(script, options) {
  const report = runWorker(`<!doctype html><html><body><script>
    (async () => { ${script} })().then(
      (value) => document.body.setAttribute('data-result', JSON.stringify({ value })),
      (error) => document.body.setAttribute('data-result', JSON.stringify({ error: String(error) })),
    );
  </script></body></html>`, options);
  const result = JSON.parse(bodyAttribute(report.tree, 'data-result') ?? '{"error":"no result"}');
  assert.equal(result.error, undefined);
  return result.value;
}
