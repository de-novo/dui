import assert from "node:assert/strict";
import { test } from "node:test";
import type { Model } from "../src/features/model/modelDocument.ts";
import {
  activeSourceStateOption,
  inputLabelForSlot,
  reachableInputs,
  sourceStateMatches,
  sourceStateOptions,
} from "../src/features/model/stateOptions.ts";
import type { SourceInputs } from "../src/features/model/sourceInputs.ts";
import { parseSelection, withSearchChanges } from "../src/model/selection.ts";
import type { ScreenMap } from "../src/data/overview.ts";

const bag = "src/routes/login.tsx#LoginPage.bag";
const pickerOpen = "src/routes/login.tsx#LoginPage.pickerOpen";
const other = "src/routes/other.tsx#OtherPage.other";

const model = {
  schemaVersion: 1,
  components: [
    {
      id: "src/App.tsx#App",
      name: "App",
      root: {
        id: "src/App.tsx#App@0",
        kind: "instance",
        component: "src/routes/login.tsx#LoginPage",
      },
    },
    {
      id: "src/routes/login.tsx#LoginPage",
      name: "LoginPage",
      slots: [
        { id: bag, name: "bag", kind: "prop", type: { kind: "unknown" } },
        { id: pickerOpen, name: "pickerOpen", kind: "prop", type: { kind: "boolean" } },
      ],
      root: {
        id: "src/routes/login.tsx#LoginPage@0",
        kind: "branch",
        on: { kind: "opaque", text: "bag.error" },
        arms: [],
      },
    },
    {
      id: "src/routes/other.tsx#OtherPage",
      name: "OtherPage",
      slots: [{ id: other, name: "other", kind: "prop", type: { kind: "string" } }],
      root: { id: "src/routes/other.tsx#OtherPage@0", kind: "text", parts: [] },
    },
  ],
} as unknown as Model;

const inputs: SourceInputs = {
  defaultState: "anonymous-offline",
  states: {
    default: {
      slots: { "src/routes/login.tsx#LoginPage.locale": "en" },
    },
    "anonymous-offline": {
      slots: { [pickerOpen]: false },
    },
    "picker-open": {
      slots: { [pickerOpen]: true },
    },
    "mock:LoginPage.bag-error-value": {
      slots: { [bag]: { error: "mock error" } },
      provenance: {
        slots: { [bag]: "mock: type LoginBag at src/routes/login.tsx:12" },
      },
    },
    "mock:LoginPage.bag-siteKey-value": {
      slots: { [bag]: { siteKey: "mock siteKey" } },
      provenance: {
        slots: { [bag]: "mock: type LoginBag at src/routes/login.tsx:12" },
      },
    },
    "mock:OtherPage.other-value": {
      slots: { [other]: "mock other" },
      provenance: {
        slots: { [other]: "mock: type string at src/routes/other.tsx:4" },
      },
    },
    "mock:combined-first": {
      slots: { [bag]: { error: null }, [other]: "mock other" },
      provenance: {
        slots: {
          [bag]: "mock: type LoginBag at src/routes/login.tsx:12",
          [other]: "mock: type string at src/routes/other.tsx:4",
        },
      },
    },
  },
};

test("reachable inputs follow the recursive component closure", () => {
  const reachable = reachableInputs(model, "src/App.tsx#App");
  assert.equal(reachable.slots.has(bag), true);
  assert.equal(reachable.slots.has(other), false);
  assert.equal(reachable.expressions.has("bag.error"), true);
  assert.equal(inputLabelForSlot(bag), "LoginPage.bag");
});

test("state choices put the declared default first and group reachable mocks by input", () => {
  const choices = sourceStateOptions(model, inputs, "src/App.tsx#App");
  assert.ok(choices);
  assert.equal(choices.groups[0]?.kind, "declared");
  assert.deepEqual(
    choices.groups[0]?.items.map((item) => item.value),
    ["anonymous-offline", "picker-open"],
  );
  const bagGroup = choices.groups.find((group) => group.kind === "input");
  assert.equal(bagGroup?.inputLabel, "LoginPage.bag");
  assert.deepEqual(bagGroup?.items.map((item) => item.label).sort(), [
    "error: value",
    "siteKey: value",
  ]);
  assert.equal(
    choices.options.some((item) => item.value === "mock:OtherPage.other-value"),
    false,
  );
  assert.equal(
    choices.options.some((item) => item.value === "mock:combined-first"),
    true,
  );
});

test("state search matches grouped input names, variants, state names, and provenance", () => {
  const choices = sourceStateOptions(model, inputs, "src/App.tsx#App");
  const error = choices?.options.find((item) => item.value === "mock:LoginPage.bag-error-value");
  assert.equal(sourceStateMatches(error, "loginpage bag error"), true);
  assert.equal(sourceStateMatches(error, "loginbag src/routes/login.tsx:12"), true);
  assert.equal(sourceStateMatches(error, "sitekey"), false);
});

test("an unrelated reachable screen shows its default while a mock state is selected elsewhere", () => {
  const choices = sourceStateOptions(model, inputs, "src/routes/other.tsx#OtherPage");
  assert.equal(
    activeSourceStateOption(choices, "mock:LoginPage.bag-error-value")?.value,
    "anonymous-offline",
  );
});

test("a mock state carries compact marker provenance", () => {
  const choices = sourceStateOptions(model, inputs, "src/App.tsx#App");
  const active = activeSourceStateOption(choices, "mock:LoginPage.bag-error-value");
  assert.equal(active?.kind, "mock");
  assert.equal(active?.measured, false);
  assert.deepEqual(active?.provenance, [
    {
      input: bag,
      inputLabel: "LoginPage.bag",
      text: "mock: type LoginBag at src/routes/login.tsx:12",
    },
  ]);
});

test("a measured state carries distinct marker metadata and provenance", () => {
  const measuredInputs: SourceInputs = {
    ...inputs,
    states: {
      ...inputs.states,
      "mock:LoginPage.bag-mobile": {
        slots: { [bag]: { width: "mobile" } },
        provenance: {
          slots: { [bag]: "measured: type PanelWidth at src/shell.tsx:10" },
        },
      },
    },
  };
  const choices = sourceStateOptions(model, measuredInputs, "src/App.tsx#App");
  const active = activeSourceStateOption(choices, "mock:LoginPage.bag-mobile");
  assert.equal(active?.kind, "mock");
  assert.equal(active?.measured, true);
  assert.deepEqual(active?.provenance, [
    {
      input: bag,
      inputLabel: "LoginPage.bag",
      text: "measured: type PanelWidth at src/shell.tsx:10",
    },
  ]);
});

test("URL state round trip preserves mock state deep links", () => {
  const archive = {
    screens: [
      {
        id: "route:/login",
        path: "/login",
        component: "src/App.tsx#App",
        cells: [],
      },
    ],
    links: [],
  } as ScreenMap;
  const state = "mock:LoginPage.bag-error-value";
  const next = withSearchChanges("https://viewer.example/?view=details", {
    screen: "route:/login",
    state,
  });
  const selection = parseSelection(next.search, archive);
  assert.equal(selection.state, state);
  assert.equal(selection.screen, "route:/login");
  assert.equal(
    activeSourceStateOption(sourceStateOptions(model, inputs, "src/App.tsx#App"), state)?.value,
    state,
  );
  assert.equal(
    activeSourceStateOption(sourceStateOptions(model, inputs, "src/App.tsx#App"), "default")?.value,
    "anonymous-offline",
  );
});
