// Reuse the generated models. Restore the previous declaration or remove
// the pair completely without changing any glyphs, fonts or other styles.
import fs from "node:fs";
import { join } from "node:path";
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
const [source, out] = process.argv.slice(2);
const inset = (p) => p === "textDecorationInsetStart" || p === "textDecorationInsetEnd";
fs.mkdirSync(out);
const index = {};
function write(model) {
  const json = JSON.stringify(model);
  const file = createHash("sha256").update(json).digest("hex") + ".json";
  fs.writeFileSync(join(out, file), json);
  return file;
}
const length = (value) => ({ kind: "length", value, unit: "px" });
for (const file of fs.readdirSync(source).sort()) {
  const match = /^style\.(textDecorationInset(Start|End))--(.+)\.json$/.exec(file);
  if (!match) continue;
  const [, property, side, form] = match;
  if (form === "unresolved") continue; // Labelled placeholders have no drawable winner.
  const model = JSON.parse(fs.readFileSync(join(source, file)));
  const root = model.components[0].root,
    target = root.children[0];
  const winning = target.style.pop();
  assert.equal(winning.property, property);
  assert.equal(target.style.at(-1).property, property);
  if (form === "auto")
    target.style = target.style.filter((d) => !inset(d.property) || d.property === property);
  const contrast = write(model);
  target.style = target.style.filter((d) => !inset(d.property));
  const omitted = write(model);
  const declare = (value, name = property) => ({ ...winning, property: name, value });
  function variant(...declarations) {
    const original = target.style;
    target.style = [...original, ...declarations];
    const name = write(model);
    target.style = original;
    return name;
  }
  const reset = variant(declare(length(0)));
  const controls = {};
  if (form === "length@px") {
    controls.negative = variant(declare(length(-6)));
    controls.rtl = variant(
      declare({ kind: "keyword", value: "rtl" }, "writingDirection"),
      declare(length(16)),
    );
    controls.rtlBase = variant(declare({ kind: "keyword", value: "rtl" }, "writingDirection"));
  }
  if (form === "clamp") {
    for (const [label, args] of [
      ["low", [24, 7, 37]],
      ["middle", [6, 24, 35]],
      ["high", [9, 32, 24]],
      ["wrong", [9, 16, 24]],
    ]) {
      const [min, preferred, max] = args.map((value) => ({ unit: "px", value }));
      controls[label] = variant(declare({ kind: "clamp", min, preferred, max }));
    }
  }
  index[file] = { side, form, contrast, omitted, reset, controls };
}
fs.writeFileSync(join(out, "manifest.json"), JSON.stringify(index, null, 2) + "\n");
console.log("inset model count", Object.keys(index).length);
assert.equal(Object.keys(index).length, 74);
