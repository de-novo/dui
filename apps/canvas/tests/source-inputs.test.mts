import assert from "node:assert/strict";
import { test } from "node:test";
import {
  decodeSourceInputs,
  sourceInputContext,
  type SourceInputs,
} from "../src/features/model/sourceInputs.ts";

const inputs: SourceInputs = {
  defaultState: "anonymous-offline",
  states: {
    "anonymous-offline": {
      slots: { "src/routes/login.tsx#LoginPage.consent": false },
      provenance: {
        slots: { "src/routes/login.tsx#LoginPage.consent": "declared fixture" },
      },
    },
    default: {
      slots: { "src/routes/login.tsx#LoginPage.locale": "en" },
      expressions: { 'localStorage.getItem("dui.notice")': null },
    },
    "picker-open": {
      slots: { "src/routes/login.tsx#LoginPage.pickerOpen": true },
    },
  },
};

test("the reserved default state layers under the project default", () => {
  const implicit = sourceInputContext(inputs, null);
  const explicitDefault = sourceInputContext(inputs, "default");
  const explicitProjectDefault = sourceInputContext(inputs, "anonymous-offline");
  for (const context of [implicit, explicitDefault, explicitProjectDefault]) {
    assert.equal(context.slotValues?.["src/routes/login.tsx#LoginPage.consent"], false);
    assert.equal(context.slotValues?.["src/routes/login.tsx#LoginPage.locale"], "en");
    assert.equal(context.expressionValues?.['localStorage.getItem("dui.notice")'], null);
  }
});

test("separate named states do not inherit first-visit values", () => {
  const context = sourceInputContext(inputs, "picker-open");
  assert.equal(context.slotValues?.["src/routes/login.tsx#LoginPage.pickerOpen"], true);
  assert.equal(context.slotValues?.["src/routes/login.tsx#LoginPage.locale"], undefined);
  assert.equal(context.expressionValues?.['localStorage.getItem("dui.notice")'], undefined);
});

test("source input provenance is decoded as evidence metadata", () => {
  assert.equal(
    inputs.states["anonymous-offline"]?.provenance?.slots?.[
      "src/routes/login.tsx#LoginPage.consent"
    ],
    "declared fixture",
  );
});

test("malformed source input provenance is rejected", () => {
  assert.throws(
    () =>
      decodeSourceInputs({
        states: {
          default: { provenance: "not metadata" },
        },
      }),
    /Invalid source input provenance/,
  );
});
