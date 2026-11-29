// Write one lane config. Does not start a server or edit a fixture.
import fs from "node:fs";
import path from "node:path";

const catalog = JSON.parse(fs.readFileSync(new URL("./workloads.json", import.meta.url), "utf8"));
const mode = process.argv[2];
const workloadId = process.argv[3];
const lane = process.argv[4];
const dest = process.argv[5];
const workload = catalog.workloads.find((item) => item.id === workloadId);
if (!workload) throw new Error(`unknown workload ${workloadId}`);
if (!["full", "route", "neutral"].includes(lane)) throw new Error(`unknown lane ${lane}`);
const support = mode === "support";
const text = workload.text;
const edits = [];
const count = support ? 1 : 10;
for (let index = 1; index <= count; index += 1) {
  edits.push({
    id: String(index).padStart(2, "0"),
    file: text.file,
    needle: text.needle,
    replacement: text.replacement,
    trace: true,
    expect: "visible",
  });
}
const config = {
  role: "invalidation-workloads-config",
  population: support ? "support-save" : "historical-text",
  workload: workload.id,
  revision: workload.revision,
  lane,
  deadline: catalog.deadlineMs,
  screen: workload.screen,
  display: workload.display,
  binary: process.env.BIN || catalog.binary,
  expectedBinarySha256: catalog.binarySha256,
  project: process.env.PROJECT || workload.project,
  mapArgs: workload.mapArgs,
  archiveSha256: workload.archiveSha256,
  archiveBytes: workload.archiveBytes,
  out: dest,
  widths: support ? [1440] : catalog.widths,
  edits,
};
fs.mkdirSync(dest, { recursive: true });
fs.writeFileSync(path.join(dest, "config.json"), JSON.stringify(config, null, 2));
console.log(path.join(dest, "config.json"));
