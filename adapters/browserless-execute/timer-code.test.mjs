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
