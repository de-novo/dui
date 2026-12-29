// The existing Apple recorders import these functions and pass live case arrays.
// Rust owns subprocesses, sharding, reassembly and fixture formatting.
import { execFile, execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

export const path = (relative) => fileURLToPath(new URL("../../" + relative, import.meta.url));
export const read = (file) => JSON.parse(readFileSync(file, "utf8"));

const args = ["run", "--locked", "--quiet", "-p", "dui-check", "--example", "motion-host", "--"];
const options = { cwd: path(""), encoding: "utf8", maxBuffer: 64 * 1024 * 1024 };
function invoke(method, values) {
  return JSON.parse(
    execFileSync("cargo", [...args, method], {
      ...options,
      input: JSON.stringify(values),
      stdio: ["pipe", "pipe", "inherit"],
    }),
  );
}

export const sourcesOf = (host) => invoke("sources", [host]);
export const clock = (target, folder) => invoke("clock", [target, folder]);
export function writeRows(file, source, groups, more = {}) {
  invoke("write", [file, source, groups, more]);
}
export async function shownBy(host, kind, cases, config) {
  const input = JSON.stringify([host, kind, cases, config]);
  const output = await new Promise((resolve, reject) => {
    const child = execFile("cargo", [...args, "show"], options, (error, stdout, stderr) => {
      process.stderr.write(stderr);
      if (error) reject(error);
      else resolve(stdout);
    });
    child.stdin.on("error", reject);
    child.stdin.end(input);
  });
  return JSON.parse(output);
}
