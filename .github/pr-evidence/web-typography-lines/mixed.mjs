// Extend the 161 controls without replacing any of their samples.
import fs from "node:fs";
import { join } from "node:path";
const [source, target] = process.argv.slice(2);
const read = (name) => JSON.parse(fs.readFileSync(join(source, name)));
const { cases } = read("manifest.json");
fs.mkdirSync(target);
for (const face of ["Caps", "Boxes"]) {
  for (const [key, text] of Object.entries({
    decomposed: "ae\u0301 Zo",
    composed: "aé Zo",
    mixed: "aΩé e\u0301",
    upper: "ÉΩ Z",
    other: "o\u0308 Aü",
    plain: "abc Z",
  })) {
    for (const [variant, mode] of [
      ["normal", "auto"],
      ["small-caps", "auto"],
      ["all-small-caps", "auto"],
      ["small-caps", "none"],
    ]) {
      const model = read(cases[face + "/" + mode + "/" + variant]);
      model.components[0].root.children[0].children[0].parts[0].value = text;
      fs.writeFileSync(
        join(target, [face, key, variant, mode].join("-") + ".json"),
        JSON.stringify(model),
      );
    }
  }
}
