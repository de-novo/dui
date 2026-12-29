import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { test } from "node:test";

import { cellForm, cellUses, hostFindings, rewrittenModel, sameLength, sameValueTries, triedPictures, valueWords, withoutCell, writeHostProofs } from "./platform-proofs.mjs";

const declare = (property, value) => ({ property, value });
const model = {
  style: [declare("width", { kind: "length", value: 4, unit: "dp" })],
  children: [{ style: [declare("truncationPosition", { kind: "keyword", value: "middle" }), declare("opacity", { kind: "number", value: 1 })] }],
};

test("a model value is named as its cell names it", () => {
  assert.deepEqual(
    [{ kind: "length", unit: "dp" }, { kind: "keyword", value: "middle" }, { kind: "color" }, { kind: "lengthExpression" }].map(cellForm),
    ["length:dp", "middle", "color", undefined],
  );
  assert.deepEqual([...cellUses(model)].sort(), ["style.opacity=number", "style.truncationPosition=middle", "style.width=length:dp"]);
});

test("a model without a cell keeps every other declaration", () => {
  const without = withoutCell(model, "style.truncationPosition=middle");
  assert.deepEqual([...cellUses(without)].sort(), ["style.opacity=number", "style.width=length:dp"]);
  assert.equal(model.children[0].style.length, 2);
});

test("every case is drawn again before a second scene of one, the case that declares the value first", () => {
  const cell = "style.truncationPosition=middle";
  const picture = (name, own) => ({ name, case: name, own: new Set(own ? [cell] : []), uses: new Set([cell]) });
  const tried = triedPictures([picture("a"), picture("c", true), picture("b"), { ...picture("a2"), case: "a" }], [cell, "style.unused=x"]);
  assert.deepEqual(tried.get(cell).map(({ name }) => name), ["c", "a", "b", "a2"]);
  assert.equal(tried.has("style.unused=x"), false);
});

test("a host proves a cell only where the value changes an equal picture", () => {
  const uses = (...cells) => ({ uses: new Set(cells) });
  const findings = hostFindings({
    wanted: ["style.a=x", "style.b=x", "style.c=x", "style.d=x"],
    equal: [uses("style.a=x", "style.b=x")],
    unequal: [{ name: "near-one", ...uses("style.c=x") }],
    shown: new Map([["style.a=x", { shown: "one (light)" }], ["style.b=x", { unseen: "one (light)" }]]),
  });
  assert.deepEqual(findings, {
    "style.a=x": "shown in one (light)",
    "style.b=x": "no visible effect in one (light)",
    "style.c=x": "used only where the pictures are not equal: near-one",
  });
});

const screen = { width: 200, height: 100 };
const length = (value, unit) => ({ kind: "length", value, unit });

test("a length is written in another unit only where its meaning there is known", () => {
  const context = { fontSize: 8, rootFontSize: 16, screen };
  const same = (form) => sameLength(length(4, "px"), form, context);
  assert.deepEqual(["length:rem", "length:em", "length:pt", "length:vw", "length:vh", "length:vmax", "length:dp"].map(same), [
    length(0.25, "rem"), length(0.5, "em"), length(3, "pt"), length(2, "vw"), length(4, "vh"), length(2, "vmax"), length(4, "dp"),
  ]);
  assert.deepEqual(same("clamp"), { kind: "clamp", min: { value: 4, unit: "px" }, preferred: { value: 4, unit: "px" }, max: { value: 4, unit: "px" } });
  assert.equal(same("length:ch"), undefined);
  assert.equal(sameLength(length(4, "percent"), "length:px", context), undefined);
});

const host = (root) => ({ documentStyle: { rootFontSize: { value: 10, unit: "px" } }, components: [{ location: {}, root }] });
const caret = (value) => [declare("caretWidth", value)];

test("a proven value is written as em by the font size its element has", () => {
  const model = host({ style: [declare("fontSize", length(20, "px"))], children: [{ style: caret(length(5, "px")) }] });
  const { model: rewritten, original } = rewrittenModel(model, "style.caretWidth=length:px", "length:em", screen);
  assert.deepEqual(rewritten.components[0].root.children[0].style, caret(length(0.25, "em")));
  assert.deepEqual(original, length(5, "px"));
  assert.equal(valueWords(original), "5 px");
});

test("an inherited value moves to the parent, and a token resolves to it", () => {
  const model = host({ children: [{ style: caret(length(5, "px")) }] });
  const inherited = rewrittenModel(model, "style.caretWidth=length:px", "inherit", screen).model.components[0].root;
  assert.deepEqual([inherited.style, inherited.children[0].style], [caret(length(5, "px")), caret({ kind: "keyword", value: "inherit" })]);
  const token = rewrittenModel(model, "style.caretWidth=length:px", "token", screen).model;
  assert.equal(token.components[0].root.children[0].style[0].value.kind, "token");
  assert.deepEqual(token.tokens.map(({ value }) => value), [length(5, "px")]);
  assert.equal(rewrittenModel(host({ style: caret(length(5, "px")) }), "style.caretWidth=length:px", "inherit", screen), undefined);
});

test("the other forms of a proven property are tried, and nothing else", () => {
  const tries = sameValueTries(new Map([["style.caretWidth=length:px", { name: "field (light)" }]]), [
    "style.caretWidth=length:px", "style.caretWidth=length:rem", "style.caretWidth=clamp", "style.caretWidth=token", "style.caretWidth=inherit", "style.caretWidthStep=length:px", "style.caretWidth=auto",
  ]);
  assert.deepEqual(tries.map(({ cell }) => cell), ["style.caretWidth=length:rem", "style.caretWidth=clamp", "style.caretWidth=token", "style.caretWidth=inherit"]);
});

test("updating one host preserves required comparisons and other hosts", (t) => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "dui-hosts-"));
  t.after(() => fs.rmSync(dir, { recursive: true, force: true }));
  const file = path.join(dir, "platform-verdicts.json");
  const key = "android style.scrollEdgeLine=start end";
  const series = { [key]: { narrow: "equal", wide: "near" } };
  const cells = { [key]: "shown in narrow" };
  fs.writeFileSync(file, JSON.stringify({ hosts: { android: { host: "android" } }, cells, series }));
  writeHostProofs("gtk", { host: "gtk" }, { "style.a=x": "shown in example" }, file);
  const result = JSON.parse(fs.readFileSync(file));
  assert.deepEqual(result.series, series);
  assert.equal(result.cells[key], cells[key]);
  assert.equal(result.cells["gtk style.a=x"], "shown in example");
});
