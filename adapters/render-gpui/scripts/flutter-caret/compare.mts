// Replay the SDK host through the same source model and expand_controls
// executable as the other platform pictures. Keep the old look external.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import { join, resolve } from "node:path";
import { drawInDui, repoRoot } from "../chrome-models.mjs";
import { read, sizes } from "../metric-lengths/flutter.mts";
import { controls, material } from "./material.mts";
import { amounts, states, scores } from "./scores.mts";

const [input, output, prior] = process.argv.slice(2);
assert.ok(input && output && prior, "expected SDK output, comparison folder and previous looks");
const sdk = resolve(input),
  out = resolve(output);
const jobs: string[] = [];
const expand = join(repoRoot, "target/debug/examples/expand_controls");

function render(w: number, h: number, z: number) {
  const key = w + "x" + h + "/" + z,
    native = join(sdk, key);
  const cases = new Map<string, ReturnType<typeof material>>();
  for (const state of states) {
    const names = amounts.map((amount) => state + "-" + amount);
    const inputs = names.map((name) => read(join(native, name + ".json")));
    controls(inputs);
    for (const [i, name] of names.entries()) cases.set(name, material(inputs[i], w, h));
  }
  for (const mode of ["before", "after"]) {
    const folder = join(out, mode, key);
    fs.mkdirSync(folder, { recursive: true });
    const pairs: string[] = [];
    for (const [name, model] of cases) {
      const file = join(folder, name + ".json");
      fs.writeFileSync(file, JSON.stringify(model));
      pairs.push(file, file + ".expanded");
      jobs.push([file + ".expanded", join(folder, name + ".png"), w, h, z, z].join("\t"));
    }
    execFileSync(expand, [...(mode === "before" ? ["--looks", resolve(prior)] : []), ...pairs], {
      stdio: "inherit",
    });
  }
}

for (const [w, h] of sizes) for (const z of [1, 2]) render(w, h, z);
const list = join(out, "jobs.tsv");
fs.writeFileSync(list, jobs.join("\n") + "\n");
await drawInDui(list);
fs.writeFileSync(join(out, "material.json"), JSON.stringify(scores(sdk, out), null, 2) + "\n");
