import assert from "node:assert/strict";
import { readFileSync, writeFileSync } from "node:fs";
import { gzipSync } from "node:zlib";
import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import { encode, decode } from "@msgpack/msgpack";
import jsonPatch from "fast-json-patch";

const [app, dir, kind] = process.argv.slice(2);
const modelFile = (suffix) => dir + "/" + app + suffix + ".json";
if (!kind) {
  const results = { app, node: process.version, arch: process.arch, platform: process.platform };
  for (const k of ["json", "messagePack", "patch", "retained"]) {
    const proc = spawnSync(
      process.execPath,
      ["--expose-gc", fileURLToPath(import.meta.url), app, dir, k],
      { encoding: "utf8" },
    );
    if (proc.status !== 0) throw new Error(proc.stderr);
    results[k] = JSON.parse(proc.stdout);
  }
  writeFileSync(modelFile(".benchmark"), JSON.stringify(results, null, 2) + "\n");
} else {
  let model = kind === "retained" ? null : JSON.parse(readFileSync(modelFile(""), "utf8"));
  const samples = 25;
  const timed = (fn, setup = () => {}) => {
    const durations = [];
    for (let i = -3; i < samples; ++i) {
      const input = setup();
      const start = process.hrtime.bigint();
      fn(input);
      const ms = Number(process.hrtime.bigint() - start) / 1e6;
      if (i >= 0) durations.push(ms);
    }
    durations.sort((a, b) => a - b);
    return {
      samples,
      medianMs: durations[Math.ceil(samples * 0.5) - 1],
      p95Ms: durations[Math.ceil(samples * 0.95) - 1],
    };
  };
  const output = {};
  if (kind === "patch") {
    const next = JSON.parse(readFileSync(modelFile(".after"), "utf8"));
    const patch = jsonPatch.compare(model, next);
    assert.deepStrictEqual(
      jsonPatch.applyPatch(structuredClone(model), patch, true).newDocument,
      next,
    );
    const bytes = Buffer.from(JSON.stringify(patch));
    Object.assign(output, {
      operations: patch.length,
      bytes: bytes.length,
      gzipBytes: gzipSync(bytes).length,
      make: timed(() => jsonPatch.compare(model, next)),
      apply: timed(
        (base) => jsonPatch.applyPatch(base, patch, false, true),
        () => structuredClone(model),
      ),
    });
    assert(patch.length > 0);
  } else if (kind === "retained") {
    global.gc();
    const empty = process.memoryUsage();
    model = JSON.parse(readFileSync(modelFile(""), "utf8"));
    global.gc();
    const loaded = process.memoryUsage();
    let sink;
    output.readAllComponentIds = timed(() => {
      sink = model.components.map((component) => component.id);
    });
    assert.equal(sink.length, model.components.length);
    output.retainedHeapBytes = loaded.heapUsed - empty.heapUsed;
    output.residentDeltaBytes = loaded.rss - empty.rss;
    assert(model.components.length > 0);
  } else {
    const pack =
      kind === "json"
        ? (m) => Buffer.from(JSON.stringify(m))
        : (m) => encode(m, { maxDepth: 1024 });
    const unpack = kind === "json" ? (b) => JSON.parse(b.toString("utf8")) : (b) => decode(b);
    const wire = pack(model);
    assert.deepStrictEqual(unpack(wire), model);
    Object.assign(output, {
      bytes: wire.length,
      gzipBytes: gzipSync(wire).length,
      encode: timed(() => pack(model)),
      decode: timed(() => unpack(wire)),
    });
  }
  output.processMaxRssKiB = process.resourceUsage().maxRSS;
  console.log(JSON.stringify(output));
}
