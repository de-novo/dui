import assert from "node:assert/strict";
import test from "node:test";
import { runWorker, type WorkerReport } from "../test-support/run-worker.mjs";
import { MADE_UP, namesValue, NO_FILE } from "./address-values.mts";

type Facts = WorkerReport["network"]["failed"];

/** A list that shows the letter of a person whose picture fails, as avatars do. */
function people(script: string, state: object): WorkerReport {
  return runWorker(
    `<!doctype html><html><body><script>
    function avatar(src) {
      const image = document.createElement('img');
      image.addEventListener('error', () => { image.replaceWith('G'); });
      image.src = src;
      document.body.append(image);
    }
    ${script}
  </script></body></html>`,
    { state },
  );
}

const pictures = (facts: Facts) => facts.filter(({ type }) => type === "img");

test("a picture that is no file of a static build fails and the page shows its initials", () => {
  const { html, network } = people("avatar(undefined + '?size=25x25')", { _duiStaticFiles: true });
  assert.match(html, /<body>[\s\S]*G<\/body>/);
  assert.doesNotMatch(html, /<img/);
  assert.deepEqual(pictures(network.pending), []);
  const [failed, ...others] = pictures(network.failed);
  assert.deepEqual(others, []);
  assert.equal(failed?.reason, NO_FILE);
  assert.match(failed?.url ?? "", /undefined\?size=25x25$/);
});

test("a picture of a build with its own server stays open", () => {
  const { html, network } = people("avatar('/uploads/one.png')", {});
  assert.match(html, /<img/);
  assert.deepEqual(pictures(network.failed), []);
  assert.equal(pictures(network.pending).length, 1);
});

test("a picture on another address stays open", () => {
  const { network } = people("avatar('https://media.example/one.png')", { _duiStaticFiles: true });
  assert.deepEqual(pictures(network.failed), []);
  assert.equal(pictures(network.pending).length, 1);
});

test("a picture whose address comes from a mocked answer stays open", () => {
  const body = { people: [{ picture: "/faces/one.png" }, { id: 7 }] };
  const state = {
    _duiStaticFiles: true,
    environment: { resources: { "/api/people": { body } } },
  };
  const { network } = people(
    `fetch('/api/people').then((answer) => answer.json()).then(({ people: [one, two] }) => {
      avatar(one.picture + '?size=25');
      avatar('/faces/' + two.id + '.png');
      avatar('/faces/70.png');
    })`,
    state,
  );
  const open = pictures(network.pending);
  assert.deepEqual(
    open.map(({ url, reason }) => [new URL(url).pathname, reason]),
    [
      ["/faces/one.png", MADE_UP],
      ["/faces/7.png", MADE_UP],
    ],
  );
  assert.deepEqual(
    pictures(network.failed).map(({ url }) => new URL(url).pathname),
    ["/faces/70.png"],
  );
});

test("a value is found only as a part of its own", () => {
  assert.ok(namesValue("/faces/7.png", "7"));
  assert.ok(namesValue("/faces/70-7.png", "7"));
  assert.ok(!namesValue("/faces/70.png", "7"));
  assert.ok(namesValue("/faces/one.png", "/faces/one.png"));
  assert.ok(!namesValue("/undefined", "fin"));
});
