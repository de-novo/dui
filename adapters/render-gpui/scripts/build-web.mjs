#!/usr/bin/env node
import { spawnSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import zlib from "node:zlib";
import { fileURLToPath } from "node:url";

const adapterRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const requiredTrunk = "0.22.2";
const requiredWasmBindgen = "0.2.130";
const started = performance.now();

function run(command, args) {
  const result = spawnSync(command, args, {
    cwd: adapterRoot,
    encoding: "utf8",
    stdio: ["ignore", "pipe", "pipe"],
  });
  return {
    status: result.status ?? 1,
    stdout: result.stdout ?? "",
    stderr: result.stderr ?? "",
  };
}

const trunkVersion = run("trunk", ["--version"]);
if (trunkVersion.status !== 0 || !trunkVersion.stdout.trim().endsWith(requiredTrunk)) {
  console.error(`trunk ${requiredTrunk} is required; found: ${trunkVersion.stdout.trim() || trunkVersion.stderr.trim()}`);
  console.error(`install with: cargo install trunk --version ${requiredTrunk} --locked`);
  process.exit(2);
}
const bindgenVersion = run("wasm-bindgen", ["--version"]);
if (bindgenVersion.status === 0 && !bindgenVersion.stdout.trim().endsWith(requiredWasmBindgen)) {
  console.error(`wasm-bindgen ${requiredWasmBindgen} is required; found: ${bindgenVersion.stdout.trim()}`);
  process.exit(2);
}

const build = run("trunk", ["build", "--release", "--locked", "--cargo-profile", "release-wasm"]);
process.stdout.write(build.stdout);
process.stderr.write(build.stderr);
if (build.status !== 0) process.exit(build.status);
const elapsedSeconds = (performance.now() - started) / 1000;
const dist = path.join(adapterRoot, "target/web");
const files = fs.readdirSync(dist, { recursive: true, withFileTypes: true });
const wasmFile = files.find((entry) => entry.isFile() && entry.name.endsWith(".wasm"));
if (!wasmFile) {
  console.error(`no wasm file found under ${dist}`);
  process.exit(1);
}
const wasmPath = path.join(wasmFile.parentPath, wasmFile.name);
const wasm = fs.readFileSync(wasmPath);
const report = {
  command: `trunk build --release --locked --cargo-profile release-wasm (trunk ${requiredTrunk}, wasm-bindgen ${requiredWasmBindgen}, wasm-opt version_131)`,
  elapsedSeconds: Number(elapsedSeconds.toFixed(2)),
  wasm: {
    file: wasmPath,
    bytes: wasm.length,
    gzipBytes: zlib.gzipSync(wasm, { level: 9 }).length,
  },
};
fs.mkdirSync(path.join(adapterRoot, "evidence"), { recursive: true });
fs.writeFileSync(
  path.join(adapterRoot, "evidence/web-build.json"),
  `${JSON.stringify(report, null, 2)}\n`,
);
console.log(JSON.stringify(report));
