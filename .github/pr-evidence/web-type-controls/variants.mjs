// Counterfactuals start from the exact models drawn by the ordinary comparison.
import fs from "node:fs";
import { join } from "node:path";
import { createHash } from "node:crypto";
import assert from "node:assert/strict";
const [source, out] = process.argv.slice(2);
const caps = "fontVariantCaps",
  synth = "fontSynthesisSmallCaps";
const read = (name) => JSON.parse(fs.readFileSync(join(source, name)));
fs.mkdirSync(out);
const keyword = (value) => ({ kind: "keyword", value });
function save(model) {
  const bytes = JSON.stringify(model);
  const file = createHash("sha256").update(bytes).digest("hex") + ".json";
  fs.writeFileSync(join(out, file), bytes);
  return file;
}
const manifest = { cells: {}, cases: {} };
for (const name of fs.readdirSync(source).sort()) {
  const parts =
    /^style\.(fontVariantCaps|fontPalette|fontSynthesis(?:SmallCaps|Style|Weight))--(.+)\.json$/.exec(
      name,
    );
  if (!parts || parts[2] === "unresolved") continue;
  const property = parts[1],
    model = read(name),
    target = model.components[0].root.children[0];
  const winning = target.style.pop();
  assert.equal(winning.property, property);
  const previous = target.style.at(-1);
  assert.equal(previous.property, property);
  const removed = save(model);
  const other =
    property === caps && ["all-small-caps", "unicase"].includes(parts[2])
      ? "small-caps"
      : previous.value.value;
  target.style.push({ ...winning, value: keyword(other) });
  const wrong = save(model);
  target.style = target.style.filter((d) => d.property !== property);
  const absent = save(model);
  manifest.cells[name] = { removed, wrong, absent };
}
assert.equal(Object.keys(manifest.cells).length, 23);
// The same request on an installed font has no prepared face. Its existing
// limitation must remain visible even when the glyphs happen to agree.
const installed = read("style.fontPalette--dark.json");
delete installed.documentStyle;
const family = installed.components[0].root.children[0].style.find(
  (d) => d.property === "fontFamily",
);
family.value = keyword("Arial");
manifest.installed = save(installed);

// The palette file contains printable ASCII only. Exercise the real font
// stack, including a missing scalar and a mark kept in the preceding run.
manifest.fallbacks = {};
for (const [id, text, stack = "DuiCellPalette, Arial"] of [
  ["prepared", "AB"],
  ["installed-only", "Ω", "Arial"],
  ["mixed", "AΩB"],
  ["other-installed", "AΩB", "DuiCellPalette, Menlo"],
  ["unassigned", "A\u0378B"],
  ["acute", "A\u0301B"],
  ["selector", "A\ufe0fB"],
  ["combined", "A\u0301Ω\u0378B"],
]) {
  const model = read("style.fontPalette--dark.json");
  const target = model.components[0].root.children[0];
  target.children[0].parts[0].value = text;
  target.style.find((d) => d.property === "fontFamily").value = keyword(stack);
  const dark = save(model);
  target.style.at(-1).value = keyword("light");
  manifest.fallbacks[id] = { text, dark, light: save(model) };
}

const seeds = {
  Caps: read("style.fontVariantCaps--small-caps.json"),
  Boxes: read("style.fontSynthesisSmallCaps--auto.json"),
};
function add(id, face, text, word, mode = "auto", tags = [], wrap = false) {
  const model = structuredClone(seeds[face]),
    target = model.components[0].root.children[0];
  const decl = target.style.at(-1);
  target.children[0].parts[0].value = text;
  target.style = target.style.filter((d) => ![caps, synth].includes(d.property));
  const set = (property, value) => target.style.push({ ...decl, property, value });
  if (wrap) set("width", { kind: "length", value: 104, unit: "px" });
  if (word) set(caps, keyword(word));
  set(synth, keyword(mode));
  if (tags.length)
    set("fontFeatures", {
      kind: "fontFeatures",
      settings: tags.map((t) => ({ tag: t.replace("-", ""), value: t.startsWith("-") ? 0 : 1 })),
    });
  manifest.cases[id] = save(model);
}
for (const family of ["Caps", "Boxes"]) {
  const prefix = family + "/";
  for (const mode of ["auto", "none"]) {
    for (const [word, tags] of Object.entries({
      normal: [],
      "small-caps": ["smcp"],
      "all-small-caps": ["c2sc", "smcp"],
      "petite-caps": ["pcap"],
      "all-petite-caps": ["c2pc", "pcap"],
      unicase: ["unic"],
      "titling-caps": ["titl"],
    })) {
      const id = prefix + mode + "/" + word;
      add(id, family, "Ab Z", word, mode);
      if (tags.length) add(id + "/features", family, "Ab Z", word, mode, tags);
    }
  }
  add(prefix + "feature-only", family, "Ab Z", null, "auto", ["smcp"]);
  add(prefix + "feature-off", family, "Ab Z", "small-caps", "auto", ["-smcp"]);
  for (const [label, word] of Object.entries({
    upper: "ABC",
    lower: "plain",
    accent: "e\u0301d Zo",
    wrap: "Ab cD Ef",
  })) {
    for (const variant of ["normal", "small-caps", "all-small-caps", "unicase"])
      add(prefix + label + "/" + variant, family, word, variant, "auto", [], label === "wrap");
  }
}
fs.writeFileSync(join(out, "manifest.json"), JSON.stringify(manifest, null, 2) + "\n");
console.log(
  "candidate cells",
  Object.keys(manifest.cells).length,
  "interaction cases",
  Object.keys(manifest.cases).length,
);
