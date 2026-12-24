import assert from "node:assert/strict";
import { test } from "node:test";
import { needsMac, reportTotal } from "./picture-machines.mjs";

const host = { inSanFrancisco: (one) => one.look === "cupertino" };
const withText = { look: "cupertino", parts: { labels: [{ frame: {}, text: "9" }] } };

test("only a text in San Francisco needs a Mac, and only on another system", () => {
  assert.equal(needsMac(host, withText, "linux"), true);
  assert.equal(needsMac(host, withText, "darwin"), false);
  assert.equal(needsMac(host, { look: "cupertino", parts: { labels: [] } }, "linux"), false);
  assert.equal(needsMac(host, { ...withText, look: "material3" }, "linux"), false);
  assert.equal(needsMac({}, withText, "linux"), false);
});

test("pictures left to a Mac are counted, outside the total", () => {
  const rows = ["equal", "needsMac", "near", "equal"].map((verdict) => ({ verdict }));
  assert.deepEqual(reportTotal(rows), ["1 of 4 pictures need a Mac, because their texts are in San Francisco; they are not judged here", '3 pictures: {"equal":2,"near":1}']);
  assert.deepEqual(reportTotal(rows.filter(({ verdict }) => verdict !== "needsMac")), ['3 pictures: {"equal":2,"near":1}']);
});
