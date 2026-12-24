// The parts of its address that a page reads.
import assert from "node:assert/strict";
import test from "node:test";
import { runWorker } from "../test-support/run-worker.mjs";

const readsOf = (script: string) =>
  runWorker(`<!doctype html><html><body><script>${script}</script></body></html>`).routing
    .addressReads;

test("a part of the address counts once the page reads it", () => {
  assert.deepEqual(readsOf("document.title = location.hash"), { hash: true, pathname: false });
  assert.deepEqual(readsOf("document.title = document.location.pathname"), {
    hash: false,
    pathname: true,
  });
  assert.deepEqual(readsOf("const { hash, pathname } = location"), { hash: true, pathname: true });
});

test("what the worker does with the address is no read of the page", () => {
  const script = `history.pushState(null, "", "#/a");
    fetch("/items").catch(() => {});
    document.title = new URL("next", location.href).href`;
  assert.deepEqual(readsOf(script), { hash: false, pathname: false });
});
