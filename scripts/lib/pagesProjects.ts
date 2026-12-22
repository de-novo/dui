import fs from "node:fs";
import path from "node:path";

// Reusing a compiled viewer can leave files from an older Pages build.
export function writePublicRuns(archive: string, runs: Array<{ key?: unknown }>) {
  if (runs.some((run) => run.key === "locale-products"))
    throw Error("The bilingual regression fixture is local only");
  fs.rmSync(path.join(archive, "locale-products"), { recursive: true, force: true });
  fs.writeFileSync(path.join(archive, "runs.json"), JSON.stringify(runs, null, 2));
}
