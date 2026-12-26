import fs from "node:fs";
import { join } from "node:path";
import { sizes } from "../android-lengths/controls.mts";
import { dashes } from "./dashes.mts";
import { steps } from "./steps.mts";
import { inputs } from "./compare.mts";

const [dir, group] = process.argv.slice(2);
if (group !== "dashes" && group !== "steps") throw new Error("Expected dashes or steps");
const rows = [];
for (const z of [1, 2]) {
  const source = await inputs(dir, z);
  for (const [w, h] of sizes) {
    const results = await (group === "dashes" ? dashes : steps)(source, dir, w, h, z);
    rows.push(...results);
    fs.writeFileSync(join(dir, group + ".json"), JSON.stringify(rows, null, 2) + "\n");
    console.log(group, w, h, z, results.length);
  }
}
