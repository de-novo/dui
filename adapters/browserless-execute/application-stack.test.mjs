import assert from 'node:assert/strict';
import test from 'node:test';
import { applicationStack } from './application-stack.mjs';
import { runWorker } from './test-support/run-worker.mjs';

const runtime = new URL('./worker.js', import.meta.url).href;

test('a recorded stack keeps the frames of the application only', () => {
  assert.equal(applicationStack(`${runtime}:2\nvar a=1;throw b;\n        ^\n\nTypeError: no\n  such thing
    at i (${runtime}:2:9)
    at Array.map (<anonymous>)
    at new Promise (<anonymous>)
    at render (file:///app/assets/index.js:1:20)
    at Array.forEach (<anonymous>)
    at async file:///app/assets/index.js:3:1
    at eval (eval at run (https://app.example/x.js:1:2), <anonymous>:1:1)
    at String (<anonymous>)
    at async ${runtime}:9:9
    at dui-runtime:4:4
    at Script.runInContext (node:vm:149:12)`), `TypeError: no\n  such thing
    at Array.map (<anonymous>)
    at new Promise (<anonymous>)
    at render (file:///app/assets/index.js:1:20)
    at Array.forEach (<anonymous>)
    at async file:///app/assets/index.js:3:1
    at eval (eval at run (https://app.example/x.js:1:2), <anonymous>:1:1)`);
});

test('an excerpt whose marker is cut off is the runtime\'s all the same', () => {
  const excerpt = `dui-runtime:213\n${'x'.repeat(2_000)}\n${' '.repeat(1_020)}\n\n`;
  assert.equal(applicationStack(`${excerpt}TypeError: no`), 'TypeError: no');
});

test('an excerpt of the application stays with its error', () => {
  const stack = '/app/index.html:3\nlet let = 1;\n    ^^^\n\nSyntaxError: let is disallowed';
  assert.equal(applicationStack(stack), stack);
});

test('an error the runtime throws in a script is recorded with the script that caused it', () => {
  const report = runWorker(`<!doctype html><html><body><script>
    function draw() { document.createElement('canvas').getContext('2d').createLinearGradient(NaN); }
    draw();
  </script></body></html>`);
  const [{ stack }] = report.errors;
  assert.match(stack, /^TypeError: .*\n {4}at draw \(\S*index\.html:2:\d+\)\n {4}at \S*index\.html:3:\d+$/);
});
