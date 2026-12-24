import assert from "node:assert/strict";
import { test } from "node:test";

import { columnCell } from "./column-cells.mjs";
import { cellFindings, cellForm, cellUses, hostFindings, triedPictures, withoutCell } from "./platform-proofs.mjs";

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

test("the case that declares a value itself is drawn again first", () => {
  const cell = "style.truncationPosition=middle";
  const picture = (name, own) => ({ name, own: new Set(own ? [cell] : []), uses: new Set([cell]) });
  const tried = triedPictures([picture("a"), picture("c", true), picture("b")], [cell, "style.unused=x"]);
  assert.deepEqual(tried.get(cell).map(({ name }) => name), ["c", "a", "b"]);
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

const proofs = {
  hosts: { gtk: { source: "GTK 4", options: [] }, android: { source: "Android 17", options: [] } },
  cells: { "gtk style.a=x": "shown in label-overflow (light)", "android style.a=x": "no visible effect in badge (dark)", "android style.b=x": "no visible effect in badge (dark)" },
};
const notDrawable = (cell) => ({ cell, status: "unsupported", reason: "no-official-renderer-proof" });
const verdicts = { chrome: "Chrome 1", options: [], pictures: {} };

test("a value Chrome cannot draw is proven by the host picture that shows it", () => {
  assert.deepEqual(cellFindings(proofs, "style.a=x").map(({ host }) => host), ["android", "gtk"]);
  const row = columnCell("style.a=x", notDrawable("style.a=x"), verdicts, proofs);
  assert.equal(row.status, "supported");
  assert.equal(row.fixture, "rules/controls/measured/gtk.v1.json");
  assert.equal(row.check, "node adapters/render-gpui/scripts/compare-platform-pictures.mjs --host gtk --filter label-overflow");
});

test("a value no host picture shows says what the hosts found", () => {
  assert.match(columnCell("style.b=x", notDrawable("style.b=x"), verdicts, proofs).detail, /; android host: no visible effect in badge \(dark\)$/);
  assert.match(columnCell("style.c=x", notDrawable("style.c=x"), verdicts, proofs).detail, /; no host picture uses it$/);
});
