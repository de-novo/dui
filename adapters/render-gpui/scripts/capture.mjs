#!/usr/bin/env node
// Experimental real-window capture driver. It spawns the standalone GPUI
// fixture binary, waits for its readiness line, captures the fixed window
// region with macOS `screencapture`, and terminates the fixture process.

import { spawn, spawnSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const adapterRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");

function option(name, fallback) {
  const index = process.argv.indexOf(name);
  return index >= 0 ? process.argv[index + 1] : fallback;
}

const input = option("--input", path.join(adapterRoot, "fixtures/basic.json"));
const width = Number(option("--width", "390"));
const height = Number(option("--height", "844"));
const output = option("--out", path.join(adapterRoot, "target/capture.png"));
const binary = option("--binary", path.join(adapterRoot, "target/debug/dui-render-gpui"));
const assertion = option("--assert", undefined);
const x = Number(option("--x", "24"));
const y = Number(option("--y", "96"));

if (!fs.existsSync(binary)) {
  console.error(`GPUI fixture binary not found: ${binary}`);
  console.error(
    "Build it in an environment with sufficient disk space: cargo build --manifest-path adapters/render-gpui/Cargo.toml",
  );
  process.exit(2);
}
fs.mkdirSync(path.dirname(output), { recursive: true });

const child = spawn(
  binary,
  ["--input", input, "--width", String(width), "--height", String(height)],
  {
    stdio: ["ignore", "pipe", "pipe"],
  },
);
let stdout = "";
let stderr = "";
const ready = new Promise((resolve, reject) => {
  const timer = setTimeout(() => reject(new Error("timed out waiting for GPUI readiness")), 10000);
  child.stdout.on("data", (chunk) => {
    stdout += chunk;
    if (stdout.includes('"ready":true')) {
      clearTimeout(timer);
      resolve();
    }
  });
  child.stderr.on("data", (chunk) => {
    stderr += chunk;
  });
  child.on("exit", (code) => {
    clearTimeout(timer);
    reject(new Error(`GPUI fixture exited before readiness with code ${code}: ${stderr}`));
  });
});

try {
  await ready;
  await new Promise((resolve) => setTimeout(resolve, 750));
  const capture = spawnSync("screencapture", ["-x", `-R${x},${y},${width},${height}`, output], {
    encoding: "utf8",
  });
  if (capture.status !== 0) {
    console.error(capture.stderr || capture.stdout);
    process.exit(capture.status ?? 1);
  }
  if (assertion) {
    const { assertCapture } = await import("./assert-capture.mjs");
    const failures = assertCapture(output, assertion);
    if (failures.length) {
      console.error(failures.join("\n"));
      process.exitCode = 1;
    }
  }
  if (!process.exitCode) {
    console.log(
      JSON.stringify({
        output,
        width,
        height,
        x,
        y,
        renderer: "gpui",
        capture: "macOS screencapture region",
        assertion,
      }),
    );
  }
} catch (error) {
  console.error(error.message);
  process.exitCode = 1;
} finally {
  child.kill("SIGTERM");
}
