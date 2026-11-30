import assert from "node:assert/strict";
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { compile } from "../../platform-style-rules/registry.mjs";
const registry = compile();
for (const width of [390, 1440]) {
  for (const scale of [1, 2]) {
    const path = join(process.argv[2], width + "-" + scale);
    const input = JSON.parse(readFileSync(join(path, "read.json")));
    const fact = registry.extract({
      platform: "gtk",
      ...input,
      location: { file: "source.ui", line: 2 },
    });
    assert.equal(fact.meaning, "flow.block");
    const target = registry.lower(fact, "gtk");
    assert.equal(target.operation, "box-allocate");
    assert.deepEqual(target.diagnostics, []);
    writeFileSync(join(path, "lowered.json"), JSON.stringify({ fact, target }, null, 2) + "\n");
  }
}
