import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { join } from "node:path";
import { repoRoot } from "./chrome-models.mjs";
import { read, sizes } from "./metric-lengths/flutter.mts";
import { controls } from "./flutter-caret/material.mts";
import { scores, amounts, states } from "./flutter-caret/scores.mts";
import { readPng } from "./png.mjs";
import { different } from "./flutter-focus/measure.mts";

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

const archive = join(repoRoot, ".github/pr-evidence/flutter-caret");
test("only authored focused widths change and the empty controls match every SDK pixel", () => {
  const results: ReturnType<typeof scores> = read(join(archive, "material.json"));
  assert.equal(results.length, 48);
  for (const [w, h] of sizes) {
    const dir = join(archive, w + "x" + h);
    const previous = readPng(join(dir, "before.png")),
      next = readPng(join(dir, "after.png")),
      sdk = readPng(join(dir, "sdk.png"));
    assert.deepEqual([next.width, next.height], [w, h]);
    assert.equal(different(next, sdk).count, 0);
    assert.equal(different(previous, next).count, 192);
    for (const z of [1, 2])
      for (const state of states)
        for (const amount of amounts) {
          const rows = results.filter(
            (r) => r.w === w && r.h === h && r.z === z && r.state === state && r.amount === amount,
          );
          assert.equal(rows.length, 1);
          const [row] = rows;
          const active = state === "empty" || state === "filled";
          const change = active && amount !== "default" ? (Number(amount) - 2) * 24 * z * z : 0;
          assert.equal(row.changed, change);
          if (change) assert.ok(row.result.count < row.initial.count);
          else assert.deepEqual(row.initial, row.result);
          if (state === "empty") assert.equal(row.result.count, 0);
        }
  }
});

test("an explicit bar height follows the target device row while rounded edges stay open", () => {
  for (const [w, h] of sizes) {
    const dir = join(archive, w + "x" + h);
    const before = readPng(join(dir, "row-before.png")),
      after = readPng(join(dir, "row-after.png")),
      sdk = readPng(join(dir, "row-sdk.png"));
    assert.deepEqual([after.width, after.height], [w, h]);
    assert.equal(different(before, sdk).count, 14);
    assert.equal(different(after, sdk).count, 0);
  }
  const rows = readFileSync(join(archive, "editable.tsv"), "utf8")
    .trim()
    .split("\n")
    .slice(1)
    .map((row) => row.split("\t"));
  assert.equal(rows.length, 264);
  for (const [w, h] of sizes)
    for (const z of [1, 2]) {
      const find = (name: string) => {
        const matches = rows.filter(
          ([width, height, scale, id]) =>
            Number(width) === w && Number(height) === h && Number(scale) === z && id === name,
        );
        assert.equal(matches.length, 1);
        return matches[0];
      };
      assert.equal(find("23-square")[7], z === 1 ? "0,9,7,13" : "0,8.5,7,13");
      for (const size of [23, 32]) {
        assert.equal(Number(find(size + "-square")[9]), 0);
        for (const kind of ["round", "smaller"]) assert.ok(Number(find(size + "-" + kind)[9]) > 0);
      }
    }
});
