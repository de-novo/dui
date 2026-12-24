import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';

function activate(t, handler, { disabled = '', change = {} } = {}) {
  const root = mkdtempSync(path.join(tmpdir(), 'dui-dialog-'));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  const source = `<!doctype html><html><body>서울
    <button id="trigger" aria-controls="info" ${disabled} onclick="${handler}">Details</button>
    <dialog id="info"><button id="inside" autofocus>OK</button></dialog>
    <button id="outside" onclick="window.__probe.outside++">Other</button>
    <script>
      window.__probe = { outside: 0 };
      const modal = document.querySelector('dialog');
      modal.addEventListener('close', () => {
        window.__probe.closed = !modal.open;
        window.__probe.restored = document.activeElement.id;
      });
    </script></body></html>`;
  const input = path.join(root, 'index.html');
  const state = path.join(root, 'state.json');
  const output = path.join(root, 'result.json');
  const offset = tag => Buffer.byteLength(source.slice(0, source.indexOf(tag)));
  const binding = { id: 'info', trigger: offset('<button'), target: offset('<dialog'),
    sha256: createHash('sha256').update(source).digest('hex'), ...change };
  writeFileSync(input, source);
  writeFileSync(state, JSON.stringify({ _duiDialog: binding }));
  const result = spawnSync(process.execPath, [
    '--experimental-vm-modules', fileURLToPath(new URL('./worker.mjs', import.meta.url)),
    '--document-scripts', '--root', root, '--html', input, '--state-json', state,
    '--out', output, '--probe-global', '__probe',
  ], { timeout: 15000, encoding: 'utf8' });
  assert.equal(result.status, 0, result.stderr);
  const report = JSON.parse(readFileSync(output, 'utf8'));
  assert.deepEqual(report.errors, []);
  return report;
}

const open = "document.querySelector('dialog').showModal()";
test('a source handler actually opens the mapped dialog and focuses its control', t => {
  const report = activate(t, open + ";window.__probe.focus=document.activeElement.id;document.querySelector('#outside').click()");
  assert.equal(report.dialogActivation.id, 'info');
  assert.equal(report.probe.focus, 'inside');
  assert.equal(report.probe.outside, 0);
});

test('Escape closes the dialog, restores focus and invalidates open evidence', t => {
  const report = activate(t, open + ";document.dispatchEvent(new KeyboardEvent('keydown',{key:'Escape'}))");
  assert.equal(report.dialogActivation, undefined);
  assert.equal(report.probe.closed, true);
  assert.equal(report.probe.restored, 'trigger');
});

test('missing handlers, disabled controls and stale source bytes never prove activation', t => {
  assert.equal(activate(t, '').dialogActivation, undefined);
  assert.equal(activate(t, "document.querySelector('dialog').open=true").dialogActivation, undefined);
  assert.equal(activate(t, open, { disabled: 'disabled' }).dialogActivation, undefined);
  assert.equal(activate(t, open, { change: { sha256: '0'.repeat(64) } }).dialogActivation, undefined);
});
