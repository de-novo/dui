import assert from "node:assert/strict";
import { test } from "node:test";
import { gtkAppsActions } from "./gtk-apps.mjs";

const APPS = [
  { name: "Alpha", isDefault: true, isRecommended: true },
  { name: "Beta", isRecommended: true },
  { name: "Gamma" },
];
const shown = (given, apps = APPS, installed = "list") => {
  const found = { slots: {}, numbers: {}, children: [] };
  const answer = gtkAppsActions.installed(found, apps, { rule: { installed }, given });
  if (answer === false) return false;
  return found.children.map(({ control: { variant, state = [] }, slots: { label } }) =>
    [variant ? `# ${label[0]}` : label[0], ...state].join(" "),
  );
};

test("a list shows the recommended applications and has its first row selected", () => {
  assert.deepEqual(shown({}), ["# Recommended Apps", "Alpha selected", "Beta"]);
  assert.deepEqual(shown({}, APPS, "focused")[1], "Alpha selected focused");
});

test("each group that the app asks for has rows of its own", () => {
  assert.deepEqual(shown({ "show-default": true, "show-other": true }), [
    "# Default App",
    "Alpha selected",
    "# Recommended Apps",
    "Alpha",
    "Beta",
    "# Other Apps",
    "Alpha",
    "Beta",
    "Gamma",
  ]);
});

test("a list without groups has the rows of one application side by side", () => {
  assert.deepEqual(shown({ "show-all": true }), [
    "Alpha selected",
    "Alpha",
    "Beta",
    "Beta",
    "Gamma",
  ]);
});

test("what was not measured stays open", () => {
  assert.equal(shown({ "show-fallback": true }), false);
  assert.equal(shown({ "show-all": true, "show-default": true }), false);
  assert.equal(shown({}, []), false);
  assert.equal(shown({}, [{ name: "Gamma" }]), false);
});

test("the button that opens the file is disabled while the list is known to be empty", () => {
  const actions = (given) => {
    const found = { slots: {} };
    gtkAppsActions.appButtons(found, true, { rule: { appButtons: "apps" }, given });
    return found.slots.actions[1].control;
  };
  assert.deepEqual(actions({ apps: [] }), {
    kind: "button",
    variant: "suggested",
    state: ["disabled"],
  });
  assert.deepEqual(actions({}), { kind: "button", variant: "suggested" });
});
