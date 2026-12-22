import assert from "node:assert/strict";
import fs from "node:fs";
import test from "node:test";
import { stateScreens, verifyStateScreen } from "./lib/pagesStateModels.ts";

const read = (p: string) =>
  JSON.parse(fs.readFileSync("adapters/render-gpui/fixtures/" + p, "utf8"));
const inputs = read("workspace/dui.json").sourceInputs;
const published = read("showcase/workspace/source-inputs.json");
const screens = ["Orders", "Settings"].map((id) => ({
  id,
  component: "App.tsx#" + id,
  route: "/" + id,
}));
test("only declared state owners are selected with no private execution data", () => {
  const result = stateScreens(screens, published, inputs);
  assert.deepEqual(
    result.map((v) => [v.state, v.screen.id]),
    [
      ["compact", "Settings"],
      ["empty", "Orders"],
      ["error", "Orders"],
      ["filter-open", "Orders"],
    ],
  );
  assert(!JSON.stringify(result).includes("sessionStorage"));
  assert.throws(() => stateScreens([...screens, screens[0]!], published, inputs));
  assert.throws(() => stateScreens(screens.slice(1), published, inputs));
});
test("a state archive cannot substitute a different screen or a static fallback", () => {
  const screen = screens[0]!;
  const model = {
    screens: [screen],
    diagnostics: [{ code: "browserless-execution", message: screen.id + ": executed" }],
  };
  verifyStateScreen(screen, model);
  assert.throws(() => verifyStateScreen(screen, { ...model, screens }));
  assert.throws(() =>
    verifyStateScreen(screen, { ...model, screens: [{ ...screen, route: "/wrong" }] }),
  );
  assert.throws(() => verifyStateScreen(screen, { ...model, diagnostics: [] }));
});

import { createHash } from "node:crypto";
import { verifyStateBytes } from "./lib/pagesStateModels.ts";
test("swapping two payloads for the same screen fails integrity verification", () => {
  const screen = { ...screens[0]!, location: { file: "App.tsx" } };
  const bytes = Buffer.from(JSON.stringify({ screens: [screen], state: "empty" }));
  const swapped = Buffer.from(JSON.stringify({ screens: [screen], state: "error" }));
  assert.throws(
    () => verifyStateBytes(screen, swapped, createHash("sha256").update(bytes).digest("hex")),
    /digest mismatch/,
  );
});
