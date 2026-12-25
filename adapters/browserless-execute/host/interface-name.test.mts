// A page sees each interface under its own name, as Web IDL has it.
import assert from "node:assert/strict";
import { test } from "node:test";
import { runWorker } from "../test-support/run-worker.mjs";

/** What `script` returns in a page. */
function answer(script: string) {
  const { html } = runWorker(`<!doctype html><pre></pre><script>
    document.querySelector('pre').textContent = JSON.stringify((() => { ${script} })());
  </script>`);
  return JSON.parse(/<pre>(.*?)<\/pre>/.exec(html)![1]);
}

test("an object of the platform says which interface it is of", () => {
  const names = [
    "ResizeObserver",
    "IntersectionObserver",
    "FontFace",
    "MessageChannel",
    "MessagePort",
    "AnimationEvent",
    "XMLHttpRequest",
    "WebSocket",
    "EventSource",
    "Worker",
  ];
  const said = answer(`return ${JSON.stringify(names)}.map((name) => [
    Object.prototype.toString.call(window[name].prototype), window[name].name]);`);
  assert.deepEqual(
    said,
    names.map((name) => [`[object ${name}]`, name]),
  );
});

test("a class of the page that extends an interface keeps its own name", () => {
  const said = answer(`class Watcher extends ResizeObserver {}
    const watcher = new Watcher(() => {});
    return [Watcher.name, String(watcher)];`);
  assert.deepEqual(said, ["Watcher", "[object ResizeObserver]"]);
});

test("an observer kept in a store of plain objects still observes", () => {
  // Stores that watch their values wrap plain objects only, and tell them by the class string.
  const said = answer(`const stored = (value) =>
      Object.prototype.toString.call(value) === '[object Object]' ? new Proxy(value, {}) : value;
    const failures = [];
    for (const name of ['ResizeObserver', 'IntersectionObserver']) {
      const observer = stored(new window[name](() => {}));
      try { observer.observe(document.body); observer.disconnect(); } catch (error) { failures.push(name + ': ' + error.message); }
    }
    return failures;`);
  assert.deepEqual(said, []);
});
