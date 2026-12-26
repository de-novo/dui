import assert from "node:assert/strict";
import fs from "node:fs";
import { join } from "node:path";
import { sizes } from "../android-lengths/controls.mts";
import { draw, image, report } from "../android-lengths/draw.mts";
import { field, type Doc } from "../android-lengths/model.mts";
import { different } from "../flutter-focus/measure.mts";
import { ready } from "../metric-lengths/proof.mts";
import { cases } from "./controls.mts";
import { documentOf, remove } from "./model.mts";
const dir = process.argv[2];
const rows = [];
for (const [w, h] of sizes)
  for (const z of [1, 2]) {
    const key = w + "x" + h + "/" + z,
      sdk = join(dir, "sdk", key),
      out = join(dir, "dui", key);
    const docs = new Map<string, Doc>();
    for (const c of cases) {
      const doc = documentOf(c, w, h, z);
      docs.set(c.name, doc);
      if (c.phase === "one" || c.phase === "two") {
        const off = remove(doc, c.property);
        docs.set(c.name + "_removed", off);
        const auto = structuredClone(off);
        const owner = field(auto.components[0].root);
        const original = field(doc.components[0].root).style.findLast(
          (d) => d.property === c.property,
        );
        assert.equal(original?.property, c.property);
        assert.ok(original);
        owner.style.push({ ...original, value: { kind: "keyword", value: "auto" } });
        docs.set(c.name + "_auto", auto);
      }
    }
    await draw(out, w, h, z, docs);
    for (const c of cases) {
      const ref = image(sdk, c.name),
        actual = image(out, c.name),
        omitted = c.kind + "_omitted";
      assert.deepEqual([ref.width, ref.height], [w * z, h * z]);
      const measure = (name: string) => {
        const row = report(out, name);
        const issues = [...row.open, ...row.unresolved, ...row.unrenderable];
        if (!issues.length) ready(row);
        return { pixels: different(image(out, name), image(sdk, omitted)).count, issues };
      };
      const direct = different(actual, ref).count;
      const sdkEffect = different(ref, image(sdk, omitted)).count;
      const modelEffect = different(actual, image(out, omitted)).count;
      const other = c.kind + "_" + (c.phase === "one" ? "two" : "one");
      const alternate = different(ref, image(sdk, other)).count;
      const controls = docs.has(c.name + "_removed")
        ? { removed: measure(c.name + "_removed"), auto: measure(c.name + "_auto") }
        : undefined;
      rows.push({
        key,
        ...c,
        direct,
        sdkEffect,
        modelEffect,
        alternate,
        issues: measure(c.name).issues,
        ...controls,
      });
    }
    fs.writeFileSync(join(dir, "results.json"), JSON.stringify(rows, null, 2) + "\n");
    console.log(key, rows.length);
  }
