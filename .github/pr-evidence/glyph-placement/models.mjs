// Use four expanded models from the existing macOS truncation host as controls.
// The SDK probe supplies only facts. No renderer input comes from a picture.
import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";

const [root, out] = process.argv.slice(2);
const read = file => JSON.parse(fs.readFileSync(file, "utf8"));
const jobs = [];
for (const sample of read(out + "/sdk/facts.json")) {
  const { id, width, height, mode, scale, size, family, text, ascent, descent, baseline } = sample;
  const original = read(path.join(root, width + "-" + (mode === "short" ? "end" : mode) + ".json"));
  const variants = {
    default: [],
    gray: ["grayscale"],
    exact: [null, "subpixel"],
    both: ["grayscale", "subpixel"],
    hard: ["none"],
    sharp: ["none", "subpixel"],
    free: ["grayscale", "free"],
    metrics: [null, null, ascent],
    frame: [null, null, baseline],
    frameExact: ["grayscale", "subpixel", baseline],
    frameGray: ["grayscale", null, baseline],
    framePlaced: [null, "subpixel", baseline],
    frameFree: ["grayscale", "free", baseline],
    rawFree: ["grayscale", "free", ascent],
  };
  for (const [variant, [smooth, placement, top]] of Object.entries(variants)) {
    const doc = structuredClone(original);
    const node = doc.components[0].root.children[0].children[0].children[0];
    if (mode === "short") {
      node.children[0].parts[0].value = text;
      node.style = node.style.filter(x => x.property !== "truncationPosition");
      node.style.find(x => x.property === "inlineTruncation").value.value = "clip";
    }
    assert.equal(node.children[0].parts[0].value, text);
    assert.equal(node.style.find(x => x.property === "fontFamily").value.value, family);
    function set(property, value) {
      node.style.push({
        property,
        value: { kind: typeof value === "number" ? "number" : "keyword", value },
        from: { ...node.style[0].from, text: "separate measurement" },
      });
    }
    if (smooth) set("glyphSmoothing", smooth);
    if (placement) set("glyphPlacement", placement);
    if (top !== undefined) {
      set("fontAscentOverride", top / size);
      set("fontDescentOverride", descent / size);
      set("fontMetricsRounding", "none");
    }
    const file = id + "-" + variant;
    const model = out + "/models/" + file + ".json";
    fs.writeFileSync(model, JSON.stringify(doc));
    jobs.push([model, out + "/STAGE/" + file + ".png", width, height, scale, scale].join("\t"));
  }
}
for (const stage of ["before", "after"]) {
  fs.writeFileSync(out + "/" + stage + ".tsv", jobs.join("\n").replaceAll("/STAGE/", "/" + stage + "/") + "\n");
}
