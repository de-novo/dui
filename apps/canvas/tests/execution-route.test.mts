import assert from "node:assert/strict";
import test from "node:test";
import { executionRouteForScreen } from "../src/features/model/executionRoute.ts";

test("route indexes scope IDs to a component and never guess between duplicate IDs", () => {
  const screen = { id: "same", path: "/other", component: "A" };
  const row = { ...screen, name: "Page", route: "/one" };
  const other = { ...row, component: "B", route: "/other" };
  const model = { screens: [row, other] };
  assert.equal(executionRouteForScreen(model, screen), "/one");
  const ambiguous = { screens: [...model.screens, { ...row, route: "/two" }, row] };
  assert.equal(executionRouteForScreen(ambiguous, screen), undefined);
  assert.equal(executionRouteForScreen(ambiguous, { ...screen, path: "/two" }), "/two");
  assert.equal(
    executionRouteForScreen({ screens: [{ ...row, route: "/updated" }] }, screen),
    "/updated",
  );
  assert.equal(executionRouteForScreen(model, screen), "/one");
});
