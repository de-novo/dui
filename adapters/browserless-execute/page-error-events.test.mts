// What a page hears of its own errors, and what the report says of those that it dealt with.
import assert from "node:assert/strict";
import { test } from "node:test";
import { runWorker } from "./test-support/run-worker.mjs";

type Listed = { type: string; message: string };
type Report = {
  html: string;
  errors: Listed[];
  loggedErrors: Listed[];
  reportedErrors: Listed[];
  uncaughtErrors: Listed[];
  completedWithoutFatalError: boolean;
};

const HEARS = `<script>
  window.heard = [];
  const write = () => document.body.setAttribute('data-heard', JSON.stringify(heard));
  const hear = (event) => {
    heard.push([event.type, event.message ?? String(event.reason), event.isTrusted]);
    write();
    if (window.deals) event.preventDefault();
  };
  addEventListener('error', hear);
  addEventListener('unhandledrejection', hear);
</script>`;

const page = (script: string, before = "") =>
  runWorker(
    `<!doctype html><body>${HEARS}<script>${before}</script><script>${script}</script></body>`,
  ) as unknown as Report;

const heard = ({ html }: Report) =>
  JSON.parse((/data-heard="([^"]*)"/.exec(html)?.[1] ?? "[]").replaceAll("&quot;", '"'));

const FAULTS = {
  "a script": ["throw new TypeError('broken')", "script-error"],
  "a timer": ["setTimeout(() => { throw new TypeError('broken'); }, 5)", "timer-error"],
  "a frame of an animation": [
    "requestAnimationFrame(() => { throw new TypeError('broken'); })",
    "timer-error",
  ],
  "a microtask": ["queueMicrotask(() => { throw new TypeError('broken'); })", "error"],
  "a listener": [
    "addEventListener('part', () => { throw new TypeError('broken'); }); dispatchEvent(new Event('part'))",
    "error",
  ],
  "a promise": ["Promise.reject(new TypeError('broken'))", "unhandledRejection"],
} as const;

for (const [name, [script, type]] of Object.entries(FAULTS)) {
  test(`a page hears once of an error in ${name}`, () => {
    const report = page(script);
    const event =
      name === "a promise"
        ? ["unhandledrejection", "TypeError: broken", true]
        : ["error", "Uncaught TypeError: broken", true];
    assert.deepEqual(heard(report), [event]);
    assert.deepEqual(
      report.errors.map((error) => [error.type, error.message]),
      [[type, "broken"]],
    );
    assert.deepEqual(report.loggedErrors, []);
  });

  test(`a page that cancels the event has dealt with an error in ${name}`, () => {
    const report = page(script, "window.deals = true");
    assert.equal(heard(report).length, 1);
    assert.deepEqual([report.errors, report.uncaughtErrors], [[], []]);
    assert.deepEqual(
      report.loggedErrors.map((error) => [error.type, error.message]),
      [[type, "broken"]],
    );
    assert.equal(report.completedWithoutFatalError, true);
  });
}

test("a module that throws tells the page and is still what ends it", () => {
  const report = runWorker(
    `<!doctype html><body>${HEARS}<script type="module">throw new TypeError('broken')</script></body>`,
  ) as unknown as Report;
  assert.deepEqual(heard(report), [["error", "Uncaught TypeError: broken", true]]);
  assert.equal(report.completedWithoutFatalError, false);
});

test("`onerror` gets the words, the address and the error, and true cancels", () => {
  const report = page(
    "setTimeout(() => { throw 'text'; })",
    `onerror = (...given) => {
      document.body.title = JSON.stringify([given.length, given[0], given[1] === location.href, given[4]]);
      return true;
    };`,
  );
  assert.match(report.html, /title="\[5,&quot;Uncaught text&quot;,true,&quot;text&quot;\]"/);
  assert.deepEqual(report.errors, []);
});

test("an error in the listener for errors is not told again, and ends nothing", () => {
  const report = page(
    "setTimeout(() => { throw new Error('first'); })",
    "let turns = 0; addEventListener('error', () => { turns += 1; document.body.title = turns; throw new Error('second'); })",
  );
  assert.match(report.html, /title="1"/);
  assert.deepEqual(
    report.errors.map(({ message }) => message),
    ["first"],
  );
});

test("a page can throw what is no error", () => {
  const report = page("setTimeout(() => { throw null; }); Promise.reject(undefined)");
  assert.deepEqual(
    heard(report)
      .map(([type, words]: string[]) => [type, words])
      .sort(),
    [
      ["error", "Uncaught null"],
      ["unhandledrejection", "undefined"],
    ],
  );
  assert.equal(report.errors.length, 2);
});

test("an event that the page makes itself is no error of it", () => {
  const report = page("dispatchEvent(new ErrorEvent('error', { message: 'mine' }))");
  assert.deepEqual(heard(report), [["error", "mine", false]]);
  assert.deepEqual([report.errors, report.loggedErrors], [[], []]);
});

test("`reportError()` lists what the page reports, also when a listener cancels it", () => {
  for (const [before, listed] of [
    ["", "errors"],
    ["window.deals = true", "loggedErrors"],
  ] as const) {
    const report = page("reportError(new TypeError('broken'))", before);
    assert.deepEqual(heard(report), [["error", "Uncaught TypeError: broken", true]]);
    assert.deepEqual(
      report[listed].map((error) => [error.type, error.message]),
      [["reported-error", "broken"]],
    );
    assert.equal(report.reportedErrors.length, 1);
    assert.equal(report.completedWithoutFatalError, true);
  }
});
