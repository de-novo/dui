// Full-window SDK evidence. Only a complete replay may publish equivalent lengths.
import { execFileSync } from "node:child_process";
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
    const { execFileSync } = await import("node:child_process");
    execFileSync(
      "cargo",
      [
        "run",
        "--locked",
        "--quiet",
        "--manifest-path",
        join(adapterRoot, "../../tools/check/Cargo.toml"),
        "--example",
        "android-controls",
        "--",
        "check",
        ...process.argv.slice(2),
      ],
      { stdio: "inherit" },
    );
    return;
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
    execFileSync(
      "cargo",
      [
        "run",
        "--locked",
        "--quiet",
        "-p",
        "dui-check",
        "--example",
        "apple-proofs",
        "--",
        "metrics",
        target,
        out,
        optionPath("--tool", join(adapterRoot, "target/debug/draw-models")),
        filter ?? "",
        destination ?? "",
        process.execPath,
        ...process.argv.filter((arg) => arg === "--host-data"),
      ],
      { stdio: "inherit" },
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
