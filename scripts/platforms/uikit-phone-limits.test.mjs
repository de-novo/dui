import assert from "node:assert/strict";
import test from "node:test";
import { table, tableOfMac, measuredFiles } from "./uikit-look.mjs";
import { SHAPED_BY_PHONE, limitOfMac } from "./uikit-look/phone.mjs";

test("a Catalyst picture is limited where a control inside it has another shape on an iPhone", () => {
  const row = (kind) => ({ kind: "list", slots: { content: [{ kind: "list-row", slots: { content: [{ kind }, "Go"] } }] } });
  assert.match(limitOfMac("list.a", row("color-button")), /color-button/);
  assert.equal(limitOfMac("list.b", row("slider")), undefined);
  assert.match(limitOfMac("color-button", { kind: "color-button" }), /color-button/);
});

test("the look with the values of Mac Catalyst has every kind but those that only an iPhone shapes", () => {
  const [mac, phone] = [tableOfMac(), table(measuredFiles())].map(({ controls }) => Object.keys(controls));
  assert.deepEqual(phone.filter((kind) => !mac.includes(kind) && !SHAPED_BY_PHONE.includes(kind)), []);
});
