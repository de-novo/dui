import assert from "node:assert/strict";
import type { ModelScreen } from "./pagesModel.ts";

type Inputs = { defaultState: string; states: Record<string, { slots?: Record<string, unknown> }> };

// Only names and slot assignments already declared in the public archive may
// select a variant. Execution inputs stay in the private run directory.
export function stateScreens(screens: ModelScreen[], published: Inputs, inputs: Inputs) {
  assert.equal(inputs.defaultState, published.defaultState);
  return Object.entries(published.states).flatMap(([state, values]) => {
    if (state === published.defaultState) return [];
    assert(Object.hasOwn(inputs.states, state), "Missing private execution state");
    assert.deepEqual(inputs.states[state]?.slots, values.slots, "State slot mismatch");
    const slots = Object.keys(values.slots ?? {});
    const owners = screens.filter(
      (s) => slots.length && slots.every((slot) => slot.startsWith(s.component + ".")),
    );
    assert.equal(owners.length, 1, "Missing or ambiguous state owner");
    return [{ state, screen: owners[0]! }];
  });
}

export function verifyStateScreen(
  screen: ModelScreen,
  model: { screens: ModelScreen[]; diagnostics?: { code: string; message: string }[] },
) {
  assert.equal(model.screens.length, 1);
  const [actual] = model.screens;
  assert.deepEqual(
    [actual?.id, actual?.component, actual?.route],
    [screen.id, screen.component, screen.route],
  );
  const proof = model.diagnostics?.filter(
    (d) =>
      d.message === screen.id + ": executed" || d.message === screen.id + ": executed, unverified",
  );
  assert(
    proof?.length === 1 && !model.diagnostics?.some((d) => d.code === "execution-failed"),
    "Missing state execution",
  );
}

import { createHash } from "node:crypto";
import { requireExecutedScreens } from "./pagesExecutionEvidence.ts";

export function verifyStateBytes(
  screen: Parameters<typeof requireExecutedScreens>[0][number],
  bytes: Buffer,
  sha256: string,
) {
  assert.equal(
    createHash("sha256").update(bytes).digest("hex"),
    sha256,
    "State payload digest mismatch",
  );
  requireExecutedScreens([screen], JSON.parse(bytes.toString("utf8")), screen.id);
}
