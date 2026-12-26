// Diagnostic model-only probes. No paint mode is selected from picture scores.
import fs from "node:fs";
import { join } from "node:path";
import { sizes } from "../android-lengths/controls.mts";
import { field, model, type Doc } from "../android-lengths/model.mts";
import { draw, image, report } from "../android-lengths/draw.mts";
import { different } from "../flutter-focus/measure.mts";
import { inputs, details } from "./compare.mts";

const modes = {
  pixel: { glyphPlacement: "pixel" },
  gray: { glyphSmoothing: "grayscale" },
  hinted: { glyphHinting: "full" },
  pixelHinted: { glyphPlacement: "pixel", glyphHinting: "full" },
  pixelGray: { glyphPlacement: "pixel", glyphSmoothing: "grayscale" },
};
const dir = process.argv[2],
  rows = [];
for (const z of [1, 2]) {
  const source = await inputs(dir, z);
  for (const [w, h] of sizes) {
    const key = w + "x" + h + "/" + z,
      sdk = join(dir, "sdk", key),
      out = join(dir, "positions", key);
    const docs = new Map<string, Doc>();
    const trials = [];
    for (const name of source.keys()) {
      if (!/^(fixed_|device_|preset_132_omitted|step_132_omitted)/.test(name)) continue;
      const base = model(source, name, w, h);
      for (const [mode, styles] of Object.entries(modes)) {
        const copy = structuredClone(base),
          local = field(copy.components[0].root);
        for (const [property, value] of Object.entries(styles))
          local.style.push({ ...local.style[0], property, value: { kind: "keyword", value } });
        const id = name + "_" + mode;
        docs.set(id, copy);
        trials.push({ name, id, mode });
      }
    }
    await draw(out, w, h, z, docs);
    for (const { name, id, mode } of trials) {
      const ref = image(sdk, name);
      const positions = fs.readFileSync(join(sdk, name + ".txt.positions"), "utf8").trim();
      const r = report(out, id);
      const issues = [...r.open, ...r.unresolved, ...r.unrenderable];
      rows.push({
        key,
        name,
        mode,
        positions,
        issues,
        lines: issues.length ? null : details(out, id, z).lines,
        pixels: different(ref, image(out, id)).count,
      });
    }
    fs.writeFileSync(join(dir, "positions.json"), JSON.stringify(rows) + "\n");
    console.log(key, rows.length);
  }
}
