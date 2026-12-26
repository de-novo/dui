// Expected values and nested type tags recorded before migrating the constructors.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { convertElement } from "../../scripts/platforms/convert.mjs";
import { problemOf, typeOf } from "./inputs.mts";
import { resolveValues } from "./native-values.mjs";

function tags(value, path = []) {
  if (!value || typeof value !== "object") return [];
  const here = typeOf(value) || problemOf(value) ? [[path, typeOf(value), problemOf(value)]] : [];
  return here.concat(Object.entries(value).flatMap(([name, member]) => tags(member, [...path, name])));
}

test("SDK recipes preserve ordered fields, nested identities and diagnostics", () => {
  const file = new URL("../../crates/dui-native-map/tests/sdk_recipes.jsonl", import.meta.url);
  for (const line of readFileSync(file, "utf8").trim().split("\n")) {
    const [fact, expected] = JSON.parse(line);
    const [{ value, unit }] = resolveValues([fact]);
    assert.equal(JSON.stringify([value, unit, tags(value)]), JSON.stringify(expected), fact.value.api);
  }
});

const location = { file: "画面.swift", line: 17, column: 4, start: 1, end: 2 };
const from = { syntax: "inline", text: "色", location };
const tint = (value, environment) => ({ platform: "iOS", path: "UIKit.UILabel.textColor", from, value, environment });
const named = (api, args) => ({ api, args });
const arg = (value) => ({ value });

test("a dynamic color uses the selected argument and preserves source information on failure", () => {
  const value = named("UIKit.UIColor.init(dynamicProvider:)", {
    light: arg(named("UIKit.UIColor.red")),
    dark: arg(named("UIKit.UIColor.brown")),
  });
  const missing = convertElement([tint(value)]).unresolvedStyle[0];
  assert.deepEqual(missing.location, location);
  assert.match(missing.reason, /colorScheme/);
  const result = convertElement([tint(value, { colorScheme: "dark" })]);
  assert.equal(result.style[0].value.value, "#996633ff");
  assert.deepEqual(result.unresolvedStyle, []);
});

test("unknown and inherited color space names never select a converter", () => {
  for (const name of ["__proto__", "constructor", "toString", "色域", "a\0b"]) {
    const value = named("SwiftUICore.Color.init(_:white:opacity:)", { white: arg(0.5), colorSpace: arg(name) });
    const [issue] = convertElement([tint(value)]).unresolvedStyle;
    assert.deepEqual(issue.location, location);
    assert.match(issue.reason, /Unresolved arguments/);
  }
});

test("explicit stops keep their order and color origins even at repeated offsets", () => {
  const stops = [0.8, 0.1, 0.8].map((location) =>
    named("SwiftUICore.Gradient.Stop.init(color:location:)", { location: arg(location), color: arg(named("UIKit.UIColor.red")) }));
  const gradient = named("SwiftUICore.Gradient.init(stops:)", { stops: arg(stops) });
  const [{ value }] = resolveValues([tint(gradient)]);
  assert.deepEqual(value.stops, [0.8, 0.1, 0.8]);
  assert.deepEqual(value.colors.map(typeOf), ["color", "color", "color"]);
  stops[1] = { ...stops[1].args };
  assert.match(problemOf(resolveValues([tint(gradient)])[0].value), /Unresolved arguments/);
});

test("unpaired surrogates in SDK keys or values do not abort a batch", () => {
  for (const key of ["\ud800", "bad\udc00key"]) {
    for (const value of [named(key), named("UIKit.UIColor.withAlphaComponent(_:)", { [key]: arg(1) })]) {
      const bad = tint(value);
      const good = tint(named("UIKit.UIColor.brown"));
      const [unreadable, color] = resolveValues([bad, good]);
      assert.equal(problemOf(unreadable.value), "Unreadable SDK value");
      assert.equal(typeOf(color.value), "color");
      const result = convertElement([bad, good]);
      assert.deepEqual(result.unresolvedStyle.map((issue) => issue.location), [location]);
      assert.equal(result.style.at(-1).value.value, "#996633ff");
    }
  }
});

test("an SDK prominence is one enum case and never the stringification of an object", () => {
  for (const step of [[named("UIKit.UIColor.Prominence.primary")], { toString: null }, 1n]) {
    const fact = tint(named("UIKit.UIColor.withProminence(_:)", {
      self: arg(named("UIKit.UIColor.red")), prominence: arg(step),
    }));
    const reason = problemOf(resolveValues([fact])[0].value);
    assert.match(reason, /Unresolved arguments|Unreadable SDK value/);
    const result = convertElement([fact]);
    assert.deepEqual(result.unresolvedStyle.map((issue) => [issue.location, issue.reason]), [[location, reason]]);
  }
});
