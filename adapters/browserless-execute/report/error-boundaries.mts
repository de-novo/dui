// A caught exception can replace a subtree even when the page still draws. React keeps the
// boundary instance on the owner chain of its mounted output. Match by identity only: an
// unrelated console.error (even with the same text) says nothing about that output.
import { types } from "node:util";
import { caughtErrors, type ErrorEvidence } from "../host/errors.mjs";
import { window } from "../host/sandbox.mjs";

function object(value: unknown): value is object {
  return (
    value !== null &&
    (typeof value === "object" || typeof value === "function") &&
    !types.isProxy(value)
  );
}

// Reading the report must not call the page's getters.
function field(value: unknown, key: string): unknown {
  return object(value) ? Object.getOwnPropertyDescriptor(value, key)?.value : undefined;
}

function boundaryState(fiber: object): object | undefined {
  const instance = field(fiber, "stateNode");
  if (!object(instance)) return;
  const state = field(instance, "state");
  if (!object(state)) return;
  if (
    typeof field(field(fiber, "type"), "getDerivedStateFromError") === "function" ||
    typeof field(instance, "componentDidCatch") === "function" ||
    typeof field(Object.getPrototypeOf(instance), "componentDidCatch") === "function"
  )
    return state;
  return;
}

export function boundaryErrors(): Set<ErrorEvidence> {
  const found = new Set<ErrorEvidence>();
  const visited = new Set<object>();
  for (const node of window.document.querySelectorAll("*")) {
    const key = Object.keys(node).find((name) => name.startsWith("__reactFiber$"));
    if (!key) continue;
    let fiber = field(node, key);
    while (object(fiber) && !visited.has(fiber)) {
      visited.add(fiber);
      const state = boundaryState(fiber);
      if (state) {
        for (const name of Object.keys(state)) {
          const value = field(state, name);
          const record = object(value) && caughtErrors.get(value);
          if (record) found.add(record);
        }
      }
      fiber = field(fiber, "return");
    }
  }
  return found;
}
