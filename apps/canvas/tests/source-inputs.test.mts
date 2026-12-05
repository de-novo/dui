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

test("measured mock states override first-render values but not declared defaults", () => {
  const width = "src/shell.tsx#Shell.width";
  const other = "src/shell.tsx#Shell.other";
  const expression = 'localStorage.getItem("shell.width")';
  const measuredInputs = (
    defaultState?: string,
    declared?: SourceInputs["states"][string],
  ): SourceInputs => ({
    ...(defaultState ? { defaultState } : {}),
    states: {
      ...(declared ? { declared } : {}),
      default: {
        slots: { [width]: "wide", [other]: "first visit" },
        expressions: { [expression]: "first expression" },
        provenance: {
          slots: { [width]: "default state: first-render measured value" },
        },
      },
      "mock:Shell.width-mobile": {
        slots: { [width]: "mobile", [other]: "mock other" },
        expressions: { [expression]: "mock expression" },
        provenance: {
          slots: {
            [width]: "measured: type PanelWidth at src/shell.tsx:10",
            [other]: "mock: type string at src/shell.tsx:12",
          },
        },
      },
    },
  });

  const withoutDeclared = sourceInputContext(measuredInputs(), "mock:Shell.width-mobile");
  assert.equal(withoutDeclared.slotValues?.[width], "mobile");
  assert.equal(withoutDeclared.slotValues?.[other], "first visit");
  assert.equal(withoutDeclared.expressionValues?.[expression], "first expression");

  const withDeclared = sourceInputContext(
    measuredInputs("declared", {
      slots: { [width]: "narrow" },
      expressions: { [expression]: "declared expression" },
    }),
    "mock:Shell.width-mobile",
  );
  assert.equal(withDeclared.slotValues?.[width], "narrow");
  assert.equal(withDeclared.slotValues?.[other], "first visit");
  assert.equal(withDeclared.expressionValues?.[expression], "declared expression");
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
