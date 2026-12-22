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
const colorScheme = option("--color-scheme", undefined);
const reportOut = option("--report-out", undefined);
const boundsOut = option("--bounds-out", undefined);
const assetDir = option("--asset-dir", undefined);
const layoutMode = option("--layout-mode", undefined);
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
if (boundsOut !== undefined) fs.rmSync(boundsOut, { force: true });

function readinessPayload(text) {
  const line = text
    .split(/\r?\n/)
    .reverse()
    .find((item) => item.includes('"ready":true'));
  if (!line) return null;
  try {
    return JSON.parse(line);
  } catch {
    return null;
  }
}

const binaryArgs = ["--input", input, "--width", String(width), "--height", String(height)];
if (colorScheme !== undefined) {
  binaryArgs.push("--color-scheme", colorScheme);
}
if (reportOut !== undefined) binaryArgs.push("--report-out", reportOut);
if (boundsOut !== undefined) binaryArgs.push("--bounds-out", boundsOut);
if (assetDir !== undefined) binaryArgs.push("--asset-dir", assetDir);
if (layoutMode !== undefined) binaryArgs.push("--layout-mode", layoutMode);
const child = spawn(binary, binaryArgs, {
  stdio: ["ignore", "pipe", "pipe"],
});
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
  if (assertion) {
    const spec = JSON.parse(fs.readFileSync(assertion, "utf8"));
    const readiness = readinessPayload(stdout);
    if ((spec.probes?.length || spec.glyphTranslations?.length) && readiness?.layoutMode !== "shared") {
      throw new Error(
        `shared-layout proof requires layoutMode shared, got ${readiness?.layoutMode ?? "unreadable readiness"}`,
      );
    }
  }
  await new Promise((resolve) => setTimeout(resolve, 750));
  const windowList = spawnSync(
    "swift",
    [path.join(adapterRoot, "scripts/window-id.swift"), String(child.pid)],
    { encoding: "utf8" },
  );
  if (windowList.status !== 0) {
    throw new Error(
      `failed to list GPUI fixture windows: ${windowList.stderr || windowList.stdout}`,
    );
  }
  const windows = JSON.parse(windowList.stdout);
  const fixtureWindow =
    windows.find(
      (window) =>
        window.layer === 0 &&
        Math.abs(window.width - width) <= 1 &&
        Math.abs(window.height - height) <= 1,
    ) ?? (windows.length === 1 ? windows[0] : undefined);
  if (!fixtureWindow) {
    throw new Error(
      `no exact on-screen GPUI fixture window found for pid ${child.pid}: ${JSON.stringify(windows)}`,
    );
  }
  const capture = spawnSync("screencapture", ["-x", "-o", `-l${fixtureWindow.id}`, output], {
    encoding: "utf8",
  });
  if (capture.status !== 0) {
    console.error(capture.stderr || capture.stdout);
    process.exit(capture.status ?? 1);
  }
  // macOS window captures carry the display profile (often Display P3). Convert
  // the PNG into sRGB before assertions so `#rrggbb` source-model colors are
  // compared in the same color space, with the required tight channel tolerance.
  const colorMatch = spawnSync(
    "sips",
    ["-m", "/System/Library/ColorSync/Profiles/sRGB Profile.icc", output],
    { encoding: "utf8" },
  );
  if (colorMatch.status !== 0) {
    throw new Error(`failed to convert capture to sRGB: ${colorMatch.stderr || colorMatch.stdout}`);
  }
  if (assertion) {
    const { assertCapture } = await import("./assert-capture.mjs");
    const { resolveOracleAssertion } = await import("./oracle-assertions.mjs");
    const concreteAssertion = resolveOracleAssertion(assertion, boundsOut);
    const failures = assertCapture(output, concreteAssertion);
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
        windowId: fixtureWindow.id,
        renderer: "gpui",
        capture: "macOS screencapture window",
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
