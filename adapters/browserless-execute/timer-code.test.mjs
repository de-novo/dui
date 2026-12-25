import assert from 'node:assert/strict';
import test from 'node:test';
import { evaluateInDocument, runWorker } from './test-support/run-worker.mjs';

test('a timer runs its text as a script of the page', () => {
  assert.deepEqual(evaluateInDocument(`
    const local = 'closure';
    globalThis.order = [];
    const ids = [
      setTimeout('order.push([typeof local, this === window, performance.now()]); var declared = 1; let lexical = 2;', 20),
      setTimeout(\`order.push([declared, lexical, new Function('return typeof process')()])\`, 30),
      setTimeout('order.push("cancelled")', 5),
      setTimeout(null), setTimeout({ toString: () => 'order.push("text")' }),
    ];
    clearTimeout(ids[2]);
    globalThis.left = 2;
    globalThis.interval = setInterval('order.push("tick"); if (--left === 0) clearInterval(interval)', 8);
    await new Promise((resolve) => setTimeout(resolve, 100));
    return { order, ids: ids.every((id) => id > 0), declared: window.declared };`), {
    order: ['text', 'tick', 'tick', ['undefined', true, 20], [1, 2, 'undefined']], ids: true, declared: 1,
  });
});

test('text that is no script is an error of the page, and a loop of text ends', () => {
  const report = runWorker(`<!doctype html><body><script>
    setTimeout('not a script', 1);
    setTimeout('import("node:fs").catch((error) => document.body.setAttribute("data-import", error.name))', 2);
    var turns = 0;
    function turn() { turns += 1; setTimeout('turn()', 1000); }
    turn();
  </script></body>`);
  assert.deepEqual(report.errors.map(({ type, name }) => [type, name]), [['timer-error', 'SyntaxError']]);
  assert.match(report.html, /data-import="\w*Error"/);
  assert.equal(report.settled, true);
  assert.ok(report.timerDrain.fired <= 512);
});

test('text in the timer of a frame runs in the frame', () => {
  assert.deepEqual(evaluateInDocument(`
    const { contentWindow: frame } = document.body.appendChild(document.createElement('iframe'));
    frame.setTimeout('var inFrame = this === window && window !== parent', 1);
    await new Promise((resolve) => setTimeout(resolve, 5));
    return [frame.inFrame, typeof inFrame];`), [true, 'undefined']);
});

test('a page is shown after its last change, and one that never ends as it settled', () => {
  const shown = (script) => {
    const { timeStates, html } = runWorker(`<!doctype html><body><script>${script}</script></body>`, {
      state: { executionTime: { selection: 'shown' } },
    });
    return [timeStates.shown, timeStates.selection?.id, timeStates.selectionError, /data-step="(\w+)"/.exec(html)?.[1]];
  };
  const step = (name, ms) => `setTimeout(() => { document.body.dataset.step = '${name}'; }, ${ms});`;
  assert.deepEqual(shown(step('first', 0)), ['last-change', 'settle', null, 'first']);
  assert.deepEqual(shown(step('first', 0) + step('second', 2000) + step('last', 4000)), ['last-change', 't4000', null, 'last']);
  assert.deepEqual(shown(`${step('first', 0)} setInterval(() => { document.body.dataset.step += 'x'; }, 3000);`),
    ['settled', 'settle', null, 'first']);
  // Work far off does not keep a page from resting after the changes before it.
  const minutely = "setInterval(() => { document.body.dataset.step += 'x'; }, 60000);";
  assert.deepEqual(shown(step('first', 0) + step('last', 900) + minutely), ['rest', 't900', null, 'last']);
  assert.deepEqual(shown(step('first', 0) + minutely), ['settled', 'settle', null, 'first']);
  // Nothing is chosen for a page that never settles: its report has the final document.
  assert.deepEqual(shown("let n = 0; setInterval(() => { document.body.dataset.step = 'n' + n++; }, 100);").slice(0, 3),
    [undefined, undefined, null]);
});
