#!/usr/bin/env node
// Runs the opt-in GPUI evidence binary against layout regression fixtures and
// asserts exported logical bounds. These are renderer-consistency checks, not pixel diffs.

import { spawn } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const adapterRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const binary = process.env.GPUI_BINARY ?? path.join(adapterRoot, "target/debug/dui-render-gpui");
if (!fs.existsSync(binary)) {
  console.error(`GPUI fixture binary not found: ${binary}`);
  process.exit(2);
}

async function boundsFor(fixture, width = 390, height = 844) {
  const input = path.join(adapterRoot, "fixtures", fixture);
  const out = path.join(adapterRoot, "target", `${fixture}.bounds.json`);
  const child = spawn(
    binary,
    ["--input", input, "--width", String(width), "--height", String(height), "--bounds-out", out],
    { stdio: ["ignore", "pipe", "pipe"] },
  );
  let stdout = "";
  let stderr = "";
  child.stdout.on("data", (chunk) => {
    stdout += chunk;
  });
  child.stderr.on("data", (chunk) => {
    stderr += chunk;
  });
  const ready = await new Promise((resolve) => {
    const timer = setTimeout(() => resolve(false), 10000);
    child.stdout.on("data", () => {
      if (stdout.includes('"ready":true')) {
        clearTimeout(timer);
        resolve(true);
      }
    });
    child.on("exit", () => {
      clearTimeout(timer);
      resolve(false);
    });
  });
  await new Promise((resolve) => setTimeout(resolve, 500));
  child.kill("SIGTERM");
  if (!ready) throw new Error(`${fixture}: GPUI did not become ready: ${stderr}`);
  if (!fs.existsSync(out)) throw new Error(`${fixture}: bounds were not exported`);
  return new Map(JSON.parse(fs.readFileSync(out, "utf8")).map((box) => [box.id, box]));
}

function assertNear(actual, expected, tolerance, label, failures) {
  if (Math.abs(actual - expected) > tolerance) {
    failures.push(`${label}: expected ${expected}±${tolerance}, got ${actual}`);
  }
}

const failures = [];
const wrap = await boundsFor("layout-wrap-390.json", 390, 844);
const wrapTarget = wrap.get("node:wrap-target");
if (!wrapTarget) failures.push("layout-wrap-390: missing node:wrap-target");
else {
  assertNear(wrapTarget.width, 390, 1, "layout-wrap-390 target width", failures);
  if (wrapTarget.height <= 22) {
    failures.push(
      `layout-wrap-390 target height: expected wrapped text above 22px, got ${wrapTarget.height}`,
    );
  }
}

const max = await boundsFor("layout-max-width.json", 390, 844);
const maxTarget = max.get("node:max-target");
if (!maxTarget) failures.push("layout-max-width: missing node:max-target");
else
  assertNear(
    maxTarget.width,
    240,
    1,
    "layout-max-width content-box maxWidth plus padding",
    failures,
  );

const fallback = await boundsFor("fallback-inheritance.json", 390, 844);
for (const id of ["node:inherited-link", "node:ua-link"]) {
  if (!fallback.has(id)) failures.push(`fallback-inheritance: missing ${id}`);
}

if (failures.length) {
  console.error(failures.join("\n"));
  process.exit(1);
}
console.log("layout fixtures passed: wrap, maxWidth, fallback inheritance");
