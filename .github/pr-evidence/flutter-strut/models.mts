// Resolve the mapper from the revision under test, including on historical replays.
import { createHash } from "node:crypto";
import fs from "node:fs";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";

const script = resolve("adapters/render-gpui/scripts/style-cases.mjs");
const { factTree } = await import(pathToFileURL(script).href);
const out = process.env.DUI_STRUT_OUT;
if (!out) throw new Error("DUI_STRUT_OUT must point to a scratch directory");
const jobs: string[] = [];
for (const [w, h] of [
  [390, 844],
  [1440, 920],
]) {
  const dir = join(out, w + "x" + h);
  fs.mkdirSync(join(dir, "dui"), { recursive: true });
  for (const scene of ["given", "omitted", "changed", "removed"]) {
    const src = fs.readFileSync(join(dir, "native", scene + ".json"));
    const input = JSON.parse(src.toString());
    const root = factTree("Flutter")(input);
    const content = JSON.stringify({
      schemaVersion: 1,
      extractor: { name: "flutter-strut", version: "1" },
      documentStyle: {
        rootFontSize: { value: input.fontSize, unit: "px" },
        colorScheme: input.brightness,
      },
      files: [
        { path: "host", language: "json", sha256: createHash("sha256").update(src).digest("hex") },
      ],
      components: [{ id: "host#scene", name: "scene", location: root.location, root }],
    });
    if (content.includes('"unresolvedStyle"')) throw new Error("unresolved style in " + scene);
    const file = join(dir, scene + ".json");
    fs.writeFileSync(file, content);
    for (const scale of [1, 2]) {
      const png = join(dir, "dui", scene + "-" + scale + ".png");
      jobs.push([file, png, w, h, scale, 1].join("\t"));
    }
  }
}
fs.writeFileSync(join(out, "jobs.tsv"), jobs.join("\n") + "\n");
