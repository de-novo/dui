// Runs a program of an app's picture under `sandbox-exec`: without network, without the user's
// files and with one folder to write in, for a limited time and with limited memory.
import { execFileSync, spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdtempSync, readFileSync, realpathSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const LIMITS = fileURLToPath(new URL("./host-limits.swift", import.meta.url));
export const CONFINER = "/usr/bin/sandbox-exec";
export const UNCONFINED = "this system has no sandbox-exec to confine the program";
export const TIME_LIMIT = 30_000;
export const MEMORY_LIMIT = 1024 ** 3;

export const sha256 = (bytes) => createHash("sha256").update(bytes).digest("hex");

/** The rules of the sandbox: everything of the system, nothing of the user but `folder`. */
export const profile = (folder) => `(version 1)
(allow default)
(deny network*)
(deny file-read* (subpath "/Users") (subpath "/Volumes") (subpath "/private/tmp")
  (subpath "/private/var/folders"))
(deny file-write*)
(allow file-read* file-write* (subpath ${JSON.stringify(folder)}))
(allow file-write* (literal "/dev/null"))
(deny appleevent-send)
(deny process-exec* (subpath "/Users"))
(allow process-exec* (subpath ${JSON.stringify(folder)}))`;

export const text = (command, ...args) => execFileSync(command, args, { encoding: "utf8" }).trim();

export function confined({ folder, sdk }, command, args, limit = TIME_LIMIT) {
  const run = spawnSync(CONFINER, ["-p", profile(folder), command, ...args], {
    cwd: folder,
    encoding: "utf8",
    timeout: limit,
    killSignal: "SIGKILL",
    maxBuffer: 1 << 22,
    env: { PATH: "/usr/bin:/bin", HOME: folder, TMPDIR: folder, SDKROOT: sdk },
  });
  if (run.error?.code === "ETIMEDOUT") return `it did not end in ${limit / 1000} seconds`;
  if (run.status === 3) return `it needed more than ${MEMORY_LIMIT / 1024 ** 2} MiB of memory`;
  if (run.status !== 0) return (run.stderr || run.error?.message || `it ended with ${run.signal}`).trim();
  return null;
}

export const ownFolder = (name) => realpathSync(mkdtempSync(join(tmpdir(), `dui-${name}-`)));

/** The host `source` built in a folder of its own, with the system and itself as versions. */
export function buildHost(name, source) {
  const folder = ownFolder(name);
  const binary = join(folder, name);
  const sources = [source, LIMITS];
  execFileSync("xcrun", ["swiftc", "-O", "-parse-as-library", "-module-cache-path", join(folder, "modules"), ...sources, "-o", binary]);
  const own = sha256(Buffer.concat(sources.map((path) => readFileSync(path)))).slice(0, 16);
  return {
    folder,
    binary,
    sdk: text("xcrun", "--show-sdk-path"),
    tools: [
      { name: "macOS", version: `${text("sw_vers", "-productVersion")} (${text("sw_vers", "-buildVersion")})` },
      { name, version: own },
    ],
    close: () => rmSync(folder, { recursive: true }),
  };
}
