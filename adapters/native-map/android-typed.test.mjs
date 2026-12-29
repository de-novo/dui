import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { inputGroups } from "./inputs.mts";
import { call } from "./rust.mts";
import { convertNativeStyles } from "./style-facts.mts";

const source = new URL("../../crates/dui-native-map/tests/android_typed.jsonl", import.meta.url);
const cases = readFileSync(source, "utf8").trimEnd().split("\n").map((line) => JSON.parse(line));
const reader = { op: "declaration", action: "write" };

function controls(args) {
  return [args, { ...args, value: undefined }, { ...args, value: { unexpected: true } },
    { ...args, unit: "invalid" }, { ...args, value: null }];
}

test("declarations preserve absent, malformed, invalid-unit and explicit null outcomes", () => {
  for (const [kind, binding, args, expected] of cases) {
    for (const [index, input] of controls(args).entries()) {
      const observed = kind === "showDividers" ? { ...input, key: String(input.value) } : input;
      const request = args.options ? { android: observed } : observed;
      const reply = call({ reader, value: { ...binding, ...request } });
      const result = reply?.style?.value ?? (reply?.skip ? "skip" : reply === null ? "unknown" : reply);
      assert.deepEqual(result, expected[index], kind + " case " + index);
    }
  }
});

test("registered Android and Compose readers return the same typed values through WASM", () => {
  const registered = new Set(call({ kind: "$names" }));
  for (const [kind, , args, expected] of cases) {
    assert.ok(registered.has(kind), kind);
    for (const [index, input] of controls(args).entries()) {
      const { options, value, unit, seen, extra } = input;
      const actual = call({ kind, value, unit, seen, extra, ...options });
      // The scalar wire represents both no-write and unresolved as null.
      // The Rust register test separately requires their distinct variants.
      const wanted = typeof expected[index] === "string" ? null : expected[index];
      assert.deepEqual(actual, wanted, kind + " case " + index);
    }
  }
});

const sourceAt = (line) => ({
  syntax: "inline", text: "source", location: { file: "layout", line, column: 1, start: line, end: line + 1 },
});
const fact = (name, value, line, unit) => ({ platform: "Android", path: "R.attr." + name, value, from: sourceAt(line), unit });

test("group registration preserves source identity, partial shadows and rejection reasons", () => {
  for (const kind of ["androidShadow", "layerTransform", "viewTransform", "siblingEdges"])
    assert.equal(Object.hasOwn(inputGroups, kind), false, kind);
  const shadow = [fact("shadowColor", [1, 2, 3, 255], 1), fact("shadowDx", 1, 2, "px"),
    fact("shadowDy", 2, 3, "px"), fact("shadowRadius", 4, 4, "px")];
  const separate = convertNativeStyles(shadow);
  assert.equal(separate.length, 4);
  for (const [i, row] of separate.entries()) {
    assert.equal(row.unresolvedStyle.location, shadow[i].from.location);
    assert.match(row.unresolvedStyle.reason, /invalid native text shadow/);
  }
  const joined = sourceAt(20);
  const [complete] = convertNativeStyles(shadow, (sources) => {
    assert.deepEqual(sources, shadow.map((item) => item.from));
    return joined;
  });
  assert.equal(complete.style.from, joined);
  assert.equal(complete.style.value.layers[0].color, "#010203ff");
  const incomplete = convertNativeStyles(shadow.slice(0, 3), () => joined);
  assert.equal(incomplete.length, 3);
  assert.ok(incomplete.every((row) => row.unresolvedStyle));
});

test("a mapped null precedes brush conversion and unrelated siblings stay lazy", () => {
  const brush = { platform: "Compose", path: "androidx.compose.ui.graphics.vector.VectorPath.fill", from: sourceAt(12) };
  const [empty] = convertNativeStyles([{ ...brush, value: null }]);
  assert.deepEqual(empty.style.value, { kind: "keyword", value: "none" });
  const [ink] = convertNativeStyles([{ ...brush, value: [2, 3, 4, 255] }]);
  assert.deepEqual(ink.style.value, { kind: "color", value: "#020304ff" });
  assert.equal(ink.style.from, brush.from);
  const layers = [fact("rotation", 10, 2), fact("rotation", 30, 3)];
  const [rotation] = convertNativeStyles(layers);
  assert.equal(rotation.style.from, layers[1].from);
  assert.equal(rotation.style.value.operations[0].rotate.degrees, 30);
});
