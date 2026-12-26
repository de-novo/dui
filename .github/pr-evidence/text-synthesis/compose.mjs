import { execFileSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { cellUses, withoutCell } from "../../../adapters/render-gpui/scripts/platform-proofs.mjs";
import { drawInDui } from "../../../adapters/render-gpui/scripts/chrome-models.mjs";
const out = process.argv[2];
const sdk = path.resolve("target/android-host/compose/drawn");
const { system } = JSON.parse(fs.readFileSync("rules/controls/measured/compose-styles.v1.json"));
process.env.DUI_DRAW_FONTS = sdk + "/fonts";
for (const scale of [1, 2]) {
  const dir = out + "/compose-" + scale;
  execFileSync(
    process.execPath,
    [
      "adapters/render-gpui/scripts/compare-platform-pictures.mjs",
      "--host",
      "compose-styles",
      "--filter",
      "font_synthesis_",
      "--scale",
      String(scale),
      "--tool",
      process.argv[4],
      "--out",
      dir,
      "--json",
      dir + ".json",
    ],
    { stdio: "inherit" },
  );
  const jobs = [],
    args = ["--looks", path.resolve("rules/controls")];
  fs.mkdirSync(dir + "/remove");
  fs.mkdirSync(dir + "/original");
  for (const file of fs.readdirSync(dir + "/models").filter((f) => f.endsWith(".json"))) {
    const name = file.slice(0, -5);
    fs.copyFileSync(
      sdk + "/pictures/" + name + "@" + scale + "x.png",
      dir + "/original/" + name + ".png",
    );
    // Replay the same expanded tree at the requested extents. The official host
    // recorded a tight frame, so only that area can be compared to the SDK.
    for (const [w, h] of [
      [390, 844],
      [1440, 920],
    ]) {
      jobs.push(
        [dir + "/expanded/" + file, dir + "/" + w + "-" + name + ".png", w, h, scale, scale].join(
          "\t",
        ),
      );
    }
    const source = JSON.parse(fs.readFileSync(dir + "/models/" + file));
    const cells = [...cellUses(source.components[0].root)].filter((c) =>
      c.startsWith("style.fontSynthesis"),
    );
    if (cells.length !== 2) throw Error(name + " missing synthesis facts");
    for (const key of cells) {
      const model = structuredClone(source);
      for (const c of model.components) c.root = withoutCell(c.root, key);
      const base = dir + "/remove/" + name + "-" + key;
      fs.writeFileSync(base + ".json", JSON.stringify(model));
      args.push(base + ".json", base + ".expanded.json");
      jobs.push(
        [
          base + ".expanded.json",
          base + ".png",
          system.screen.width,
          system.screen.height,
          scale,
          scale,
        ].join("\t"),
      );
    }
  }
  execFileSync("target/debug/examples/expand_controls", args, { stdio: "inherit" });
  fs.writeFileSync(dir + "/remove.tsv", jobs.join("\n") + "\n");
  await drawInDui(dir + "/remove.tsv", { plainGlyphs: true });
}
