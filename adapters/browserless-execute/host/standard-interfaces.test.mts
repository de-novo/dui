// The rules of the standards for AnimationEvent, TextEvent and History.scrollRestoration.
import assert from "node:assert/strict";
import { test } from "node:test";
import { runWorker } from "../test-support/run-worker.mjs";

/** What `script` returns in a page, and which interfaces the run says are missing. */
function answers(script: string) {
  const { html, missingBrowserApis } = runWorker(`<!doctype html><pre></pre><script>
    const failure = (run) => { try { run(); return 'none'; } catch (error) { return error.name; } };
    (async () => { document.querySelector('pre').textContent = JSON.stringify(await (async () => { ${script} })()); })();
  </script>`);
  return {
    said: JSON.parse(/<pre>(.*?)<\/pre>/.exec(html)![1]),
    missing: missingBrowserApis ?? [],
  };
}

test("an AnimationEvent says which animation it belongs to", () => {
  const { said, missing } = answers(
    `const event = new AnimationEvent('animationend', { animationName: 'turn', elapsedTime: 1.5, bubbles: true });
     const plain = new AnimationEvent('x');
     let heard; document.body.addEventListener('animationend', (seen) => { heard = seen === event; });
     document.querySelector('pre').dispatchEvent(event);
     return [event.animationName, event.elapsedTime, event.pseudoElement, heard, event instanceof Event,
       plain.animationName, plain.elapsedTime, plain.bubbles, AnimationEvent.name,
       failure(() => new AnimationEvent('x', { elapsedTime: NaN }))];`,
  );
  assert.deepEqual(said, [
    "turn",
    1.5,
    "",
    true,
    true,
    "",
    0,
    false,
    "AnimationEvent",
    "TypeError",
  ]);
  assert.ok(!missing.includes("AnimationEvent"));
});

test("a TextEvent comes from createEvent and is filled by initTextEvent", () => {
  const { said, missing } = answers(
    `const event = document.createEvent('textevent');
     const early = failure(() => document.dispatchEvent(event));
     event.initTextEvent('textInput', true, true, window, 'typed');
     let during; document.addEventListener('textInput', (seen) => { seen.initTextEvent('other', false, false, null, 'no'); during = seen.data; });
     document.dispatchEvent(event);
     return [event instanceof TextEvent, event instanceof UIEvent, early, event.type, during, event.cancelable,
       failure(() => new TextEvent('x')), document.createEvent('Event') instanceof TextEvent];`,
  );
  assert.deepEqual(said, [
    true,
    true,
    "InvalidStateError",
    "textInput",
    "typed",
    true,
    "TypeError",
    false,
  ]);
  assert.ok(!missing.includes("TextEvent"));
});

test("scrollRestoration belongs to the entry of the history", () => {
  const { said } = answers(
    `const seen = [history.scrollRestoration];
     history.scrollRestoration = 'manual'; history.scrollRestoration = 'sometimes'; seen.push(history.scrollRestoration);
     history.pushState(null, '', '#next'); seen.push(history.scrollRestoration);
     history.scrollRestoration = 'auto'; history.back();
     await new Promise((done) => addEventListener('popstate', done, { once: true }));
     seen.push(history.scrollRestoration); return seen;`,
  );
  assert.deepEqual(said, ["auto", "manual", "manual", "manual"]);
});

test("WebKitCSSMatrix is another name of DOMMatrix", () => {
  assert.deepEqual(answers("return [WebKitCSSMatrix === DOMMatrix];").said, [true]);
});
