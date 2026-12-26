// Compare the frozen layout and its correction against exactly the same SDK inputs.
// Rebuilding the previous binary is optional. Its full pixel digests are in sources.tsv.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import fs from "node:fs";
import { join } from "node:path";
import { render } from "../apple-arrows/render.mts";
import { safe } from "./scenes.mts";
import { read, sizes } from "../../../adapters/render-gpui/scripts/metric-lengths/flutter.mts";
import {
  effect,
  ready,
  restored,
  samePicture,
  type Report,
} from "../../../adapters/render-gpui/scripts/metric-lengths/proof.mts";
import { readPng } from "../../../adapters/render-gpui/scripts/png.mjs";
import { declare } from "../../../adapters/render-gpui/scripts/picture-content.mjs";
import { withoutCell } from "../../../adapters/render-gpui/scripts/platform-proofs.mjs";

const [tool, out, stage] = process.argv.slice(2);
assert.ok(stage === "before" || stage === "after");
const archive = import.meta.dirname;
const path = join(out, stage);
fs.mkdirSync(path);
const rows = ["view\tcase\tmode\tpanel\tsdk\tgpui\tomitted\tremoval\talternate"];
const hash = (b: Uint8Array) => createHash("sha256").update(b).digest("hex");
const modes = ["explicit", "implicit", "inherit", "override"];
function inputs(w: number, h: number, rtl: boolean) {
  const models = new Map<string, ReturnType<typeof safe>>();
  const direction = (word: string) => declare("writingDirection", { kind: "keyword", value: word });
  for (const mode of modes)
    for (const word of ["omitted", "start", "end"]) {
      const m = safe(w, h, rtl, word);
      const root = m.components[0].root,
        panel = root.children[0];
      if (mode === "override") {
        root.style = root.style.filter((d) => d.property !== "writingDirection");
        root.style.push(direction(rtl ? "ltr" : "rtl"));
      }
      if (mode === "implicit" || mode === "inherit") {
        panel.style = panel.style.filter((d) => d.property !== "writingDirection");
        if (mode === "inherit") panel.style.push(direction("inherit"));
      }
      if (word !== "omitted")
        assert.deepEqual(
          withoutCell(root, "style.safeAreaInsets=" + word),
          models.get(mode + "-omitted")!.components[0].root,
        );
      models.set(mode + "-" + word, m);
    }
  return models;
}
for (const [w, h] of sizes)
  for (const s of [1, 2])
    for (const rtl of [false, true]) {
      const view = w + "x" + h + "-" + s + "-" + (rtl ? "rtl" : "ltr");
      const dir = join(out, view);
      fs.mkdirSync(dir);
      render(tool, dir, inputs(w, h, rtl), w, h, s);
      const sdk = (word: string) =>
        readPng(join(archive, "captures", view + "-safe-" + word + ".png"));
      const draw = (key: string) => readPng(join(dir, key + ".png"));
      const report = (key: string): Report => read(join(dir, key + ".png.json"));
      for (const mode of modes) {
        const removed = draw(mode + "-omitted");
        samePicture(removed, sdk("omitted"));
        restored(report("explicit-omitted"), report(mode + "-omitted"));
        for (const word of ["start", "end"]) {
          const key = mode + "-" + word;
          const other = word === "start" ? "end" : "start";
          const r = report(key),
            image = draw(key),
            reference = sdk(word);
          ready(r);
          restored(report("explicit-" + word), r);
          const reversed = stage === "before" && rtl;
          if (reversed) assert.notEqual(hash(image.pixels), hash(reference.pixels));
          samePicture(image, reversed ? sdk(other) : reference);
          const panel = r.boxes.find((b) => b.id === "panel")!;
          const frame = [panel.x, panel.y, panel.width, panel.height].join(",");
          if (mode === "explicit")
            fs.copyFileSync(join(dir, key + ".png"), join(path, view + "-" + word + ".png"));
          rows.push(
            [
              view,
              word,
              mode,
              frame,
              hash(reference.pixels),
              hash(image.pixels),
              hash(removed.pixels),
              effect(image, removed),
              effect(image, draw(mode + "-" + other)),
            ].join("\t"),
          );
        }
      }
      fs.rmSync(dir, { recursive: true });
    }
fs.writeFileSync(join(out, stage + ".tsv"), rows.join("\n") + "\n");
