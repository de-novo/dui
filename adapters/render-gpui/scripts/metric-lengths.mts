// Full-window SDK evidence. Only a complete replay may publish equivalent lengths.
import assert from "node:assert/strict";
import fs from "node:fs";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { optionPath } from "./option-path.mts";
import { adapterRoot, option } from "./chrome-models.mjs";
import { proofsPath } from "./platform-proofs.mjs";

export async function runMetrics() {
  const target = option("--host", "flutter-styles");
  assert.ok(target, "missing metric host");
  if (["flutter-caret", "flutter-focus", "flutter-styles", "flutter-layers"].includes(target)) {
    const { execFileSync } = await import("node:child_process");
    execFileSync(
      "cargo",
      [
        "run",
        "--locked",
        "-q",
        "--manifest-path",
        join(adapterRoot, "../../tools/check/Cargo.toml"),
        "--example",
        "flutter-replay",
        "--",
        ...(process.argv.includes("--host") ? [] : ["--host", target]),
        ...process.argv.slice(2),
      ],
      { stdio: "inherit" },
    );
    return;
  }

  const filter = option("--filter");
  if (process.argv.includes("--filter")) assert.ok(filter, "missing metric picture");
  const recording = process.argv.includes("--proofs");
  if (recording) assert.ok(!process.argv.includes("--filter"), "cannot publish a filtered run");
  for (const arg of process.argv.slice(2).filter((x) => x.startsWith("--"))) {
    assert.ok(
      [
        "--metric-lengths",
        "--filter",
        "--host",
        "--proofs",
        "--host-data",
        "--tool",
        "--out",
      ].includes(arg),
      "unknown metric option " + arg,
    );
  }
  if (target === "android-lengths") {
    const { check } = await import("./android-lengths/check.mts");
    return check();
  }
  const base = optionPath("--out", "target/metric-checks");
  fs.mkdirSync(base, { recursive: true });
  const out = fs.mkdtempSync(join(base, "proof-"));
  console.log("Metric proof directory", out);
  const file = option("--proofs");
  const destination = recording
    ? file && !file.startsWith("--")
      ? resolve(file)
      : proofsPath
    : undefined;
  if (target === "appkit-values" || target === "mac-catalyst-attributed-text") {
    const { apple, appleLedger, replayApple, catalyst, catalystLedger, replayCatalyst } =
      await import("./metric-lengths/apple.mts");
    const [manifest, replay, register] =
      target === catalyst.host
        ? ([catalyst, replayCatalyst, catalystLedger] as const)
        : ([apple, replayApple, appleLedger] as const);
    assert.ok(
      !filter || manifest.groups.some((g) => g.picture === filter),
      "unknown metric picture",
    );
    // A filtered report still verifies the complete SDK series before returning its subset.
    const rows = replay(out);
    const findings = register(rows, destination);
    const subset = Object.entries(findings).filter(
      ([, value]) => !filter || value.startsWith("same picture as the proven " + filter + " ("),
    );
    fs.writeFileSync(
      join(out, "equivalences.json"),
      JSON.stringify(Object.fromEntries(subset), null, 2) + "\n",
    );
    return;
  }
  throw new Error("unknown metric host " + target);
}
if (process.argv[1] && pathToFileURL(process.argv[1]).href === import.meta.url) {
  if (process.argv[2] === "--fact-trees") {
    // native_map_tools.wasm uses the Node adapter's object handles and callbacks.
    const { factTree } = await import("./style-cases.mjs");
    const convert = factTree(process.argv[3] as Parameters<typeof factTree>[0]);
    const inputs: Parameters<typeof convert>[0][] = JSON.parse(fs.readFileSync(0, "utf8"));
    process.stdout.write(JSON.stringify(inputs.map((input) => convert(input))));
  } else if (process.argv[2] === "--fact-elements") {
    const { convertElements } = await import("../../native-map/offline-styles.mts");
    process.stdout.write(JSON.stringify(convertElements(JSON.parse(fs.readFileSync(0, "utf8")))));
  } else await runMetrics();
}
