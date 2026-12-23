// Runs the worker on a small document, for tests of what an application sees and what is recorded.
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const worker = fileURLToPath(new URL('../worker.mjs', import.meta.url));

/** The report of one execution. `files` are served next to the document, by relative path. */
export function runWorker(html, { state = {}, files = {} } = {}) {
  const root = mkdtempSync(path.join(tmpdir(), 'dui-worker-test-'));
  try {
    for (const [name, content] of Object.entries({ 'index.html': html, ...files })) {
      mkdirSync(path.dirname(path.join(root, name)), { recursive: true });
      writeFileSync(path.join(root, name), content);
    }
    const statePath = path.join(root, 'state.json');
    const out = path.join(root, 'out.json');
    writeFileSync(statePath, JSON.stringify(state));
    const run = spawnSync(process.execPath, [
      '--experimental-vm-modules', worker, '--html', path.join(root, 'index.html'), '--root', root,
      '--state-json', statePath, '--document-scripts', '--out', out,
    ], { encoding: 'utf8', env: { ...process.env, TZ: 'UTC', LC_ALL: 'en_US.UTF-8' } });
    assert.equal(run.status, 0, run.stderr + run.stdout);
    return JSON.parse(readFileSync(out, 'utf8'));
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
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
