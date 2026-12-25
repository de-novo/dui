// The size that each control takes by itself, against the size that its toolkit answered. The
// comparison of pictures cannot show a wrong one, because it gives a control the frame of its host.
//
//   cargo build --example expand_controls -p dui-core
//   cargo build --example layout_spike -p dui-layout
//   node adapters/render-gpui/scripts/compare-platform-pictures.mjs --host appkit --scale 2 --out OUT
//   node adapters/render-gpui/scripts/own-sizes.mjs --models OUT/models [--filter PATTERN]
//
// It reads the models of that run (macOS only: Core Text measures the words). A control that fills
// its place, whose toolkit answers no width or height, has none to compare.
//
// To add another toolkit:
//   1. Its host records what the toolkit answers when it is asked for a size and given no frame, as
//      `geometry.fittingSize` of the case. It is not `geometry.frame`: that is the place the case gave
//      the control, and to compare with it finds nothing. A side it does not answer is 0 or left out.
//      Only the AppKit host does this so far; that of UIKit records `intrinsicContentSize`, those of
//      Flutter, Compose, GTK and Android only the frame.
//   2. Here the measured file, whose name is fixed below, comes from an option such as `--host`, and
//      the models from a run of compare-platform-pictures.mjs with that host.
//   3. The words have to be measured with the faces of that host. `--measurer coretext` knows those of
//      Apple alone. With other faces every control with a text differs, and that says nothing.
//   4. NEAR is the rounding of the toolkit: a point here, a pixel of its density on Android.
import { execFile } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { promisify } from "node:util";

const run = promisify(execFile);
const repoRoot = fileURLToPath(new URL("../../../", import.meta.url));
const example = (name) => path.join(repoRoot, "target/debug/examples", name);
const option = (name) => (process.argv.includes(name) ? process.argv[process.argv.indexOf(name) + 1] : undefined);
const models = option("--models");
if (!models) throw new Error("--models names the folder of the models");
const { cases } = JSON.parse(fs.readFileSync(path.join(repoRoot, "rules/controls/measured/appkit.v1.json"), "utf8"));
const pattern = new RegExp(option("--filter") ?? ".");
const SCENE = "-light.json";
const FILES_OF_ONE_RUN = 400;
// The layout rounds up to whole points here, and to half points on the screen of the host.
const NEAR = 1;

/** The model of a case without the frame that its host gave the control. */
function unframed(file) {
  const model = JSON.parse(fs.readFileSync(file, "utf8"));
  const visit = (node) => {
    if (node.id === "control") node.style = (node.style ?? []).filter(({ property }) => property !== "width" && property !== "height");
    else (node.children ?? []).forEach(visit);
  };
  visit(model.components[0].root);
  return model;
}

const folder = fs.mkdtempSync(path.join(os.tmpdir(), "dui-own-sizes-"));
const jobs = fs.readdirSync(models).filter((name) => name.endsWith(SCENE)).flatMap((name) => {
  const id = name.slice(0, -SCENE.length);
  const asked = cases[id]?.geometry?.fittingSize;
  if (!asked || !pattern.test(id)) return [];
  const model = unframed(path.join(models, name));
  const [bare, expanded] = ["bare", "expanded"].map((kind) => path.join(folder, `${id}.${kind}.json`));
  fs.writeFileSync(bare, JSON.stringify(model));
  return [{ id, asked, component: model.components[0].id, bare, expanded }];
});

for (let at = 0; at < jobs.length; at += FILES_OF_ONE_RUN)
  await run(example("expand_controls"), ["--looks", path.join(repoRoot, "rules/controls"), ...jobs.slice(at, at + FILES_OF_ONE_RUN).flatMap(({ bare, expanded }) => [bare, expanded])]);

/** How far the size of one control is from what its toolkit answered, on the sides that it answered. */
async function differs({ id, asked, component, expanded }) {
  const { stdout } = await run(example("layout_spike"), ["--measurer", "coretext", "--model", expanded, "--component", component, "--width", "1200", "--height", "900"], { maxBuffer: 1 << 28 });
  const box = JSON.parse(stdout).find((one) => one.id === "control");
  const sides = ["width", "height"].filter((side) => asked[side] > 0 && Math.abs(box[side] - asked[side]) >= NEAR);
  return sides.map((side) => `${id}: ${side} ${Number(box[side].toFixed(2))}, not ${asked[side]}`);
}

const [queue, lines] = [[...jobs], []];
await Promise.all(Array.from({ length: 4 }, async () => {
  while (queue.length) lines.push(...(await differs(queue.shift())));
}));
fs.rmSync(folder, { recursive: true });
console.log([...lines.toSorted(), `${lines.length} sizes differ in ${jobs.length} controls`].join("\n"));
