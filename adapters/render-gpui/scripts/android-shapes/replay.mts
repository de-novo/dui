import fs from "node:fs";
import { join } from "node:path";
import { sizes } from "../android-lengths/controls.mts";
import { replay } from "./variants.mts";
const dir = process.argv[2];
const rows = [];
for (const [w, h] of sizes)
  for (const z of [1, 2]) {
    rows.push(...(await replay(dir, w, h, z)));
    fs.writeFileSync(join(dir, "variants.json"), JSON.stringify(rows) + "\n");
    console.log(w, h, z, rows.length);
  }
