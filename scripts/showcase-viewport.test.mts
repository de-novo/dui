import assert from "node:assert/strict";
import test from "node:test";
import { viewportTimeoutMs } from "./lib/pagesModel.ts";

test("Pages scales only executed viewport commands and caps the total deadline", () => {
  assert.equal(viewportTimeoutMs(10, false), 300_000);
  assert.equal(viewportTimeoutMs(100, false), 300_000);
  assert.equal(viewportTimeoutMs(1, true), 300_000);
  assert.equal(viewportTimeoutMs(5, true), 450_000);
  assert.equal(viewportTimeoutMs(10, true), 900_000);
  assert.equal(viewportTimeoutMs(100, true), 900_000);
});
