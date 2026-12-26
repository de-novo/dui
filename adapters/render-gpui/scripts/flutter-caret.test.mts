import assert from "node:assert/strict";
import { test } from "node:test";
import { join } from "node:path";
import { repoRoot } from "./chrome-models.mjs";
import { read } from "./metric-lengths/flutter.mts";
import { controls } from "./flutter-caret/material.mts";

test("a literal TextField width reaches both the occupied and empty caret through the native adapter", () => {
  const look = read(join(repoRoot, "rules/controls/flutter.v1.json"));
  const widths: unknown[] = [];
  function visit(part: { name: string; style: { width?: unknown }; parts?: (typeof part)[] }) {
    if (part.name === "caret") widths.push(part.style.width);
    part.parts?.forEach(visit);
  }
  for (const value of ["", "Ada"]) {
    const [base, other, wide] = controls(
      [undefined, 6, 10].map((width) => ({
        type: "material.TextField",
        surface: [255, 255, 255, 255],
        arguments: {
          hasFocus: true,
          controller: {
            type: "widgets.TextEditingController",
            arguments: {
              text: value,
              selection: {
                type: "services.TextSelection",
                arguments: { baseOffset: value.length, extentOffset: value.length },
              },
            },
          },
        },
        facts: [
          { path: "material.TextField.cursorColor", value: [192, 64, 32, 255] },
          ...(width === undefined
            ? []
            : [{ path: "material.TextField.cursorWidth", value: width, unit: "dp" }]),
        ],
      })),
    );
    assert.notDeepEqual(base, other);
    assert.notDeepEqual(other, wide);
  }
  visit(look.controls["text-field"].root);
  assert.deepEqual(widths, [
    { author: "caretWidth", else: 2 },
    { author: "caretWidth", else: 2 },
  ]);
});
