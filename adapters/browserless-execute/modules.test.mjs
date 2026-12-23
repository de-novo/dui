// The worker's modules only define things; worker.mjs installs them in one fixed order.
// These checks keep the import graph from deciding that order.
import assert from 'node:assert/strict';
import { readFileSync, readdirSync } from 'node:fs';
import path from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';

const here = path.dirname(fileURLToPath(import.meta.url));
const modules = readdirSync(here, { recursive: true })
  .filter((file) => file.endsWith('.mjs') && !file.endsWith('.test.mjs') && !file.startsWith('test-support'))
  .sort();
const source = (file) => readFileSync(path.join(here, file), 'utf8');
// Import specifiers of a module in evaluation order, as paths below this folder.
const imports = new Map(modules.map((file) => [
  file,
  [...source(file).matchAll(/^(?:import|export)\b[^;]*?\bfrom '(\.{1,2}\/[^']+\.mjs)'/gm)]
    .map(([, specifier]) => path.join(path.dirname(file), specifier)),
]));

function evaluationOrder(entry) {
  const order = [];
  const open = new Set();
  const visit = (file, trail) => {
    assert.ok(!open.has(file), `import cycle: ${[...trail, file].join(' -> ')}`);
    if (order.includes(file)) return;
    open.add(file);
    for (const next of imports.get(file)) visit(next, [...trail, file]);
    open.delete(file);
    order.push(file);
  };
  visit(entry, []);
  return order;
}

test('the worker modules have no import cycle and none is left out', () => {
  const reached = new Set([...evaluationOrder('worker.mjs'), ...evaluationOrder('server-worker.mjs')]);
  assert.deepEqual(modules.filter((file) => !reached.has(file)), []);
});

test('the heap hook is captured before the document of the sandbox exists', () => {
  const order = evaluationOrder('worker.mjs');
  assert.ok(order.indexOf('host/memory.mjs') < order.indexOf('host/sandbox.mjs'));
});

test('only the entry waits at the top level', () => {
  const waiting = modules.filter((file) => /^(?:await |(?:const|let) [^=\n]+ = await )/m.test(source(file)));
  assert.deepEqual(waiting, ['server-worker.mjs', 'worker.mjs']);
});
