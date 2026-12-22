import { execFileSync } from "node:child_process";
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { join, sep } from "node:path";
import { fileURLToPath } from "node:url";

// Both sides use the same capture instructions, even if the base predates them.
// Build only the pinned checkout's tracked inputs outside the source tree.
export function prepareIsolatedCapture(
  project: string,
  app: string,
  env: NodeJS.ProcessEnv,
  stage: string,
) {
  const profiles = JSON.parse(
    readFileSync(new URL("./pr-capture-profiles.json", import.meta.url), "utf8"),
  );
  if (!Object.hasOwn(profiles, app)) return undefined;
  const root = join(stage, "client");
  const inputs = execFileSync("git", ["ls-files", "-z"], { cwd: project });
  execFileSync("git", ["checkout-index", "--prefix=" + root + sep, "-z", "--stdin"], {
    cwd: project,
    input: inputs,
  });
  const cwd = join(root, app);
  for (const args of [
    ["ci", "--no-audit", "--no-fund"],
    ["run", "build"],
  ]) {
    execFileSync("npm", args, { cwd, env, stdio: ["ignore", "inherit", "inherit"] });
  }
  const profile = join(stage, "dui.capture.json");
  const server = fileURLToPath(new URL("./serve-capture-build.mjs", import.meta.url));
  writeFileSync(
    profile,
    JSON.stringify({ ...profiles[app], host: "command", command: [process.execPath, server, cwd] }),
  );
  return profile;
}

// Select the same profile for preparation and execution. A command host may
// need generated routes before dui even starts planning the capture.
export function prepareCaptureHost(project: string, env: NodeJS.ProcessEnv) {
  const override = join(project, "dui.capture.json");
  const profile = existsSync(override) ? override : undefined;
  const manifest = profile ?? join(project, "dui.json");
  if (!existsSync(join(project, "package.json"))) return profile;

  const npm = (args: string[]) =>
    execFileSync("npm", args, { cwd: project, env, stdio: ["ignore", "inherit", "inherit"] });
  npm(["ci", "--no-audit", "--no-fund"]);
  if (existsSync(manifest)) {
    const spec = JSON.parse(readFileSync(manifest, "utf8"));
    if (spec.command && !spec.url) npm(["run", "build", "--if-present"]);
  }
  return profile;
}
