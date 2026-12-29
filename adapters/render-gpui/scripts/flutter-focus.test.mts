import assert from "node:assert/strict";
import fs from "node:fs";
import { join } from "node:path";
import { test } from "node:test";
import { cases, inputs } from "./flutter-focus/controls.mts";
import { amounts } from "./flutter-focus/redraw.mts";
import { drop, variants } from "./flutter-focus/variants.mts";
import { archive, findings, host, verifyInputs, type Score } from "./flutter-focus/ledger.mts";
import { different, exact, type Measurement } from "./flutter-focus/measure.mts";
import { read, sizes } from "./metric-lengths/flutter.mts";
import { readPng } from "./png.mjs";
import { readProofs } from "./platform-proofs.mjs";

const direct: Measurement[] = read(join(archive, "direct.json"));
const previous = join(archive, "../flutter-metric-lengths");

test("SDK, model and earlier omissions retain their individual results", () => {
  verifyInputs(archive);
  assert.equal(direct.length, 24);
  for (const [w, h] of sizes)
    for (const scale of [1, 2])
      for (const group of cases) {
        const [property, given, off, other] = group;
        const row = direct.find(
          (r) =>
            r.width === w &&
            r.height === h &&
            r.scale === scale &&
            r.given === given &&
            r.property === property,
        );
        assert.ok(row);
        const size = w + "x" + h;
        const dir = join(archive, size);
        const dui = join(dir, "dui", given + "-" + property);
        const file = (path: string, name: string) => join(path, name + "-" + scale + ".png");
        const sdk = (name: string) => file(join(dir, "controls"), name);
        const gap = (name: string, key: string) =>
          different(readPng(sdk(name)), readPng(file(dui, key)));
        assert.deepEqual(gap(given, "direct"), row.direct);
        assert.deepEqual(gap(other, "changed"), row.change);
        assert.deepEqual(gap(off, "omitted"), row.omission);
        assert.equal(exact(row), property === "lensFocusOffsetX" || property === "caretHeight");
        if (given === "caret" || given === "left") {
          const old = join(previous, size);
          for (const name of [given, off, other])
            assert.deepEqual(
              fs.readFileSync(sdk(name)),
              fs.readFileSync(file(join(old, "controls"), name)),
            );
          assert.deepEqual(
            fs.readFileSync(file(dui, "omitted")),
            fs.readFileSync(file(join(old, "dui"), "omitted-" + property)),
          );
        }
      }
});

test("only a one-line default and one unconditional height override can be separated", () => {
  const group = cases[4];
  const { direct: tree, omitted } = inputs(join(archive, "390x844/controls"), group);
  const report = {
    boxes: [{ id: "case", x: 0, y: 0, width: 390, height: 844 }],
    texts: [],
    fontUnits: read(join(previous, "font-units.json")),
    open: [],
    unresolved: [],
    unrenderable: [],
  };
  const replay = () => variants(group, tree, omitted, report, { width: 390, height: 844 });
  const rows = replay();
  assert.equal(rows.length, 9);
  for (const { form, doc } of rows) {
    assert.notEqual(form, "length:lh");
    assert.deepEqual(drop(doc, "caretHeight", form).components[0].root, omitted);
  }
  const writes = tree.children[0].style.filter((d) => d.property === "caretHeight");
  writes[1].when = { state: "focused" };
  assert.throws(replay);
  delete writes[1].when;
  writes[0].value.value = 2;
  assert.throws(replay);
  writes[0].value.value = 1;
  tree.children[0].style.push(writes[1]);
  assert.throws(replay);
});

test("no credit survives a missing scale, duplicate, altered amount or failure", () => {
  const rows: Score[] = read(join(archive, "scores.json"));
  const cells = findings(direct, rows);
  assert.equal(Object.keys(cells).length, 44);
  assert.equal(Object.keys(cells).filter((c) => cells[c].startsWith("shown in ")).length, 1);
  assert.throws(() => findings(direct, rows.slice(1)));
  assert.throws(
    () =>
      findings(
        direct,
        rows.filter((r) => r.scale === 1),
      ),
    /incomplete/,
  );
  assert.throws(
    () => findings(direct, [{ ...rows[0], width: 391 }, ...rows.slice(1)]),
    /unexpected/,
  );
  for (const bad of [
    direct.slice(1),
    [...direct, direct[0]],
    direct.filter((r) => r.scale === 2),
    [{ ...direct[0], width: 391 }, ...direct.slice(1)],
  ])
    assert.throws(() => findings(bad, rows), /missing or duplicate direct control/);
  assert.throws(() => findings(direct, [...rows, rows[0]]));
  const stale = structuredClone(rows);
  stale[0].other = stale[0].amount;
  assert.throws(() => findings(direct, stale));
  const broken = structuredClone(direct);
  broken[0].omission.count = 1;
  assert.throws(() => findings(broken, rows));
  broken[0].omission.count = 0;
  broken[0].hostChange = 8;
  assert.throws(() => findings(broken, rows));
  const ledger = readProofs().cells;
  for (const [cell, finding] of Object.entries(cells))
    assert.equal(ledger[host + " " + cell], finding);
  assert.equal(Object.keys(ledger).filter((k) => k.startsWith(host + " ")).length, 44);
  assert.match(ledger["flutter-styles style.lensFocusOffsetX=length:dp"], /^no visible effect/);
});

test("live scores preserve exactly the fields stored in the archive", () => {
  const scores: Score[] = read(join(archive, "scores.json"));
  for (const { form, basis, amount, other } of scores) {
    const live = amounts({ form, basis, value: amount }, { form, basis, value: other });
    assert.deepEqual(live, JSON.parse(JSON.stringify(live)));
  }
  assert.throws(() =>
    amounts({ form: "length:ch", basis: 8, value: 2 }, { form: "length:ch", basis: 8 }),
  );
});
