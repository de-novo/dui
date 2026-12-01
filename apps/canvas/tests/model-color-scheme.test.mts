import assert from "node:assert/strict";
import { test } from "node:test";
import { resolveModelColorScheme, type Model } from "../src/features/model/modelDocument.ts";

const model = (colorScheme?: "light" | "dark") =>
  ({
    schemaVersion: 1,
    components: [],
    ...(colorScheme ? { documentStyle: { colorScheme } } : {}),
  }) as Model;

test("source-model cards use explicit, proven, then unresolved light scheme", () => {
  assert.deepEqual(resolveModelColorScheme(model("dark"), "light"), {
    colorScheme: "light",
    unproven: false,
  });
  assert.deepEqual(resolveModelColorScheme(model("dark")), {
    colorScheme: "dark",
    unproven: false,
  });
  assert.deepEqual(resolveModelColorScheme(model()), {
    colorScheme: "light",
    unproven: true,
  });
});
