import assert from "node:assert/strict";
import { test } from "node:test";
import { resolveModelColorScheme, type Model } from "../src/features/model/modelDocument.ts";

const source = (rootStyle: unknown[] = [], colorScheme?: "light" | "dark") =>
  ({
    schemaVersion: 1,
    components: [],
    documentStyle: {
      ...(rootStyle.length ? { root: { style: rootStyle } } : {}),
      ...(colorScheme ? { colorScheme } : {}),
    },
  }) as Model;

const declaration = (value: unknown, when?: unknown) => ({
  property: "colorScheme",
  value,
  ...(when ? { when } : {}),
  from: { syntax: "stylesheet", text: "color-scheme" },
});
const keyword = (value: string) => ({ kind: "keyword", value });
const environment = { width: 390, height: 844, initialFontSize: 16 };

test("source-model cards use explicit, expanded-proven, then unresolved light scheme", () => {
  assert.deepEqual(resolveModelColorScheme(source([], "dark"), "light", environment), {
    colorScheme: "light",
    unproven: false,
  });
  assert.deepEqual(resolveModelColorScheme(source([], "dark"), undefined, environment), {
    colorScheme: "dark",
    unproven: false,
  });
  assert.deepEqual(resolveModelColorScheme(source(), undefined, environment), {
    colorScheme: "light",
    unproven: true,
  });
});

test("a source model whose documentStyle root proves dark renders dark cards", () => {
  const model = source([declaration(keyword("dark"))]);
  assert.deepEqual(resolveModelColorScheme(model, undefined, environment), {
    colorScheme: "dark",
    unproven: false,
  });
});

test("an unproven source model renders light with the unresolved marker", () => {
  const model = source([
    declaration({
      kind: "unresolved",
      text: "color-scheme:dark;",
      reason: "Cannot prove the effective document style from built CSS",
      refinement: keyword("light"),
    }),
  ]);
  assert.deepEqual(resolveModelColorScheme(model, undefined, environment), {
    colorScheme: "light",
    unproven: true,
  });
});

test("theme-dependent, normal, and unresolved winners do not prove a document scheme", () => {
  const themed = source([declaration(keyword("dark"), { colorScheme: "dark" })]);
  assert.deepEqual(resolveModelColorScheme(themed, undefined, environment), {
    colorScheme: "light",
    unproven: true,
  });
  for (const winner of [
    keyword("normal"),
    { kind: "unresolved", text: "color-scheme", reason: "unproven" },
  ]) {
    const blocked = source([declaration(keyword("dark")), declaration(winner)]);
    assert.deepEqual(resolveModelColorScheme(blocked, undefined, environment), {
      colorScheme: "light",
      unproven: true,
    });
  }
});

test("token resolutions and viewport conditions follow the host proof rule", () => {
  const token = source([
    declaration({ kind: "token", token: "scheme", resolved: keyword("dark") }),
  ]);
  assert.deepEqual(resolveModelColorScheme(token, undefined, environment), {
    colorScheme: "dark",
    unproven: false,
  });

  const conditional = [
    declaration(keyword("dark")),
    declaration(keyword("light"), { maxWidth: { value: 600, unit: "px" } }),
  ];
  assert.deepEqual(resolveModelColorScheme(source(conditional), undefined, environment), {
    colorScheme: "light",
    unproven: false,
  });
  assert.deepEqual(
    resolveModelColorScheme(source(conditional), undefined, { ...environment, width: 800 }),
    {
      colorScheme: "dark",
      unproven: false,
    },
  );
});
