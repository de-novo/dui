import assert from "node:assert/strict";
import { test } from "node:test";
import { mountedAttributeValue } from "../src/features/model/modelDocument.ts";

const note = 'Say "go" <now> & next';

test("source-proven state attributes and aria-busy keep false and absent distinct", () => {
  assert.equal(mountedAttributeValue("aria-busy", "true"), "true");
  assert.equal(mountedAttributeValue("aria-busy", true), "true");
  assert.equal(mountedAttributeValue("aria-busy", false), "false");
  assert.equal(mountedAttributeValue("aria-busy", "false"), "false");
  assert.equal(mountedAttributeValue("data-progress-state", "busy"), "busy");
  assert.equal(mountedAttributeValue("data-progress-state", true), "true");
  assert.equal(mountedAttributeValue("data-progress-state", false), null);
  assert.equal(mountedAttributeValue("data-progress-state", "false"), "false");
  assert.equal(mountedAttributeValue("data-progress-state", ""), "");
  assert.equal(mountedAttributeValue("data-progress-state", 0), "0");
  assert.equal(mountedAttributeValue("data-state", "open"), "open");
  assert.equal(mountedAttributeValue("data-note", note), note);
});

test("unknown values, handlers, and reserved viewer attributes stay absent", () => {
  for (const value of [
    null,
    undefined,
    { state: "busy" },
    ["busy"],
    Number.NaN,
    Number.POSITIVE_INFINITY,
  ]) {
    assert.equal(mountedAttributeValue("aria-busy", value), null);
    assert.equal(mountedAttributeValue("data-progress-state", value), null);
  }
  assert.equal(mountedAttributeValue("onClick", "alert(1)"), null);
  assert.equal(mountedAttributeValue("onclick", "alert(1)"), null);
  assert.equal(mountedAttributeValue("id", "shipment"), null);
  assert.equal(mountedAttributeValue("data-model-node", "reserved"), null);
  assert.equal(mountedAttributeValue("data-model-module", "reserved"), null);
  assert.equal(mountedAttributeValue("DATA-MODEL-NODE", "reserved"), null);
  assert.equal(mountedAttributeValue("data-dui-private", "hidden"), null);
  assert.equal(mountedAttributeValue("data-dui-dom-parent", "section"), null);
  assert.equal(mountedAttributeValue("data-Progress-state", "busy"), null);
});

test("existing visual attributes keep their boolean and string behavior", () => {
  assert.equal(mountedAttributeValue("aria-label", "Shipment status"), "Shipment status");
  assert.equal(mountedAttributeValue("aria-expanded", false), "false");
  assert.equal(mountedAttributeValue("disabled", true), "");
  assert.equal(mountedAttributeValue("disabled", false), null);
  assert.equal(mountedAttributeValue("open", true), "");
  assert.equal(mountedAttributeValue("title", 3), "3");
});

test("only string language and recognized direction values reach inert elements", () => {
  assert.equal(mountedAttributeValue("lang", "ko-KR"), "ko-KR");
  assert.equal(mountedAttributeValue("lang", ""), "");
  assert.equal(mountedAttributeValue("dir", "RTL"), "rtl");
  assert.equal(mountedAttributeValue("dir", "auto"), "auto");
  for (const raw of [true, false, 3, null, undefined, {}]) {
    assert.equal(mountedAttributeValue("lang", raw), null);
    assert.equal(mountedAttributeValue("dir", raw), null);
  }
  for (const dir of ["right", "rtl x", ""]) assert.equal(mountedAttributeValue("dir", dir), null);
});
